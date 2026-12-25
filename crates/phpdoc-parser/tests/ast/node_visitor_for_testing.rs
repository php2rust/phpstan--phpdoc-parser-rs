//! Port of `NodeVisitorForTesting`: records each call and returns the
//! values it was given for the matching calls.
//!
//! PHP records the node objects, which later changes reach; here each
//! entry is a copy of the node as the visitor saw it. A return value is
//! taken when its call matches by equality (PHP: identity).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Ast/NodeVisitorForTesting.php

use std::thread;

use php2rs_phpstan_phpdoc_parser::ast::{AnyNode, NodeVisitor, Visit};

/// What a call was given: a node, or the array of nodes of
/// `beforeTraverse()` and `afterTraverse()`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::large_enum_variant, reason = "test data")]
pub enum Param {
    Node(AnyNode),
    Nodes(Vec<AnyNode>),
}

/// What a matching call returns.
#[derive(Debug, Clone)]
#[expect(clippy::large_enum_variant, reason = "test data")]
pub enum Return {
    /// For `enterNode()` and `leaveNode()`.
    Visit(Visit),
    /// For `beforeTraverse()` and `afterTraverse()`.
    Nodes(Vec<AnyNode>),
}

/// A node as a call's parameter.
pub fn node(node: impl Into<AnyNode>) -> Param {
    Param::Node(node.into())
}

/// An array of nodes as a call's parameter.
pub fn nodes(nodes: &[AnyNode]) -> Param {
    Param::Nodes(nodes.to_vec())
}

/// `NodeVisitorForTesting`.
pub struct NodeVisitorForTesting {
    pub trace: Vec<(&'static str, Param)>,
    returns: Vec<(&'static str, Param, Return)>,
    returns_pos: usize,
}

impl NodeVisitorForTesting {
    pub const fn new(returns: Vec<(&'static str, Param, Return)>) -> Self {
        Self {
            trace: Vec::new(),
            returns,
            returns_pos: 0,
        }
    }

    fn trace_event(&mut self, method: &'static str, param: Param) -> Option<Return> {
        let value = self
            .returns
            .get(self.returns_pos)
            .filter(|(expected_method, expected_param, _)| {
                *expected_method == method && *expected_param == param
            })
            .map(|(_, _, value)| value.clone());
        if value.is_some() {
            self.returns_pos += 1;
        }
        self.trace.push((method, param));
        value
    }

    fn visit(&mut self, method: &'static str, node: &AnyNode) -> Visit {
        match self.trace_event(method, Param::Node(node.clone())) {
            Some(Return::Visit(visit)) => visit,
            Some(Return::Nodes(nodes)) => Visit::Nodes(nodes),
            None => Visit::Keep,
        }
    }

    fn traverse(&mut self, method: &'static str, nodes: &[AnyNode]) -> Option<Vec<AnyNode>> {
        match self.trace_event(method, Param::Nodes(nodes.to_vec()))? {
            Return::Nodes(nodes) => Some(nodes),
            Return::Visit(visit) => panic!("{method}() cannot return {visit:?}"),
        }
    }
}

impl NodeVisitor for NodeVisitorForTesting {
    fn before_traverse(&mut self, nodes: &[AnyNode]) -> Option<Vec<AnyNode>> {
        self.traverse("beforeTraverse", nodes)
    }

    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        self.visit("enterNode", node)
    }

    fn leave_node(&mut self, node: &mut AnyNode) -> Visit {
        self.visit("leaveNode", node)
    }

    fn after_traverse(&mut self, nodes: &[AnyNode]) -> Option<Vec<AnyNode>> {
        self.traverse("afterTraverse", nodes)
    }
}

impl Drop for NodeVisitorForTesting {
    fn drop(&mut self) {
        if !thread::panicking() {
            assert_eq!(
                self.returns_pos,
                self.returns.len(),
                "Expected event did not occur"
            );
        }
    }
}
