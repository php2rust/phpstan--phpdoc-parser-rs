//! Port of `PHPStan\PhpDocParser\Parser\ParserException`: an unexpected
//! token.
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/ParserException.php

use std::fmt::Write as _;
use std::{error, fmt};

use crate::lexer::TokenKind;

/// `ParserException`: which token was found, and which was expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParserException {
    current_token_value: String,
    current_token_type: TokenKind,
    current_offset: usize,
    expected_token_type: TokenKind,
    expected_token_value: Option<String>,
    current_token_line: Option<usize>,
    message: String,
}

impl ParserException {
    /// `new ParserException($currentTokenValue, $currentTokenType,
    /// $currentOffset, $expectedTokenType, $expectedTokenValue,
    /// $currentTokenLine)`.
    #[must_use]
    pub fn new(
        current_token_value: &str,
        current_token_type: TokenKind,
        current_offset: usize,
        expected_token_type: TokenKind,
        expected_token_value: Option<&str>,
        current_token_line: Option<usize>,
    ) -> Self {
        let message = format!(
            "Unexpected token {}, expected {}{} at offset {}{}",
            format_value(current_token_value),
            expected_token_type.label(),
            expected_token_value.map_or_else(String::new, |v| format!(" ({})", format_value(v))),
            current_offset,
            current_token_line.map_or_else(String::new, |line| format!(" on line {line}")),
        );
        Self {
            current_token_value: current_token_value.to_owned(),
            current_token_type,
            current_offset,
            expected_token_type,
            expected_token_value: expected_token_value.map(str::to_owned),
            current_token_line,
            message,
        }
    }

    /// `getMessage()`.
    #[must_use]
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `getCurrentTokenValue()`.
    #[must_use]
    pub fn get_current_token_value(&self) -> &str {
        &self.current_token_value
    }

    /// `getCurrentTokenType()`.
    #[must_use]
    pub const fn get_current_token_type(&self) -> TokenKind {
        self.current_token_type
    }

    /// `getCurrentOffset()`.
    #[must_use]
    pub const fn get_current_offset(&self) -> usize {
        self.current_offset
    }

    /// `getExpectedTokenType()`.
    #[must_use]
    pub const fn get_expected_token_type(&self) -> TokenKind {
        self.expected_token_type
    }

    /// `getExpectedTokenValue()`.
    #[must_use]
    pub fn get_expected_token_value(&self) -> Option<&str> {
        self.expected_token_value.as_deref()
    }

    /// `getCurrentTokenLine()`.
    #[must_use]
    pub const fn get_current_token_line(&self) -> Option<usize> {
        self.current_token_line
    }
}

impl fmt::Display for ParserException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl error::Error for ParserException {}

/// `formatValue()`: `json_encode($value, JSON_UNESCAPED_UNICODE |
/// JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE)`.
fn format_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // JSON_UNESCAPED_UNICODE still escapes the line terminators.
            '\u{0}'..='\u{1f}' | '\u{2028}' | '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
