//! Port of `PHPStan\PhpDocParser\Parser\ConstExprParser`: constant
//! expressions (numbers, strings, `true`, `false`, `null`, arrays and
//! constant fetches).
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/ConstExprParser.php

use super::token_iterator::to_i64;
use super::{ParserException, TokenIterator, normalize_to_decimal, unescape_string};
use crate::ParserConfig;
use crate::ast::const_expr::{
    ConstExprArrayItemNode, ConstExprArrayNode, ConstExprFalseNode, ConstExprFloatNode,
    ConstExprIntegerNode, ConstExprNode, ConstExprNullNode, ConstExprStringNode, ConstExprTrueNode,
    ConstFetchNode, DoctrineConstExprStringNode, QuoteType,
};
use crate::ast::{Attribute, Node};
use crate::lexer::TokenKind;
use crate::stack::with_room;

/// `ConstExprParser`.
#[derive(Debug, Clone, Default)]
pub struct ConstExprParser {
    config: ParserConfig,
    parse_doctrine_strings: bool,
}

impl ConstExprParser {
    /// `new ConstExprParser($config)`.
    #[must_use]
    pub const fn new(config: ParserConfig) -> Self {
        Self {
            config,
            parse_doctrine_strings: false,
        }
    }

    /// `toDoctrine()` (internal upstream): a parser that reads Doctrine
    /// annotation strings.
    #[must_use]
    pub const fn to_doctrine(&self) -> Self {
        Self {
            config: self.config,
            parse_doctrine_strings: true,
        }
    }

    /// `parse($tokens)`.
    pub fn parse(&self, tokens: &mut TokenIterator) -> Result<ConstExprNode, ParserException> {
        with_room(|| self.parse_expr(tokens))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece"
    )]
    fn parse_expr(&self, tokens: &mut TokenIterator) -> Result<ConstExprNode, ParserException> {
        let start_line = tokens.current_token_line();
        let start_index = tokens.current_token_index();
        if tokens.is_current_token_type(&[TokenKind::Float]) {
            let value = tokens.current_token_value().replace('_', "");
            tokens.next();
            return Ok(self.enrich(
                tokens,
                ConstExprNode::Float(ConstExprFloatNode::new(value)),
                start_line,
                start_index,
            ));
        }
        if tokens.is_current_token_type(&[TokenKind::Integer]) {
            let value = normalize_to_decimal(tokens.current_token_value());
            tokens.next();
            return Ok(self.enrich(
                tokens,
                ConstExprNode::Integer(ConstExprIntegerNode::new(value)),
                start_line,
                start_index,
            ));
        }
        if self.parse_doctrine_strings
            && tokens.is_current_token_type(&[TokenKind::DoctrineAnnotationString])
        {
            let value = DoctrineConstExprStringNode::unescape(tokens.current_token_value());
            tokens.next();
            return Ok(self.enrich(
                tokens,
                ConstExprNode::DoctrineString(DoctrineConstExprStringNode::new(value)),
                start_line,
                start_index,
            ));
        }
        if tokens
            .is_current_token_type(&[TokenKind::SingleQuotedString, TokenKind::DoubleQuotedString])
        {
            if self.parse_doctrine_strings {
                if tokens.is_current_token_type(&[TokenKind::SingleQuotedString]) {
                    return Err(tokens.error_without_value(TokenKind::DoubleQuotedString));
                }
                let value = tokens.current_token_value().to_owned();
                tokens.next();
                let node = Self::parse_doctrine_string(&value, tokens);
                return Ok(self.enrich(
                    tokens,
                    ConstExprNode::DoctrineString(node),
                    start_line,
                    start_index,
                ));
            }
            let value = unescape_string(tokens.current_token_value());
            let quote_type = if tokens.current_token_type() == TokenKind::SingleQuotedString {
                QuoteType::SingleQuoted
            } else {
                QuoteType::DoubleQuoted
            };
            tokens.next();
            return Ok(self.enrich(
                tokens,
                ConstExprNode::String(ConstExprStringNode::new(value, quote_type)),
                start_line,
                start_index,
            ));
        }
        if tokens.is_current_token_type(&[TokenKind::Identifier]) {
            let identifier = tokens.current_token_value().to_owned();
            tokens.next();
            let node = match identifier.to_ascii_lowercase().as_str() {
                "true" => Some(ConstExprNode::True(ConstExprTrueNode::new())),
                "false" => Some(ConstExprNode::False(ConstExprFalseNode::new())),
                "null" => Some(ConstExprNode::Null(ConstExprNullNode::new())),
                "array" => {
                    tokens.consume_token_type(TokenKind::OpenParentheses)?;
                    return self.parse_array(tokens, TokenKind::CloseParentheses, start_index);
                }
                _ => None,
            };
            if let Some(node) = node {
                return Ok(self.enrich(tokens, node, start_line, start_index));
            }
            if tokens.try_consume_token_type(TokenKind::DoubleColon) {
                let mut class_constant_name = String::new();
                let mut last_type = None;
                loop {
                    if last_type != Some(TokenKind::Identifier)
                        && tokens.current_token_type() == TokenKind::Identifier
                    {
                        class_constant_name.push_str(tokens.current_token_value());
                        tokens.consume_token_type(TokenKind::Identifier)?;
                        last_type = Some(TokenKind::Identifier);
                        continue;
                    }
                    if last_type != Some(TokenKind::Wildcard)
                        && tokens.try_consume_token_type(TokenKind::Wildcard)
                    {
                        class_constant_name.push('*');
                        last_type = Some(TokenKind::Wildcard);
                        if !tokens
                            .get_skipped_horizontal_white_space_if_any()
                            .is_empty()
                        {
                            break;
                        }
                        continue;
                    }
                    if last_type.is_none() {
                        // trigger parse error if nothing valid was consumed
                        tokens.consume_token_type(TokenKind::Wildcard)?;
                    }
                    break;
                }
                return Ok(self.enrich(
                    tokens,
                    ConstExprNode::ConstFetch(ConstFetchNode::new(identifier, class_constant_name)),
                    start_line,
                    start_index,
                ));
            }
            return Ok(self.enrich(
                tokens,
                ConstExprNode::ConstFetch(ConstFetchNode::new("", identifier)),
                start_line,
                start_index,
            ));
        }
        if tokens.try_consume_token_type(TokenKind::OpenSquareBracket) {
            return self.parse_array(tokens, TokenKind::CloseSquareBracket, start_index);
        }
        Err(tokens.error_without_value(TokenKind::Identifier))
    }

    fn parse_array(
        &self,
        tokens: &mut TokenIterator,
        end_token: TokenKind,
        start_index: usize,
    ) -> Result<ConstExprNode, ParserException> {
        let mut items = Vec::new();
        let start_line = tokens.current_token_line();
        if !tokens.try_consume_token_type(end_token) {
            loop {
                items.push(self.parse_array_item(tokens)?);
                if !tokens.try_consume_token_type(TokenKind::Comma)
                    || tokens.is_current_token_type(&[end_token])
                {
                    break;
                }
            }
            tokens.consume_token_type(end_token)?;
        }
        Ok(self.enrich(
            tokens,
            ConstExprNode::Array(ConstExprArrayNode::new(items)),
            start_line,
            start_index,
        ))
    }

    /// `parseDoctrineString($text, $tokens)`: called after a
    /// `TOKEN_DOUBLE_QUOTED_STRING` was read; a valid Doctrine string can
    /// go on with more double-quoted and Doctrine annotation strings.
    #[must_use]
    pub fn parse_doctrine_string(
        text: &str,
        tokens: &mut TokenIterator,
    ) -> DoctrineConstExprStringNode {
        let mut text = text.to_owned();
        while tokens.is_current_token_type(&[
            TokenKind::DoubleQuotedString,
            TokenKind::DoctrineAnnotationString,
        ]) {
            text.push_str(tokens.current_token_value());
            tokens.next();
        }
        DoctrineConstExprStringNode::new(DoctrineConstExprStringNode::unescape(&text))
    }

    fn parse_array_item(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<ConstExprArrayItemNode, ParserException> {
        let start_line = tokens.current_token_line();
        let start_index = tokens.current_token_index();
        let expr = self.parse(tokens)?;
        let (key, value) = if tokens.try_consume_token_type(TokenKind::DoubleArrow) {
            (Some(expr), self.parse(tokens)?)
        } else {
            (None, expr)
        };
        Ok(self.enrich(
            tokens,
            ConstExprArrayItemNode::new(key, value),
            start_line,
            start_index,
        ))
    }

    fn enrich<N: Node>(
        &self,
        tokens: &TokenIterator,
        mut node: N,
        start_line: usize,
        start_index: usize,
    ) -> N {
        if self.config.use_lines_attributes {
            node.set_attribute(Attribute::START_LINE, Some(to_i64(start_line).into()));
            node.set_attribute(
                Attribute::END_LINE,
                Some(to_i64(tokens.current_token_line()).into()),
            );
        }
        if self.config.use_index_attributes {
            node.set_attribute(Attribute::START_INDEX, Some(to_i64(start_index).into()));
            node.set_attribute(
                Attribute::END_INDEX,
                Some(to_i64(tokens.end_index_of_last_relevant_token()).into()),
            );
        }
        node
    }
}
