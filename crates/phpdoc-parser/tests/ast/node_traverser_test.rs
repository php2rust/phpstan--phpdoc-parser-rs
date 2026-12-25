//! Port of `NodeTraverserTest`.
//!
//! Upstream compares the recorded traces with nodes that the traversal
//! changed in place, so every entry shows a node as it ends up. Here a
//! trace entry is the node as the visitor saw it; the expected traces of
//! `testDontTraverseCurrentAndChildren` show the node before and after its
//! child was replaced.
//!
//! `testInvalidReturn`: the rows where a visitor returns a string or a
//! bool cannot be written ([`Visit`] has no such value); the others are
//! here. `testInvalidDeepArray` cannot be written either: `traverse()`
//! takes a `Vec<AnyNode>`.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/NodeTraverserTest.php

use std::slice;

use php2rs_phpstan_phpdoc_parser::ast::const_expr::{
    ConstExprFloatNode, ConstExprIntegerNode, ConstExprNode, ConstExprStringNode, QuoteType,
};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::ReturnTagValueNode;
use php2rs_phpstan_phpdoc_parser::ast::types::{
    ConstTypeNode, IdentifierTypeNode, IntersectionTypeNode, NullableTypeNode, ThisTypeNode,
    TypeNode, UnionTypeNode,
};
use php2rs_phpstan_phpdoc_parser::ast::{AnyNode, LogicException, NodeTraverser, Visit};
use rstest::rstest;

use super::node_visitor_for_testing::{NodeVisitorForTesting, Return, node, nodes};

fn identifier(name: &str) -> AnyNode {
    IdentifierTypeNode::new(name).into()
}

fn ty(node: &AnyNode) -> TypeNode {
    TypeNode::try_from(node.clone()).expect("a type node")
}

const fn visit(visit: Visit) -> Return {
    Return::Visit(visit)
}

#[test]
fn testNonModifying() {
    let str1_node = identifier("Foo");
    let str2_node = identifier("Bar");
    let echo_node: AnyNode = UnionTypeNode::new(vec![ty(&str1_node), ty(&str2_node)]).into();
    let nodes_ = vec![echo_node.clone()];

    let mut visitor = NodeVisitorForTesting::new(vec![]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());

    assert_eq!(Ok(nodes_.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(echo_node.clone())),
            ("enterNode", node(str1_node.clone())),
            ("leaveNode", node(str1_node)),
            ("enterNode", node(str2_node.clone())),
            ("leaveNode", node(str2_node)),
            ("leaveNode", node(echo_node)),
            ("afterTraverse", nodes(&nodes_)),
        ],
        visitor.trace
    );
}

#[test]
fn testModifying() {
    let str1_node = identifier("Foo");
    let str2_node = identifier("Bar");
    let print_node: AnyNode = NullableTypeNode::new(ty(&str1_node)).into();

    // first visitor changes the node, second verifies the change
    let mut visitor1 = NodeVisitorForTesting::new(vec![
        (
            "beforeTraverse",
            nodes(&[]),
            Return::Nodes(vec![str1_node.clone()]),
        ),
        (
            "enterNode",
            node(str1_node.clone()),
            visit(Visit::Replace(print_node.clone())),
        ),
        (
            "enterNode",
            node(str1_node.clone()),
            visit(Visit::Replace(str2_node.clone())),
        ),
        (
            "leaveNode",
            node(str2_node.clone()),
            visit(Visit::Replace(str1_node.clone())),
        ),
        (
            "leaveNode",
            node(print_node.clone()),
            visit(Visit::Replace(str1_node.clone())),
        ),
        (
            "afterTraverse",
            nodes(slice::from_ref(&str1_node)),
            Return::Nodes(vec![]),
        ),
    ]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![]);

    // as all operations are reversed we end where we start
    let result = NodeTraverser::new(vec![&mut visitor1, &mut visitor2]).traverse(vec![]);
    assert_eq!(Ok(vec![]), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(slice::from_ref(&str1_node))),
            ("enterNode", node(print_node)),
            ("enterNode", node(str2_node)),
            ("leaveNode", node(str1_node.clone())),
            ("leaveNode", node(str1_node)),
            ("afterTraverse", nodes(&[])),
        ],
        visitor2.trace
    );
}

#[test]
fn testRemoveFromLeave() {
    let str1_node = identifier("Foo");
    let str2_node = identifier("Bar");

    let mut visitor = NodeVisitorForTesting::new(vec![(
        "leaveNode",
        node(str1_node.clone()),
        visit(Visit::RemoveNode),
    )]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![]);

    let nodes_ = vec![str1_node.clone(), str2_node.clone()];
    let result = NodeTraverser::new(vec![&mut visitor, &mut visitor2]).traverse(nodes_.clone());
    assert_eq!(Ok(vec![str2_node.clone()]), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(str1_node)),
            ("enterNode", node(str2_node.clone())),
            ("leaveNode", node(str2_node.clone())),
            ("afterTraverse", nodes(&[str2_node])),
        ],
        visitor2.trace
    );
}

#[test]
fn testRemoveFromEnter() {
    let str1_node = identifier("Foo");
    let str2_node = identifier("Bar");

    let mut visitor = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(str1_node.clone()),
        visit(Visit::RemoveNode),
    )]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![]);

    let nodes_ = vec![str1_node, str2_node.clone()];
    let result = NodeTraverser::new(vec![&mut visitor, &mut visitor2]).traverse(nodes_.clone());
    assert_eq!(Ok(vec![str2_node.clone()]), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(str2_node.clone())),
            ("leaveNode", node(str2_node.clone())),
            ("afterTraverse", nodes(&[str2_node])),
        ],
        visitor2.trace
    );
}

#[test]
fn testReturnArrayFromEnter() {
    let str1_node = identifier("Str1");
    let str2_node = identifier("Str2");
    let str3_node = identifier("Str3");
    let str4_node = identifier("Str4");

    let mut visitor = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(str1_node.clone()),
        Return::Nodes(vec![str3_node.clone(), str4_node.clone()]),
    )]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![]);

    let nodes_ = vec![str1_node, str2_node.clone()];
    let result = NodeTraverser::new(vec![&mut visitor, &mut visitor2]).traverse(nodes_.clone());
    let expected = vec![str3_node, str4_node, str2_node.clone()];
    assert_eq!(Ok(expected.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(str2_node.clone())),
            ("leaveNode", node(str2_node)),
            ("afterTraverse", nodes(&expected)),
        ],
        visitor2.trace
    );
}

#[test]
fn testMerge() {
    let str_start = identifier("Start");
    let str_middle = identifier("End");
    let str_end = identifier("Middle");
    let str_r1 = identifier("Replacement 1");
    let str_r2 = identifier("Replacement 2");

    let mut visitor = NodeVisitorForTesting::new(vec![(
        "leaveNode",
        node(str_middle.clone()),
        Return::Nodes(vec![str_r1.clone(), str_r2.clone()]),
    )]);

    let result = NodeTraverser::new(vec![&mut visitor]).traverse(vec![
        str_start.clone(),
        str_middle,
        str_end.clone(),
    ]);
    assert_eq!(Ok(vec![str_start, str_r1, str_r2, str_end]), result);
}

#[test]
fn testDontTraverseChildren() {
    let str_node = identifier("str");
    let print_node: AnyNode = NullableTypeNode::new(ty(&str_node)).into();
    let var_node: AnyNode = ThisTypeNode::new().into();
    let mul_node: AnyNode = UnionTypeNode::new(vec![ty(&var_node), ty(&var_node)]).into();
    let neg_node: AnyNode = NullableTypeNode::new(ty(&mul_node)).into();
    let nodes_ = vec![print_node.clone(), neg_node.clone()];

    let mut visitor1 = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(print_node.clone()),
        visit(Visit::DontTraverseChildren),
    )]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(mul_node.clone()),
        visit(Visit::DontTraverseChildren),
    )]);

    let expected_trace = vec![
        ("beforeTraverse", nodes(&nodes_)),
        ("enterNode", node(print_node.clone())),
        ("leaveNode", node(print_node)),
        ("enterNode", node(neg_node.clone())),
        ("enterNode", node(mul_node.clone())),
        ("leaveNode", node(mul_node)),
        ("leaveNode", node(neg_node)),
        ("afterTraverse", nodes(&nodes_)),
    ];

    let result = NodeTraverser::new(vec![&mut visitor1, &mut visitor2]).traverse(nodes_.clone());

    assert_eq!(Ok(nodes_), result);
    assert_eq!(expected_trace, visitor1.trace);
    assert_eq!(expected_trace, visitor2.trace);
}

#[test]
fn testDontTraverseCurrentAndChildren() {
    let str_node = identifier("str");
    let print_node: AnyNode = NullableTypeNode::new(ty(&str_node)).into();
    let var_node = identifier("foo");
    let mul_node: AnyNode = UnionTypeNode::new(vec![ty(&var_node), ty(&var_node)]).into();
    let div_node: AnyNode = IntersectionTypeNode::new(vec![ty(&var_node), ty(&var_node)]).into();
    let neg_node: AnyNode = NullableTypeNode::new(ty(&mul_node)).into();
    let nodes_ = vec![print_node.clone(), neg_node.clone()];

    let mut visitor1 = NodeVisitorForTesting::new(vec![
        (
            "enterNode",
            node(print_node.clone()),
            visit(Visit::DontTraverseCurrentAndChildren),
        ),
        (
            "enterNode",
            node(mul_node.clone()),
            visit(Visit::DontTraverseCurrentAndChildren),
        ),
        (
            "leaveNode",
            node(mul_node.clone()),
            visit(Visit::Replace(div_node.clone())),
        ),
    ]);
    let mut visitor2 = NodeVisitorForTesting::new(vec![]);

    let result_nodes = NodeTraverser::new(vec![&mut visitor1, &mut visitor2])
        .traverse(nodes_.clone())
        .unwrap();
    let AnyNode::NullableTypeNode(result) = &result_nodes[1] else {
        panic!("not a NullableTypeNode: {:?}", result_nodes[1]);
    };
    assert!(matches!(*result.r#type, TypeNode::Intersection(_)));

    // the node left, with the child its visitor replaced
    let neg_node_left: AnyNode = NullableTypeNode::new(ty(&div_node)).into();
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(print_node.clone())),
            ("leaveNode", node(print_node)),
            ("enterNode", node(neg_node.clone())),
            ("enterNode", node(mul_node.clone())),
            ("leaveNode", node(mul_node)),
            ("leaveNode", node(neg_node_left.clone())),
            ("afterTraverse", nodes(&result_nodes)),
        ],
        visitor1.trace
    );
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(neg_node)),
            ("leaveNode", node(neg_node_left)),
            ("afterTraverse", nodes(&result_nodes)),
        ],
        visitor2.trace
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's five cases in one test")]
fn testStopTraversal() {
    let var_node1 = identifier("a");
    let var_node2 = identifier("b");
    let var_node3 = identifier("c");
    let mul_node: AnyNode = UnionTypeNode::new(vec![ty(&var_node1), ty(&var_node2)]).into();
    let print_node: AnyNode = NullableTypeNode::new(ty(&var_node3)).into();
    let nodes_ = vec![mul_node.clone(), print_node.clone()];

    // From enterNode() with array parent
    let mut visitor = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(mul_node.clone()),
        visit(Visit::StopTraversal),
    )]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());
    assert_eq!(Ok(nodes_.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(mul_node.clone())),
            ("afterTraverse", nodes(&nodes_)),
        ],
        visitor.trace
    );
    drop(visitor);

    // From enterNode with Node parent
    let mut visitor = NodeVisitorForTesting::new(vec![(
        "enterNode",
        node(var_node1.clone()),
        visit(Visit::StopTraversal),
    )]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());
    assert_eq!(Ok(nodes_.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(mul_node.clone())),
            ("enterNode", node(var_node1.clone())),
            ("afterTraverse", nodes(&nodes_)),
        ],
        visitor.trace
    );
    drop(visitor);

    // From leaveNode with Node parent
    let mut visitor = NodeVisitorForTesting::new(vec![(
        "leaveNode",
        node(var_node1.clone()),
        visit(Visit::StopTraversal),
    )]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());
    assert_eq!(Ok(nodes_.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(mul_node.clone())),
            ("enterNode", node(var_node1.clone())),
            ("leaveNode", node(var_node1.clone())),
            ("afterTraverse", nodes(&nodes_)),
        ],
        visitor.trace
    );
    drop(visitor);

    // From leaveNode with array parent
    let mut visitor = NodeVisitorForTesting::new(vec![(
        "leaveNode",
        node(mul_node.clone()),
        visit(Visit::StopTraversal),
    )]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());
    assert_eq!(Ok(nodes_.clone()), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(mul_node.clone())),
            ("enterNode", node(var_node1.clone())),
            ("leaveNode", node(var_node1.clone())),
            ("enterNode", node(var_node2.clone())),
            ("leaveNode", node(var_node2.clone())),
            ("leaveNode", node(mul_node.clone())),
            ("afterTraverse", nodes(&nodes_)),
        ],
        visitor.trace
    );
    drop(visitor);

    // Check that pending array modifications are still carried out
    let mut visitor = NodeVisitorForTesting::new(vec![
        (
            "leaveNode",
            node(mul_node.clone()),
            visit(Visit::RemoveNode),
        ),
        (
            "enterNode",
            node(print_node.clone()),
            visit(Visit::StopTraversal),
        ),
    ]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_.clone());
    assert_eq!(Ok(vec![print_node.clone()]), result);
    assert_eq!(
        vec![
            ("beforeTraverse", nodes(&nodes_)),
            ("enterNode", node(mul_node.clone())),
            ("enterNode", node(var_node1)),
            ("leaveNode", node(identifier("a"))),
            ("enterNode", node(var_node2.clone())),
            ("leaveNode", node(var_node2)),
            ("leaveNode", node(mul_node)),
            ("enterNode", node(print_node.clone())),
            ("afterTraverse", nodes(&[print_node])),
        ],
        visitor.trace
    );
}

#[test]
fn testNoCloneNodes() {
    let nodes_: Vec<AnyNode> = vec![
        UnionTypeNode::new(vec![
            TypeNode::identifier("Foo"),
            TypeNode::identifier("Bar"),
        ])
        .into(),
    ];
    let expected = nodes_.clone();
    let buffer = nodes_.as_ptr();

    let result = NodeTraverser::new(vec![]).traverse(nodes_).unwrap();

    // the same list, not a copy
    assert_eq!(buffer, result.as_ptr());
    assert_eq!(expected, result);
}

#[rstest]
#[case::leave_array_in_node(
    "leaveNode",
    true,
    Return::Nodes(vec![ConstExprFloatNode::new("42.0").into()]),
    "leaveNode() may only return an array if the parent structure is an array"
)]
#[case::replace_type_node(
    "enterNode",
    false,
    visit(Visit::Replace(ConstExprIntegerNode::new("42").into())),
    "Trying to replace TypeNode with PHPStan\\PhpDocParser\\Ast\\ConstExpr\\ConstExprIntegerNode"
)]
#[case::replace_const_expr_node(
    "enterNode",
    true,
    visit(Visit::Replace(
        ReturnTagValueNode::new(
            TypeNode::Const(ConstTypeNode::new(ConstExprNode::String(
                ConstExprStringNode::new("foo", QuoteType::SingleQuoted)
            ))),
            ""
        )
        .into()
    )),
    "Trying to replace ConstExprNode with PHPStan\\PhpDocParser\\Ast\\PhpDoc\\ReturnTagValueNode"
)]
fn testInvalidReturn(
    #[case] method: &'static str,
    #[case] on_num: bool,
    #[case] value: Return,
    #[case] message: &str,
) {
    let num: AnyNode = ConstExprIntegerNode::new("42").into();
    let expr: AnyNode = ConstTypeNode::new(num.clone().try_into().expect("a ConstExprNode")).into();
    let nodes_ = vec![expr.clone()];
    let target = if on_num { num } else { expr };

    let mut visitor = NodeVisitorForTesting::new(vec![(method, node(target), value)]);
    let result = NodeTraverser::new(vec![&mut visitor]).traverse(nodes_);

    assert_eq!(Err(LogicException(message.to_owned())), result);
}
