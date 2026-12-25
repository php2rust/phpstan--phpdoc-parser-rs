//! Port of `TypeParserTest`. The provider rows are recorded
//! (`tests/data/type_parser.json`, sections `type_parse` and
//! `type_lines_and_indexes`; the nodes the assertions of
//! `testLinesAndIndexes` read are recorded as property paths).
//!
//! Row 125 of `provideParseData` is skipped: its input is not UTF-8
//! (`"?\t\xa009"`), and the port reads PHPDocs as `&str`.
//!
//! The `var_export()` and `eval()` round trips have no Rust counterpart.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/TypeParserTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::Attribute;
use php2rs_phpstan_phpdoc_parser::ast::types::TypeNode;
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, ParserException, TokenIterator, TypeParser,
};
use php2rs_phpstan_phpdoc_parser::printer::Printer;
use serde_json::Value;

use crate::common::{Keep, TYPE_PARSER, dump, nodes, rows, strip};

const fn type_parser(config: ParserConfig) -> TypeParser {
    TypeParser::new(config, ConstExprParser::new(config))
}

fn parse(parser: &TypeParser, input: &str) -> (Result<TypeNode, ParserException>, TokenIterator) {
    let lexer = Lexer::new(ParserConfig::default());
    let mut tokens = TokenIterator::new(lexer.tokenize(input), 0);
    (parser.parse(&mut tokens), tokens)
}

/// The expected exception message, when the row expects one.
fn expected_exception(row: &Value) -> Option<&str> {
    (row["expected"]["class"] == "ParserException")
        .then(|| row["expected"]["message"].as_str().expect("message"))
}

/// Checks the exception or the result; returns the node when there is one.
fn check_result(
    row: &Value,
    result: Result<TypeNode, ParserException>,
    failures: &mut Vec<String>,
) -> Option<TypeNode> {
    let name = &row["name"];
    match (expected_exception(row), result) {
        (Some(message), Err(e)) => {
            if !e.get_message().contains(message) {
                failures.push(format!("{name}: message {e}, expected {message}"));
            }
            None
        }
        (Some(_), Ok(node)) => {
            failures.push(format!("{name}: no exception, got {node}"));
            None
        }
        (None, Err(e)) => {
            failures.push(format!("{name}: {e}"));
            None
        }
        (None, Ok(node)) => Some(node),
    }
}

/// `assertPrintedNodeViaToString()`.
fn assert_printed_node_via_to_string(name: &Value, node: &TypeNode, failures: &mut Vec<String>) {
    assert_printed_node(name, node, &node.to_string(), failures);
}

/// `assertPrintedNodeViaPrinter()`.
fn assert_printed_node_via_printer(name: &Value, node: &TypeNode, failures: &mut Vec<String>) {
    assert_printed_node(name, node, &Printer::new().print(node), failures);
}

/// `assertPrintedNode()`.
fn assert_printed_node(name: &Value, node: &TypeNode, printed: &str, failures: &mut Vec<String>) {
    let parser = type_parser(ParserConfig::default());
    match parse(&parser, printed).0 {
        Ok(again) => {
            if again.to_string() != node.to_string() || dump::r#type(&again) != dump::r#type(node) {
                failures.push(format!("{name}: reparsed {printed} as {again}"));
            }
        }
        Err(e) => failures.push(format!("{name}: reparsing {printed}: {e}")),
    }
}

#[test]
fn testParse() {
    let parser = type_parser(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&TYPE_PARSER, "type_parse") {
        let name = &row["name"];
        let Some(input) = row["input"].as_str() else {
            continue;
        };
        let (result, tokens) = parse(&parser, input);
        let Some(node) = check_result(row, result, &mut failures) else {
            continue;
        };
        if row["expected_string"] != node.to_string().as_str() {
            failures.push(format!(
                "{name}: string {node}, expected {}",
                row["expected_string"]
            ));
        }
        let actual = dump::r#type(&node);
        if strip(&row["expected"], Keep::Nothing) != strip(&actual, Keep::Nothing) {
            failures.push(format!("{name}: node {actual}"));
        }
        if row["next_token_type"] != i64::from(tokens.current_token_type().number()) {
            failures.push(format!(
                "{name}: next token {:?}",
                tokens.current_token_type()
            ));
        }
        if row["expected_string"]
            .as_str()
            .is_some_and(|s| s.contains("$ref"))
        {
            // weird case with $ref inside double-quoted string - not really possible in PHP
            continue;
        }
        assert_printed_node_via_to_string(name, &node, &mut failures);
        assert_printed_node_via_printer(name, &node, &mut failures);
    }
    assert!(
        failures.is_empty(),
        "{} failures: {failures:#?}",
        failures.len()
    );
}

#[test]
fn testVerifyAttributes() {
    let parser = type_parser(ParserConfig::new(true, true, true));
    let mut failures = Vec::new();
    for row in rows(&TYPE_PARSER, "type_parse") {
        let name = &row["name"];
        let Some(input) = row["input"].as_str() else {
            continue;
        };
        let (result, _) = parse(&parser, input);
        let Some(node) = check_result(row, result, &mut failures) else {
            continue;
        };
        let actual = dump::r#type(&node);
        for n in nodes(&actual) {
            for key in [
                Attribute::START_LINE,
                Attribute::END_LINE,
                Attribute::START_INDEX,
                Attribute::END_INDEX,
            ] {
                if n["attributes"].get(key).is_none() {
                    failures.push(format!("{name}: {key} missing on {}", n["class"]));
                }
            }
        }
        if strip(&row["expected"], Keep::Comments) != strip(&actual, Keep::Comments) {
            failures.push(format!(
                "{name}: node {}\nexpected {}",
                strip(&actual, Keep::Comments),
                strip(&row["expected"], Keep::Comments)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures: {failures:#?}",
        failures.len()
    );
}

#[test]
fn testLinesAndIndexes() {
    let parser = type_parser(ParserConfig::new(true, true, false));
    let lexer = Lexer::new(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&TYPE_PARSER, "type_lines_and_indexes") {
        let name = &row["name"];
        let input = row["input"].as_str().expect("input");
        let tokens_array = lexer.tokenize(input);
        let node = dump::r#type(&parse(&parser, input).0.expect("parses"));
        for assertion in rows(row, "assertions") {
            let mut target = &node;
            for step in assertion["path"].as_array().expect("path") {
                target = match step {
                    Value::String(key) => &target[key.as_str()],
                    Value::Number(i) => {
                        &target[usize::try_from(i.as_u64().expect("index")).expect("index")]
                    }
                    _ => panic!("bad path"),
                };
            }
            let attributes = &target["attributes"];
            for (key, expected) in [
                (Attribute::START_LINE, "start_line"),
                (Attribute::END_LINE, "end_line"),
                (Attribute::START_INDEX, "start_index"),
                (Attribute::END_INDEX, "end_index"),
            ] {
                if attributes[key] != assertion[expected] {
                    failures.push(format!(
                        "{name} {}: {key} {}",
                        assertion["path"], attributes[key]
                    ));
                }
            }
            let start =
                usize::try_from(assertion["start_index"].as_u64().expect("start")).expect("start");
            let end = usize::try_from(assertion["end_index"].as_u64().expect("end")).expect("end");
            let content: String = tokens_array[start..=end]
                .iter()
                .map(|t| t.value.as_str())
                .collect();
            if assertion["content"] != content.as_str() {
                failures.push(format!("{name}: content {content}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
