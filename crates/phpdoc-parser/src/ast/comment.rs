//! Port of `PHPStan\PhpDocParser\Ast\Comment`: a `//` comment read inside
//! a type.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/Comment.php

/// `Comment`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// `text`
    pub text: String,
    /// `startLine`; -1 when unknown.
    pub start_line: i64,
    /// `startIndex`; -1 when unknown.
    pub start_index: i64,
}

impl Comment {
    /// `new Comment($text, $startLine, $startIndex)`.
    pub fn new(text: impl Into<String>, start_line: i64, start_index: i64) -> Self {
        Self {
            text: text.into(),
            start_line,
            start_index,
        }
    }

    /// `getReformattedText()`: the text without surrounding whitespace
    /// (PHP's `trim()`).
    #[must_use]
    pub fn get_reformatted_text(&self) -> &str {
        self.text
            .trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
    }
}
