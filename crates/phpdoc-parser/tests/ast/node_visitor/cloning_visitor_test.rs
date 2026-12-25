//! Port of `CloningVisitorTest`. Nodes are values here: "not the same"
//! is "not equal" (the copy has the `originalNode` attribute), and "the
//! same" is "equal".
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/NodeVisitor/CloningVisitorTest.php

use php2rs_phpstan_phpdoc_parser::ast::node_visitor::CloningVisitor;
use php2rs_phpstan_phpdoc_parser::ast::types::{IdentifierTypeNode, NullableTypeNode, TypeNode};
use php2rs_phpstan_phpdoc_parser::ast::{AnyNode, Attribute, Node, NodeTraverser};

#[test]
fn testVisitor() {
    let mut visitor = CloningVisitor;
    let identifier = IdentifierTypeNode::new("Foo");
    let node = NullableTypeNode::new(TypeNode::Identifier(identifier.clone()));

    let new_nodes = NodeTraverser::new(vec![&mut visitor])
        .traverse(vec![node.clone().into()])
        .unwrap();
    assert_eq!(1, new_nodes.len());
    let AnyNode::NullableTypeNode(new_node) = &new_nodes[0] else {
        panic!("not a NullableTypeNode: {:?}", new_nodes[0]);
    };
    assert_ne!(&node, new_node);
    assert_eq!(
        Some(&AnyNode::from(node)),
        new_node
            .get_attribute(Attribute::ORIGINAL_NODE)
            .and_then(|v| v.as_node())
    );

    let TypeNode::Identifier(new_identifier) = &*new_node.r#type else {
        panic!("not an IdentifierTypeNode: {:?}", new_node.r#type);
    };
    assert_ne!(&identifier, new_identifier);
    assert_eq!(
        Some(&AnyNode::from(identifier)),
        new_identifier
            .get_attribute(Attribute::ORIGINAL_NODE)
            .and_then(|v| v.as_node())
    );
}
