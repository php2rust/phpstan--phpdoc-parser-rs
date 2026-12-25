//! Port of `PhpDocToStringTest`. The provider rows are recorded
//! (`tests/data/php_doc_parser.json`, sections `full_php_doc_to_string` and
//! `tag_value_node_to_string`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/ToString/PhpDocToStringTest.php

use php2rs_phpstan_phpdoc_parser::printer::Printer;

use crate::common::{PHP_DOC_PARSER, load, rows};

fn failures(section: &str, printer: bool) -> Vec<String> {
    rows(&PHP_DOC_PARSER, section)
        .iter()
        .filter_map(|row| {
            let node = load::php_doc_any(&row["node"]);
            let actual = if printer {
                Printer::new().print(&node)
            } else {
                node.to_string()
            };
            (row["expected"] != actual.as_str()).then(|| {
                format!(
                    "{}: expected {}, got {actual}",
                    row["name"], row["expected"]
                )
            })
        })
        .collect()
}

#[test]
fn testFullPhpDocToString() {
    let failures = failures("full_php_doc_to_string", false);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testFullPhpDocPrinter() {
    let failures = failures("full_php_doc_to_string", true);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testTagValueNodeToString() {
    let failures = failures("tag_value_node_to_string", false);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testTagValueNodePrinter() {
    let failures = failures("tag_value_node_to_string", true);
    assert!(failures.is_empty(), "{failures:#?}");
}
