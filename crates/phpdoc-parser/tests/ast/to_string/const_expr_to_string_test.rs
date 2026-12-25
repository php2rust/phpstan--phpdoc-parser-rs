//! Port of `ConstExprToStringTest`. The provider rows are recorded
//! (`tests/data/type_parser.json`, section `const_expr_to_string`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/ToString/ConstExprToStringTest.php

use php2rs_phpstan_phpdoc_parser::ast::const_expr::ConstExprNode;
use php2rs_phpstan_phpdoc_parser::printer::Printer;

use crate::common::{TYPE_PARSER, load, rows};

#[test]
fn testToString() {
    check(ToString::to_string);
}

#[test]
fn testPrinter() {
    check(|node| Printer::new().print(node));
}

fn check(print: impl Fn(&ConstExprNode) -> String) {
    let failures: Vec<String> = rows(&TYPE_PARSER, "const_expr_to_string")
        .iter()
        .filter_map(|row| {
            let actual = print(&load::const_expr(&row["node"]));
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
