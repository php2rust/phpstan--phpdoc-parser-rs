//! Port of `TokenIteratorTest`. The rows of `dataGetDetectedNewline` are
//! recorded (`tests/data/php_doc_parser.json`, section `detected_newline`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/TokenIteratorTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TokenKind};
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};

use crate::common::{PHP_DOC_PARSER, rows};

#[test]
fn testGetDetectedNewline() {
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "detected_newline") {
        let config = ParserConfig::default();
        let lexer = Lexer::new(config);
        let mut tokens =
            TokenIterator::new(lexer.tokenize(row["input"].as_str().expect("input")), 0);
        let const_expr_parser = ConstExprParser::new(config);
        let type_parser = TypeParser::new(config, const_expr_parser.clone());
        let php_doc_parser = PhpDocParser::new(config, type_parser, const_expr_parser);
        php_doc_parser.parse(&mut tokens).expect("parses");
        if row["expected"].as_str() != tokens.get_detected_newline() {
            failures.push(format!(
                "{}: {:?}",
                row["name"],
                tokens.get_detected_newline()
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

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
