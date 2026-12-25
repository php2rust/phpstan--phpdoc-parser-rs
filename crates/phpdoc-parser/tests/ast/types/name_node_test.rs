//! Port of `NameNodeTest`. `testSetState` (`var_export()` and `eval()`) has
//! no Rust counterpart.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/Type/NameNodeTest.php

use php2rs_phpstan_phpdoc_parser::ast::types::{
    FullyQualifiedNameNode, NameNode, RelativeNameNode,
};

#[test]
fn testFullyQualified() {
    let node = FullyQualifiedNameNode::new("Foo\\Bar\\Baz");

    assert_eq!("Foo\\Bar\\Baz", node.name);
    assert_eq!("Foo\\Bar\\Baz", node.to_name_string());
    assert_eq!("\\Foo\\Bar\\Baz", node.to_code_string());
    assert_eq!("\\Foo\\Bar\\Baz", node.to_string());
    assert_eq!(vec!["Foo", "Bar", "Baz"], node.get_parts());
    assert_eq!("Foo", node.get_first());
    assert_eq!("Baz", node.get_last());
    assert!(node.is_fully_qualified());

    assert_eq!(
        "Foo\\Bar\\Baz",
        FullyQualifiedNameNode::new("\\Foo\\Bar\\Baz").name
    );
}

#[test]
fn testRelative() {
    let node = RelativeNameNode::new("Bar\\Baz").unwrap();

    assert_eq!("Bar\\Baz", node.name);
    assert_eq!("Bar\\Baz", node.to_name_string());
    assert_eq!("Bar\\Baz", node.to_code_string());
    assert_eq!("Bar\\Baz", node.to_string());
    assert_eq!(vec!["Bar", "Baz"], node.get_parts());
    assert_eq!("Bar", node.get_first());
    assert_eq!("Baz", node.get_last());
    assert!(!node.is_fully_qualified());
}

#[test]
fn testRelativeRejectsFullyQualifiedName() {
    assert!(RelativeNameNode::new("\\Foo").is_err());
}
