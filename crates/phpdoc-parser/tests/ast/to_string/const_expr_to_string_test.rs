//! Port of `ConstExprToStringTest`. The provider rows are recorded
//! (`tests/data/type_parser.json`, section `const_expr_to_string`).
//! `testPrinter` waits for the Printer port.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/ToString/ConstExprToStringTest.php

use crate::common::{TYPE_PARSER, load, rows};

#[test]
fn testToString() {
    let failures: Vec<String> = rows(&TYPE_PARSER, "const_expr_to_string")
        .iter()
        .filter_map(|row| {
            let actual = load::const_expr(&row["node"]).to_string();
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
