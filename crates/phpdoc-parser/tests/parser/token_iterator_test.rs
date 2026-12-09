//! Port of `TokenIteratorTest`. `testGetDetectedNewline` waits for the
//! `PhpDocParser` port.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/TokenIteratorTest.php

use phpdoc_parser::ParserConfig;
use phpdoc_parser::lexer::{Lexer, TokenKind};
use phpdoc_parser::parser::TokenIterator;

#[test]
fn testCurrentTokenOffset() {
    let lexer = Lexer::new(ParserConfig::default());
    let php_doc = "/**\n * @param array{size?: 'sm'|'md', icon: Icon} $a\n */";
    let mut tokens = TokenIterator::new(lexer.tokenize(php_doc), 0);

    loop {
        let offset = tokens.current_token_offset();
        let value = tokens.current_token_value().to_owned();
        assert_eq!(value, php_doc[offset..offset + value.len()]);
        assert_eq!(
            tokens
                .get_content_between(0, tokens.current_token_index())
                .unwrap()
                .len(),
            offset
        );
        tokens.next();
        if tokens.is_current_token_type(&[TokenKind::End]) {
            break;
        }
    }

    assert_eq!(php_doc.len(), tokens.current_token_offset());
}
