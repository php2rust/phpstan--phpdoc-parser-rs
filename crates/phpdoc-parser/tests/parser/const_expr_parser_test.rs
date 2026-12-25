//! Port of `ConstExprParserTest`. The provider rows are recorded
//! (`tests/data/type_parser.json`, section `const_expr_parse`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/ConstExprParserTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::Attribute;
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{ConstExprParser, TokenIterator};
use serde_json::Value;

use crate::common::{Keep, TYPE_PARSER, dump, nodes, rows, strip};

fn input(row: &Value) -> &str {
    row["input"].as_str().expect("input")
}

#[test]
fn testParse() {
    let lexer = Lexer::new(ParserConfig::default());
    let parser = ConstExprParser::new(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&TYPE_PARSER, "const_expr_parse") {
        let mut tokens = TokenIterator::new(lexer.tokenize(input(row)), 0);
        let name = &row["name"];
        let node = match parser.parse(&mut tokens) {
            Ok(node) => node,
            Err(e) => {
                failures.push(format!("{name}: {e}"));
                continue;
            }
        };
        if row["expected_string"] != node.to_string().as_str() {
            failures.push(format!("{name}: string {node}"));
        }
        if strip(&row["expected"], Keep::Nothing) != strip(&dump::const_expr(&node), Keep::Nothing)
        {
            failures.push(format!("{name}: node {}", dump::const_expr(&node)));
        }
        if row["next_token_type"] != i64::from(tokens.current_token_type().number()) {
            failures.push(format!(
                "{name}: next token {:?}",
                tokens.current_token_type()
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testVerifyAttributes() {
    let lexer = Lexer::new(ParserConfig::default());
    let parser = ConstExprParser::new(ParserConfig::new(true, true, false));
    let mut failures = Vec::new();
    for row in rows(&TYPE_PARSER, "const_expr_parse") {
        let mut tokens = TokenIterator::new(lexer.tokenize(input(row)), 0);
        let node = dump::const_expr(&parser.parse(&mut tokens).expect("parses"));
        for n in nodes(&node) {
            for key in [
                Attribute::START_LINE,
                Attribute::END_LINE,
                Attribute::START_INDEX,
                Attribute::END_INDEX,
            ] {
                if n["attributes"].get(key).is_none() {
                    failures.push(format!("{}: {key} missing on {n}", row["name"]));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
