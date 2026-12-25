//! Port of the `PHPStan\PhpDocParser\Ast` namespace: the nodes the parsers
//! build, and their attributes.
//!
//! PHP's node interfaces (`TypeNode`, `ConstExprNode`, ...) are enums
//! here, with one variant per class; every node type implements [`Node`].
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/Node.php src/Ast/NodeAttributes.php

mod any;
mod attribute;
mod comment;
pub mod const_expr;
mod node_traverser;
pub mod node_visitor;
pub mod php_doc;
pub mod types;

use std::fmt;

pub use any::{
    AnyNode, AnyNodeRef, AsScalar, ListSlot, NodeValue, Placeholder, Prop, PropMut, Properties,
    Scalar, Slot,
};
pub use attribute::Attribute;
pub use comment::Comment;
pub use node_traverser::{LogicException, NodeTraverser};
pub use node_visitor::{NodeVisitor, Visit};

/// An attribute value. The parsers set integers (lines and token indexes)
/// and comment lists, the cloning visitor the original node; callers may
/// set strings too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValue {
    /// An integer, e.g. `startLine`.
    Int(i64),
    /// A string.
    String(String),
    /// A list of comments (`comments`).
    Comments(Vec<Comment>),
    /// A node (`originalNode`).
    Node(Box<AnyNode>),
}

impl AttributeValue {
    /// The integer, if the value is one.
    #[must_use]
    pub const fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// The node, if the value is one.
    #[must_use]
    pub fn as_node(&self) -> Option<&AnyNode> {
        match self {
            Self::Node(node) => Some(node),
            _ => None,
        }
    }

    /// The comments, if the value is a comment list.
    #[must_use]
    pub fn as_comments(&self) -> Option<&[Comment]> {
        match self {
            Self::Comments(comments) => Some(comments),
            _ => None,
        }
    }
}

impl From<i64> for AttributeValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<usize> for AttributeValue {
    fn from(value: usize) -> Self {
        Self::Int(i64::try_from(value).unwrap_or(i64::MAX))
    }
}

impl From<&str> for AttributeValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<AnyNode> for AttributeValue {
    fn from(value: AnyNode) -> Self {
        Self::Node(Box::new(value))
    }
}

impl From<Vec<Comment>> for AttributeValue {
    fn from(value: Vec<Comment>) -> Self {
        Self::Comments(value)
    }
}

/// The attributes of a node (`NodeAttributes::$attributes`), in the order
/// they were first set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attributes(Vec<(String, AttributeValue)>);

impl Attributes {
    /// No attributes.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// `setAttribute($key, $value)`: `None` (PHP's `null`) removes the key.
    pub fn set(&mut self, key: &str, value: Option<AttributeValue>) {
        let slot = self.0.iter().position(|(k, _)| k == key);
        match (slot, value) {
            (Some(i), Some(value)) => self.0[i].1 = value,
            (Some(i), None) => {
                self.0.remove(i);
            }
            (None, Some(value)) => self.0.push((key.to_owned(), value)),
            (None, None) => {}
        }
    }

    /// `hasAttribute($key)`.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    /// `getAttribute($key)`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&AttributeValue> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The keys and values, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &AttributeValue)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Whether no attribute is set.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `PHPStan\PhpDocParser\Ast\Node`: `__toString()` is [`fmt::Display`].
pub trait Node: fmt::Display {
    /// The node's attributes.
    fn attributes(&self) -> &Attributes;

    /// The node's attributes, to change.
    fn attributes_mut(&mut self) -> &mut Attributes;

    /// `setAttribute($key, $value)`; `None` removes the attribute.
    fn set_attribute(&mut self, key: &str, value: Option<AttributeValue>) {
        self.attributes_mut().set(key, value);
    }

    /// `hasAttribute($key)`.
    fn has_attribute(&self, key: &str) -> bool {
        self.attributes().has(key)
    }

    /// `getAttribute($key)`.
    fn get_attribute(&self, key: &str) -> Option<&AttributeValue> {
        self.attributes().get(key)
    }
}

/// Implements [`Node`] for structs with an `attributes` field.
macro_rules! impl_node {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl $crate::ast::Node for $ty {
                fn attributes(&self) -> &$crate::ast::Attributes {
                    &self.attributes
                }

                fn attributes_mut(&mut self) -> &mut $crate::ast::Attributes {
                    &mut self.attributes
                }
            }
        )+
    };
}

/// Implements [`Node`] for enums whose variants each hold one node.
macro_rules! impl_node_enum {
    ($ty:ty { $($variant:ident),+ $(,)? }) => {
        impl $crate::ast::Node for $ty {
            fn attributes(&self) -> &$crate::ast::Attributes {
                match self {
                    $(Self::$variant(node) => $crate::ast::Node::attributes(node),)+
                }
            }

            fn attributes_mut(&mut self) -> &mut $crate::ast::Attributes {
                match self {
                    $(Self::$variant(node) => $crate::ast::Node::attributes_mut(node),)+
                }
            }
        }

        impl ::std::fmt::Display for $ty {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                $crate::stack::with_room(|| match self {
                    $(Self::$variant(node) => ::std::fmt::Display::fmt(node, f),)+
                })
            }
        }
    };
}

pub(crate) use impl_node;
pub(crate) use impl_node_enum;
