//! Port of `LexerTest`. PHP reads the token type from `(*MARK)`; the port
//! reads it from the number of the one group around each token pattern,
//! so the check is that the token patterns themselves add no group.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Lexer/LexerTest.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TOKEN_PATTERNS, TokenKind, token_regexp};

#[test]
fn testTokenPatternsHaveNoCapturingGroups() {
    let lexer = Lexer::new(ParserConfig::default());
    let _ = lexer.tokenize("/** @param float $a */");

    let regexp = Pcre::new(token_regexp().as_bytes()).unwrap();
    // the whole match, then one group per token pattern
    assert_eq!(TOKEN_PATTERNS.len() + 1, regexp.group_count());

    // exercises the patterns that are most likely to grow a group
    let subject = "/** 0b1_0 0o1_0 0xa_b 1_0 1_0.0_1e+1_0 Foo|Bar $a ... */";
    let kinds: Vec<TokenKind> = lexer
        .tokenize(subject)
        .iter()
        .filter(|t| t.kind != TokenKind::HorizontalWs)
        .map(|t| t.kind)
        .collect();
    assert_eq!(
        vec![
            TokenKind::OpenPhpdoc,
            TokenKind::Integer,
            TokenKind::Integer,
            TokenKind::Integer,
            TokenKind::Integer,
            TokenKind::Float,
            TokenKind::Identifier,
            TokenKind::Union,
            TokenKind::Identifier,
            TokenKind::Variable,
            TokenKind::Variadic,
            TokenKind::ClosePhpdoc,
            TokenKind::End,
        ],
        kinds
    );
}
