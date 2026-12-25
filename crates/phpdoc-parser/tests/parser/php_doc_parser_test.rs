//! Port of `PhpDocParserTest`. The provider rows are recorded
//! (`tests/data/php_doc_parser.json`); for `testDeepNodesLinesAndIndexes`
//! the nodes that `NodeTraverser` visits are recorded as property paths, in
//! its order.
//!
//! The `var_export()` and `eval()` round trips have no Rust counterpart.
//! `testDoctrine` is n/a: it checks doctrine/annotations' `DocParser`, not
//! this package.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/PhpDocParserTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::php_doc::{PhpDocChildNode, PhpDocNode, PhpDocTagValueNode};
use php2rs_phpstan_phpdoc_parser::ast::types::TypeNode;
use php2rs_phpstan_phpdoc_parser::ast::{Attribute, AttributeValue, Node};
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TokenKind};
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};
use serde_json::Value;

use crate::common::{Keep, PHP_DOC_PARSER, dump, nodes, rows, strip};

/// The providers of `testVerifyAttributes`: those of `testParse` but
/// these.
const NOT_IN_VERIFY_ATTRIBUTES: [&str; 7] = [
    "providePureUnlessCallableIsImpureTagsData",
    "providePureUnlessParameterIsPassedTagsData",
    "provideRequireExtendsTagsData",
    "provideRequireImplementsTagsData",
    "provideSealedTagsData",
    "provideCommentLikeDescriptions",
    "provideInlineTags",
];

fn php_doc_parser(config: ParserConfig) -> PhpDocParser {
    let const_expr_parser = ConstExprParser::new(config);
    PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    )
}

fn tokens(input: &str) -> TokenIterator {
    TokenIterator::new(Lexer::new(ParserConfig::default()).tokenize(input), 0)
}

const fn lines_and_indexes() -> ParserConfig {
    ParserConfig::new(true, true, false)
}

fn int_attribute(node: &impl Node, key: &str) -> Option<i64> {
    match node.get_attribute(key) {
        Some(AttributeValue::Int(i)) => Some(*i),
        _ => None,
    }
}

/// `[startLine, endLine, startIndex, endIndex]` of a node.
fn lines(node: &impl Node) -> Value {
    Value::from(
        [
            Attribute::START_LINE,
            Attribute::END_LINE,
            Attribute::START_INDEX,
            Attribute::END_INDEX,
        ]
        .map(|key| int_attribute(node, key))
        .to_vec(),
    )
}

/// `executeTestParse()` for one row; failures go to `failures`.
fn execute_test_parse(parser: &PhpDocParser, row: &Value, failures: &mut Vec<String>) {
    let name = &row["name"];
    let mut tokens = tokens(row["input"].as_str().expect("input"));
    let node = match parser.parse(&mut tokens) {
        Ok(node) => node,
        Err(e) => {
            failures.push(format!("{name}: {e}"));
            return;
        }
    };
    let actual = dump::php_doc(&node);
    if strip(&row["expected"], Keep::Nothing) != strip(&actual, Keep::Nothing) {
        failures.push(format!(
            "{name}: node {}\nexpected {}",
            strip(&actual, Keep::Nothing),
            strip(&row["expected"], Keep::Nothing)
        ));
    }
    if row["expected_string"] != node.to_string().as_str() {
        failures.push(format!("{name}: string {node}"));
    }
    if tokens.current_token_type() != TokenKind::End {
        failures.push(format!(
            "{name}: next token {:?}",
            tokens.current_token_type()
        ));
    }
}

fn assert_no_failures(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} failures: {failures:#?}",
        failures.len()
    );
}

#[test]
fn testParse() {
    let parser = php_doc_parser(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "parse") {
        execute_test_parse(&parser, row, &mut failures);
    }
    assert_no_failures(&failures);
}

#[test]
fn testParseTagValue() {
    let parser = php_doc_parser(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "parse_tag_value") {
        let name = &row["name"];
        let mut tokens = tokens(row["input"].as_str().expect("input"));
        let node = parser.parse_tag_value(&mut tokens, row["tag"].as_str().expect("tag"));
        let actual = dump::tag_value(&node);
        if strip(&row["expected"], Keep::Nothing) != strip(&actual, Keep::Nothing) {
            failures.push(format!("{name}: node {actual}"));
        }
        if row["expected_string"] != node.to_string().as_str() {
            failures.push(format!("{name}: string {node}"));
        }
        if tokens.current_token_type() != TokenKind::End {
            failures.push(format!(
                "{name}: next token {:?}",
                tokens.current_token_type()
            ));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn testBug132() {
    let parser = php_doc_parser(ParserConfig::default());
    let mut tokens = tokens(
        "/**\n * @see \\Symplify\\SymfonyStaticDumper\\Tests\\Application\\SymfonyStaticDumperApplicationTest\n */",
    );
    let php_doc_node = parser.parse(&mut tokens).expect("parses");
    assert_eq!(
        "/**\n * @see \\Symplify\\SymfonyStaticDumper\\Tests\\Application\\SymfonyStaticDumperApplicationTest\n */",
        php_doc_node.to_string()
    );

    let PhpDocChildNode::Tag(see_node) = &php_doc_node.children[0] else {
        panic!("not a PhpDocTagNode");
    };
    assert!(matches!(see_node.value, PhpDocTagValueNode::Generic(_)));

    assert_eq!(
        "@see \\Symplify\\SymfonyStaticDumper\\Tests\\Application\\SymfonyStaticDumperApplicationTest",
        see_node.to_string()
    );
    assert_eq!(
        "\\Symplify\\SymfonyStaticDumper\\Tests\\Application\\SymfonyStaticDumperApplicationTest",
        see_node.value.to_string()
    );
}

#[test]
fn testNegatedAssertionToString() {
    let parser = php_doc_parser(ParserConfig::default());
    let mut tokens = tokens("/** @phpstan-assert !Type $param */");
    let php_doc_node = parser.parse(&mut tokens).expect("parses");

    let PhpDocChildNode::Tag(assert_node) = &php_doc_node.children[0] else {
        panic!("not a PhpDocTagNode");
    };
    assert!(matches!(assert_node.value, PhpDocTagValueNode::Assert(_)));

    assert_eq!("@phpstan-assert !Type $param", assert_node.to_string());
}

#[test]
fn testLinesAndIndexes() {
    let parser = php_doc_parser(lines_and_indexes());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "lines_and_indexes") {
        let name = &row["name"];
        let php_doc_node: PhpDocNode = parser
            .parse(&mut tokens(row["input"].as_str().expect("input")))
            .expect("parses");
        let actual: Vec<Value> = php_doc_node.children.iter().map(lines).collect();
        if Value::from(actual.clone()) != row["children_lines"] {
            failures.push(format!("{name}: {actual:?}"));
        }
    }
    assert_no_failures(&failures);
}

/// The JSON node at a recorded property path.
fn at_path<'a>(root: &'a Value, path: &Value) -> &'a Value {
    let mut target = root;
    for step in path.as_array().expect("path") {
        target = match step {
            Value::String(key) => &target[key.as_str()],
            Value::Number(i) => {
                &target[usize::try_from(i.as_u64().expect("index")).expect("index")]
            }
            _ => panic!("bad path"),
        };
    }
    target
}

#[test]
fn testDeepNodesLinesAndIndexes() {
    let parser = php_doc_parser(lines_and_indexes());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "deep_nodes_lines_and_indexes") {
        let name = &row["name"];
        let php_doc_node = parser
            .parse(&mut tokens(row["input"].as_str().expect("input")))
            .expect("parses");
        let root = dump::php_doc(&php_doc_node);
        let paths = rows(row, "paths");
        let expected = rows(row, "node_attributes");
        if paths.len() != expected.len() {
            failures.push(format!("{name}: {} nodes", paths.len()));
            continue;
        }
        for (i, (path, expected)) in paths.iter().zip(expected).enumerate() {
            let attributes = &at_path(&root, path)["attributes"];
            let actual = Value::from(
                [
                    Attribute::START_LINE,
                    Attribute::END_LINE,
                    Attribute::START_INDEX,
                    Attribute::END_INDEX,
                ]
                .map(|key| attributes[key].clone())
                .to_vec(),
            );
            if &actual != expected {
                failures.push(format!("{name}: {}. node {path}: {actual}", i + 1));
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn testReturnTypeLinesAndIndexes() {
    let parser = php_doc_parser(lines_and_indexes());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "return_type_lines_and_indexes") {
        let name = &row["name"];
        let php_doc_node = parser
            .parse(&mut tokens(row["input"].as_str().expect("input")))
            .expect("parses");
        let return_tag = php_doc_node.get_return_tag_values("@return")[0];
        let r#type = &return_tag.r#type;
        assert!(matches!(r#type, TypeNode::Identifier(_)), "{name}");
        if lines(r#type) != row["lines"] {
            failures.push(format!("{name}: {}", lines(r#type)));
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn testVerifyAttributes() {
    let parser = php_doc_parser(lines_and_indexes());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "parse") {
        if row["provider"]
            .as_str()
            .is_some_and(|p| NOT_IN_VERIFY_ATTRIBUTES.contains(&p))
        {
            continue;
        }
        let label = &row["label"];
        let php_doc_node = match parser.parse(&mut tokens(row["input"].as_str().expect("input"))) {
            Ok(node) => node,
            Err(e) => {
                failures.push(format!("{label}: {e}"));
                continue;
            }
        };
        let actual = dump::php_doc(&php_doc_node);
        for n in nodes(&actual) {
            for key in [
                Attribute::START_LINE,
                Attribute::END_LINE,
                Attribute::START_INDEX,
                Attribute::END_INDEX,
            ] {
                if n["attributes"].get(key).is_none() {
                    failures.push(format!("{label}: {key} missing on {}", n["class"]));
                }
            }
        }
    }
    assert_no_failures(&failures);
}

#[test]
fn testTextBetweenTagsBelongsToDescription() {
    let parser = php_doc_parser(ParserConfig::default());
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "text_between_tags") {
        execute_test_parse(&parser, row, &mut failures);
    }
    assert_no_failures(&failures);
}

#[test]
fn testCommentInsideGenericTypeIsAlwaysFlushed() {
    let mut failures = Vec::new();
    for row in rows(&PHP_DOC_PARSER, "comment_inside_generic_type") {
        let name = &row["name"];
        for config in [ParserConfig::default(), ParserConfig::new(true, true, true)] {
            let parser = php_doc_parser(config);
            let mut tokens = tokens(row["input"].as_str().expect("input"));
            match parser.parse(&mut tokens) {
                Ok(php_doc_node) => {
                    if php_doc_node.children.len() != 1 {
                        failures.push(format!("{name}: {} children", php_doc_node.children.len()));
                    }
                }
                Err(e) => failures.push(format!("{name}: {e}")),
            }
            if tokens.current_token_type() != TokenKind::End {
                failures.push(format!(
                    "{name}: next token {:?}",
                    tokens.current_token_type()
                ));
            }
        }
    }
    assert_no_failures(&failures);
}
