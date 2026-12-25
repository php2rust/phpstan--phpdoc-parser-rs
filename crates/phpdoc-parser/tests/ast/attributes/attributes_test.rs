//! Port of `AttributesTest`.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/Attributes/AttributesTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::php_doc::PhpDocNode;
use php2rs_phpstan_phpdoc_parser::ast::{AttributeValue, Node};
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};
use rstest::{fixture, rstest};

/// `setUp()`.
#[fixture]
fn php_doc_node() -> PhpDocNode {
    let config = ParserConfig::default();
    let lexer = Lexer::new(config);
    let const_expr_parser = ConstExprParser::new(config);
    let php_doc_parser = PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    );

    let input = "/** @var string */";
    let mut tokens = TokenIterator::new(lexer.tokenize(input), 0);
    php_doc_parser.parse(&mut tokens).expect("parses")
}

#[rstest]
fn testGetAttribute(php_doc_node: PhpDocNode) {
    let un_known_value = php_doc_node.get_attribute("unknown");
    assert!(un_known_value.is_none());
}

#[rstest]
fn testSetAttribute(mut php_doc_node: PhpDocNode) {
    php_doc_node.set_attribute("key", Some(AttributeValue::String("value".to_owned())));

    let attribute_value = php_doc_node.get_attribute("key");
    assert_eq!(
        Some(&AttributeValue::String("value".to_owned())),
        attribute_value
    );
}
