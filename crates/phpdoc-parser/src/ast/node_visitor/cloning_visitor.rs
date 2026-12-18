//! Port of `PHPStan\PhpDocParser\Ast\NodeVisitor\CloningVisitor`: clones
//! each node it enters and keeps the original in the `originalNode`
//! attribute, for the format-preserving printer.
//!
//! PHP clones the node shallowly and the original keeps its children; here
//! the attribute holds a copy of the original tree below the node.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/NodeVisitor/CloningVisitor.php

use crate::ast::{AnyNode, Attribute, AttributeValue, Node, NodeVisitor, Visit};

/// `CloningVisitor`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CloningVisitor;

impl NodeVisitor for CloningVisitor {
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        let original = node.clone();
        node.set_attribute(
            Attribute::ORIGINAL_NODE,
            Some(AttributeValue::from(original)),
        );
        Visit::Keep
    }
}
