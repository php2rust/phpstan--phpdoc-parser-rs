//! Port of `PHPStan\PhpDocParser\Ast\NodeVisitor` and
//! `AbstractNodeVisitor`: the trait's methods do nothing by default, as
//! the abstract class's do.
//!
//! `enterNode()` and `leaveNode()` return a node, an array of nodes, a
//! `NodeTraverser::*` constant or `null` in PHP; [`Visit`] has one variant
//! for each.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/NodeVisitor.php src/Ast/AbstractNodeVisitor.php

mod cloning_visitor;

pub use cloning_visitor::CloningVisitor;

use super::AnyNode;

/// What `enterNode()` or `leaveNode()` returns.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::large_enum_variant,
    reason = "a return value, moved once: boxing the node only adds an allocation"
)]
pub enum Visit {
    /// `null`: the node stays as it is (changed in place or not).
    #[default]
    Keep,
    /// A node: it replaces the visited node.
    Replace(AnyNode),
    /// An array of nodes: they replace the visited node in its parent
    /// list. `leaveNode()` may only return one inside a list.
    Nodes(Vec<AnyNode>),
    /// `NodeTraverser::REMOVE_NODE`: the node leaves its parent list.
    RemoveNode,
    /// `NodeTraverser::DONT_TRAVERSE_CHILDREN` (from `enterNode()`).
    DontTraverseChildren,
    /// `NodeTraverser::DONT_TRAVERSE_CURRENT_AND_CHILDREN` (from
    /// `enterNode()`): neither the children nor the later visitors.
    DontTraverseCurrentAndChildren,
    /// `NodeTraverser::STOP_TRAVERSAL`.
    StopTraversal,
}

/// `NodeVisitor`, with `AbstractNodeVisitor`'s defaults.
pub trait NodeVisitor {
    /// `beforeTraverse(array $nodes): ?array`: called once before the
    /// traversal; `Some` replaces the nodes.
    fn before_traverse(&mut self, nodes: &[AnyNode]) -> Option<Vec<AnyNode>> {
        let _ = nodes;
        None
    }

    /// `enterNode(Node $node)`: called when the traverser enters a node,
    /// which the visitor may change in place.
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        let _ = node;
        Visit::Keep
    }

    /// `leaveNode(Node $node)`: called when the traverser leaves a node.
    fn leave_node(&mut self, node: &mut AnyNode) -> Visit {
        let _ = node;
        Visit::Keep
    }

    /// `afterTraverse(array $nodes): ?array`: called once after the
    /// traversal; `Some` replaces the nodes.
    fn after_traverse(&mut self, nodes: &[AnyNode]) -> Option<Vec<AnyNode>> {
        let _ = nodes;
        None
    }
}
