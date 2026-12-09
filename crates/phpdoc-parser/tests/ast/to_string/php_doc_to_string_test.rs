//! Port of `PhpDocToStringTest`. The provider rows are recorded
//! (`tests/data/php_doc_parser.json`, sections `full_php_doc_to_string` and
//! `tag_value_node_to_string`). The Printer tests wait for the Printer port.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/ToString/PhpDocToStringTest.php

use crate::common::{PHP_DOC_PARSER, load, rows};

fn failures(section: &str) -> Vec<String> {
    rows(&PHP_DOC_PARSER, section)
        .iter()
        .filter_map(|row| {
            let actual = load::php_doc_any(&row["node"]).to_string();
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
    let failures = failures("full_php_doc_to_string");
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testTagValueNodeToString() {
    let failures = failures("tag_value_node_to_string");
    assert!(failures.is_empty(), "{failures:#?}");
}
