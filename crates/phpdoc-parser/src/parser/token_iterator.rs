//! Port of `PHPStan\PhpDocParser\Parser\TokenIterator`: a cursor over the
//! tokens of a PHPDoc, with save points.
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/TokenIterator.php

use std::collections::HashMap;
use std::mem;
use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;

use super::ParserException;
use crate::ast::Comment;
use crate::lexer::{Token, TokenKind};

/// `TokenIterator`: the tokens with a position. Horizontal white space is
/// skipped.
#[derive(Debug, Clone)]
pub struct TokenIterator {
    tokens: Vec<Token>,
    index: usize,
    comments: Vec<Comment>,
    save_points: Vec<(usize, Vec<Comment>)>,
    skipped_token_types: &'static [TokenKind],
    newline: Option<&'static str>,
    offsets: Option<Vec<usize>>,
    end_tag_indexes: Option<HashMap<String, usize>>,
}

const SKIP_WS: &[TokenKind] = &[TokenKind::HorizontalWs];
const SKIP_WS_EOL: &[TokenKind] = &[TokenKind::HorizontalWs, TokenKind::PhpdocEol];

/// `~/([^/>]++)>~`, for `hasEndTagCandidateAhead()`.
static END_TAG: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(b"~/([^/>]++)>~").ok());

impl TokenIterator {
    /// `new TokenIterator($tokens, $index)`. `tokens` ends with a
    /// `TOKEN_END` token, as [`crate::lexer::Lexer::tokenize`] gives.
    #[must_use]
    pub fn new(tokens: Vec<Token>, index: usize) -> Self {
        let mut iterator = Self {
            tokens,
            index,
            comments: Vec::new(),
            save_points: Vec::new(),
            skipped_token_types: SKIP_WS,
            newline: None,
            offsets: None,
            end_tag_indexes: None,
        };
        iterator.skip_irrelevant_tokens();
        iterator
    }

    fn token(&self, index: usize) -> &Token {
        // A TokenIterator is never empty (tokenize() always adds
        // TOKEN_END) and the index never passes the last token.
        &self.tokens[index.min(self.tokens.len().saturating_sub(1))]
    }

    /// `getTokens()`.
    #[must_use]
    pub fn get_tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// `getContentBetween($startPos, $endPos)`: the values of the tokens
    /// from `start_pos` up to `end_pos` (exclusive). PHP throws a
    /// `LogicException` when `end_pos` passes the end; `None` here.
    #[must_use]
    pub fn get_content_between(&self, start_pos: usize, end_pos: usize) -> Option<String> {
        if end_pos > self.tokens.len() {
            return None;
        }
        Some(
            self.tokens
                .get(start_pos..end_pos)
                .unwrap_or_default()
                .iter()
                .map(|t| t.value.as_str())
                .collect(),
        )
    }

    /// `getTokenCount()`.
    #[must_use]
    pub const fn get_token_count(&self) -> usize {
        self.tokens.len()
    }

    /// `currentTokenValue()`.
    #[must_use]
    pub fn current_token_value(&self) -> &str {
        &self.token(self.index).value
    }

    /// `currentTokenType()`.
    #[must_use]
    pub fn current_token_type(&self) -> TokenKind {
        self.token(self.index).kind
    }

    /// `currentTokenOffset()`: the byte offset of the current token.
    pub fn current_token_offset(&mut self) -> usize {
        let offsets = self.offsets.get_or_insert_with(|| {
            let mut offset = 0;
            self.tokens
                .iter()
                .map(|token| {
                    let start = offset;
                    offset += token.value.len();
                    start
                })
                .collect()
        });
        offsets.get(self.index).copied().unwrap_or(0)
    }

    /// `currentTokenLine()`: from 1.
    #[must_use]
    pub fn current_token_line(&self) -> usize {
        self.token(self.index).line
    }

    /// `currentTokenIndex()`.
    #[must_use]
    pub const fn current_token_index(&self) -> usize {
        self.index
    }

    /// `endIndexOfLastRelevantToken()`: the last token before the current one
    /// that is not skipped.
    #[must_use]
    pub fn end_index_of_last_relevant_token(&self) -> usize {
        let mut end_index = self.index.saturating_sub(1);
        while self
            .skipped_token_types
            .contains(&self.token(end_index).kind)
        {
            if end_index == 0 {
                break;
            }
            end_index -= 1;
        }
        end_index
    }

    /// `isCurrentTokenValue($tokenValue)`.
    #[must_use]
    pub fn is_current_token_value(&self, token_value: &str) -> bool {
        self.current_token_value() == token_value
    }

    /// `isCurrentTokenType(...$tokenType)`.
    #[must_use]
    pub fn is_current_token_type(&self, token_types: &[TokenKind]) -> bool {
        token_types.contains(&self.current_token_type())
    }

    /// `isPrecededByHorizontalWhitespace()`.
    #[must_use]
    pub fn is_preceded_by_horizontal_whitespace(&self) -> bool {
        self.index
            .checked_sub(1)
            .and_then(|i| self.tokens.get(i))
            .is_some_and(|t| t.kind == TokenKind::HorizontalWs)
    }

    /// `consumeTokenType($tokenType)`: goes to the next token, or gives an
    /// error when the current token has another type.
    pub fn consume_token_type(&mut self, token_type: TokenKind) -> Result<(), ParserException> {
        if self.current_token_type() != token_type {
            return Err(self.error(token_type, None));
        }
        if token_type == TokenKind::PhpdocEol && self.newline.is_none() {
            self.detect_newline();
        }
        self.next();
        Ok(())
    }

    /// `consumeTokenValue($tokenType, $tokenValue)`: goes to the next token, or
    /// gives an error when the current token is another one.
    pub fn consume_token_value(
        &mut self,
        token_type: TokenKind,
        token_value: &str,
    ) -> Result<(), ParserException> {
        if self.current_token_type() != token_type || self.current_token_value() != token_value {
            return Err(self.error(token_type, Some(token_value)));
        }
        self.next();
        Ok(())
    }

    /// `tryConsumeTokenValue($tokenValue)`: goes to the next token if the
    /// current one has this value, and tells if it did.
    pub fn try_consume_token_value(&mut self, token_value: &str) -> bool {
        if self.current_token_value() != token_value {
            return false;
        }
        self.next();
        true
    }

    /// `flushComments()`: the comments that were read since the last call.
    pub fn flush_comments(&mut self) -> Vec<Comment> {
        mem::take(&mut self.comments)
    }

    /// `tryConsumeTokenType($tokenType)`: goes to the next token if the current
    /// one has this type, and tells if it did.
    pub fn try_consume_token_type(&mut self, token_type: TokenKind) -> bool {
        if self.current_token_type() != token_type {
            return false;
        }
        if token_type == TokenKind::PhpdocEol && self.newline.is_none() {
            self.detect_newline();
        }
        self.next();
        true
    }

    /// `skipNewLineTokens()` (deprecated upstream).
    pub fn skip_new_line_tokens(&mut self) {
        if !self.is_current_token_type(&[TokenKind::PhpdocEol]) {
            return;
        }
        while self.try_consume_token_type(TokenKind::PhpdocEol) {}
    }

    fn push_current_comment(&mut self) {
        let comment = Comment::new(
            self.current_token_value(),
            to_i64(self.current_token_line()),
            to_i64(self.current_token_index()),
        );
        self.comments.push(comment);
        self.next();
    }

    /// `skipNewLineTokensAndConsumeComments()`.
    pub fn skip_new_line_tokens_and_consume_comments(&mut self) {
        if self.current_token_type() == TokenKind::Comment {
            self.push_current_comment();
        }
        if !self.is_current_token_type(&[TokenKind::PhpdocEol]) {
            return;
        }
        loop {
            let found_new_line = self.try_consume_token_type(TokenKind::PhpdocEol);
            if self.current_token_type() == TokenKind::Comment {
                self.push_current_comment();
            }
            if !found_new_line {
                break;
            }
        }
    }

    fn detect_newline(&mut self) {
        let value = self.current_token_value();
        if value.starts_with("\r\n") {
            self.newline = Some("\r\n");
        } else if value.starts_with('\n') {
            self.newline = Some("\n");
        }
    }

    /// `getSkippedHorizontalWhiteSpaceIfAny()`.
    #[must_use]
    pub fn get_skipped_horizontal_white_space_if_any(&self) -> &str {
        match self.index.checked_sub(1).and_then(|i| self.tokens.get(i)) {
            Some(token) if token.kind == TokenKind::HorizontalWs => &token.value,
            _ => "",
        }
    }

    /// `joinUntil(...$tokenType)`. Stops at the last token too, where PHP
    /// would read past the end.
    pub fn join_until(&mut self, token_types: &[TokenKind]) -> String {
        let mut s = String::new();
        while !token_types.contains(&self.current_token_type())
            && self.index + 1 < self.tokens.len()
        {
            s.push_str(&self.tokens[self.index].value);
            self.index += 1;
        }
        s
    }

    /// `next()`.
    pub fn next(&mut self) {
        self.index += 1;
        self.skip_irrelevant_tokens();
    }

    fn skip_irrelevant_tokens(&mut self) {
        if self.index >= self.tokens.len() {
            return;
        }
        while self
            .skipped_token_types
            .contains(&self.tokens[self.index].kind)
        {
            if self.index + 1 >= self.tokens.len() {
                break;
            }
            self.index += 1;
        }
    }

    /// `addEndOfLineToSkippedTokens()`: after this, ends of lines are skipped
    /// too.
    pub const fn add_end_of_line_to_skipped_tokens(&mut self) {
        self.skipped_token_types = SKIP_WS_EOL;
    }

    /// `removeEndOfLineFromSkippedTokens()`: after this, only horizontal white
    /// space is skipped.
    pub const fn remove_end_of_line_from_skipped_tokens(&mut self) {
        self.skipped_token_types = SKIP_WS;
    }

    /// `forwardToTheEnd()`: goes to the `TOKEN_END` token.
    pub const fn forward_to_the_end(&mut self) {
        self.index = self.tokens.len().saturating_sub(1);
    }

    /// `pushSavePoint()`: keeps the position, for a [`Self::rollback`].
    pub fn push_save_point(&mut self) {
        self.save_points.push((self.index, self.comments.clone()));
    }

    /// `dropSavePoint()`: forgets the last save point and keeps the position.
    pub fn drop_save_point(&mut self) {
        self.save_points.pop();
    }

    /// `rollback()`: goes back to the last save point and forgets it.
    pub fn rollback(&mut self) {
        if let Some((index, comments)) = self.save_points.pop() {
            self.index = index;
            self.comments = comments;
        }
    }

    /// The `ParserException` of `throwError()`.
    pub fn error(
        &mut self,
        expected_token_type: TokenKind,
        expected_token_value: Option<&str>,
    ) -> ParserException {
        let offset = self.current_token_offset();
        ParserException::new(
            self.current_token_value(),
            self.current_token_type(),
            offset,
            expected_token_type,
            expected_token_value,
            Some(self.current_token_line()),
        )
    }

    /// `hasTokenImmediatelyBefore($pos, $expectedTokenType)`: skips
    /// `TOKEN_HORIZONTAL_WS` and `TOKEN_PHPDOC_EOL`.
    #[must_use]
    pub fn has_token_immediately_before(&self, pos: usize, expected_token_type: TokenKind) -> bool {
        for token in self.tokens[..pos.min(self.tokens.len())].iter().rev() {
            if token.kind == expected_token_type {
                return true;
            }
            if !SKIP_WS_EOL.contains(&token.kind) {
                break;
            }
        }
        false
    }

    /// `hasTokenImmediatelyAfter($pos, $expectedTokenType)`: skips
    /// `TOKEN_HORIZONTAL_WS` and `TOKEN_PHPDOC_EOL`.
    #[must_use]
    pub fn has_token_immediately_after(&self, pos: usize, expected_token_type: TokenKind) -> bool {
        for token in self.tokens.iter().skip(pos + 1) {
            if token.kind == expected_token_type {
                return true;
            }
            if !SKIP_WS_EOL.contains(&token.kind) {
                break;
            }
        }
        false
    }

    /// `hasEndTagCandidateAhead($name)`: whether a token at the current
    /// index or after it contains `/$name>`.
    pub fn has_end_tag_candidate_ahead(&mut self, name: &str) -> bool {
        let tokens = &self.tokens;
        let indexes = self.end_tag_indexes.get_or_insert_with(|| {
            let mut indexes = HashMap::new();
            let Some(pattern) = END_TAG.as_ref() else {
                return indexes;
            };
            for (index, token) in tokens.iter().enumerate() {
                let value = token.value.as_bytes();
                if !value.contains(&b'/') {
                    continue;
                }
                let mut pos = 0;
                while let Ok(Some(groups)) = pattern.captures_from(value, pos) {
                    let (Some((_, end)), Some((s, e))) = (groups[0], groups[1]) else {
                        break;
                    };
                    if let Some(candidate) = token.value.get(s..e) {
                        indexes.insert(candidate.to_owned(), index);
                    }
                    pos = end;
                }
            }
            indexes
        });
        indexes.get(name).is_some_and(|&index| index >= self.index)
    }

    /// `getDetectedNewline()`: the first end of a line that was read, `"\n"` or
    /// `"\r\n"`; `None` before that.
    #[must_use]
    pub const fn get_detected_newline(&self) -> Option<&'static str> {
        self.newline
    }

    /// `hasParentheses($startPos, $endPos)`: whether the tokens from
    /// `start_pos` to `end_pos` are between parentheses.
    #[must_use]
    pub fn has_parentheses(&self, start_pos: usize, end_pos: usize) -> bool {
        self.has_token_immediately_before(start_pos, TokenKind::OpenParentheses)
            && self.has_token_immediately_after(end_pos, TokenKind::CloseParentheses)
    }
}

/// A count or index as an attribute value.
pub fn to_i64(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl TokenIterator {
    /// A `ParserException` for the current token, expecting
    /// `expected_token_type` with no value, as the parsers throw directly.
    pub fn error_without_value(&mut self, expected_token_type: TokenKind) -> ParserException {
        self.error(expected_token_type, None)
    }
}
