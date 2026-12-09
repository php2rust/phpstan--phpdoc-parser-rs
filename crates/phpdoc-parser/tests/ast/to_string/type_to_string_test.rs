//! Port of `TypeToStringTest`. The provider rows are recorded
//! (`tests/data/type_parser.json`, section `type_to_string`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/ToString/TypeToStringTest.php

use crate::common::{TYPE_PARSER, load, rows};

#[test]
fn testToString() {
    let failures: Vec<String> = rows(&TYPE_PARSER, "type_to_string")
        .iter()
        .filter_map(|row| {
            let actual = load::r#type(&row["node"]).to_string();
            (row["expected"] != actual.as_str()).then(|| {
                format!(
                    "{}: expected {}, got {actual}",
                    row["name"], row["expected"]
                )
            })
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
