//! Port of the `PHPStan\PhpDocParser\Ast\PhpDoc\Doctrine` namespace:
//! Doctrine annotations.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/PhpDoc/Doctrine/DoctrineAnnotation.php src/Ast/PhpDoc/Doctrine/DoctrineArgument.php src/Ast/PhpDoc/Doctrine/DoctrineArray.php src/Ast/PhpDoc/Doctrine/DoctrineArrayItem.php src/Ast/PhpDoc/Doctrine/DoctrineTagValueNode.php

use std::fmt;

use super::php_trim;
use crate::ast::const_expr::{ConstExprNode, write_joined};
use crate::ast::types::IdentifierTypeNode;
use crate::ast::{Attributes, impl_node, impl_node_enum};

/// A Doctrine value (`ValueType`): an annotation, an identifier, an array
/// or a constant expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoctrineValue {
    /// `DoctrineAnnotation`
    Annotation(DoctrineAnnotation),
    /// `IdentifierTypeNode`
    Identifier(IdentifierTypeNode),
    /// `DoctrineArray`
    Array(DoctrineArray),
    /// A `ConstExprNode`.
    ConstExpr(ConstExprNode),
}

impl_node_enum!(DoctrineValue {
    Annotation,
    Identifier,
    Array,
    ConstExpr
});

/// A Doctrine array key (`KeyType`): an identifier or a constant
/// expression (integer, string, Doctrine string or constant fetch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoctrineArrayKey {
    /// `IdentifierTypeNode`
    Identifier(IdentifierTypeNode),
    /// A `ConstExprNode`.
    ConstExpr(ConstExprNode),
}

impl_node_enum!(DoctrineArrayKey {
    Identifier,
    ConstExpr
});

/// `DoctrineAnnotation`: `@Name(arguments)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineAnnotation {
    /// `name`
    pub name: String,
    /// `arguments`
    pub arguments: Vec<DoctrineArgument>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineAnnotation {
    /// `new DoctrineAnnotation($name, $arguments)`.
    pub fn new(name: impl Into<String>, arguments: Vec<DoctrineArgument>) -> Self {
        Self {
            name: name.into(),
            arguments,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DoctrineAnnotation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(", self.name)?;
        write_joined(f, &self.arguments, ", ")?;
        f.write_str(")")
    }
}

/// `DoctrineArgument`: `key=value`, or a value alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineArgument {
    /// `key`
    pub key: Option<IdentifierTypeNode>,
    /// `value`
    pub value: DoctrineValue,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineArgument {
    /// `new DoctrineArgument($key, $value)`.
    #[must_use]
    pub const fn new(key: Option<IdentifierTypeNode>, value: DoctrineValue) -> Self {
        Self {
            key,
            value,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DoctrineArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key {
            Some(key) => write!(f, "{key}={}", self.value),
            None => write!(f, "{}", self.value),
        }
    }
}

/// `DoctrineArray`: `{items}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineArray {
    /// `items`
    pub items: Vec<DoctrineArrayItem>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineArray {
    /// `new DoctrineArray($items)`.
    #[must_use]
    pub const fn new(items: Vec<DoctrineArrayItem>) -> Self {
        Self {
            items,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DoctrineArray {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        write_joined(f, &self.items, ", ")?;
        f.write_str("}")
    }
}

/// `DoctrineArrayItem`: `key=value`, or a value alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineArrayItem {
    /// `key`
    pub key: Option<DoctrineArrayKey>,
    /// `value`
    pub value: DoctrineValue,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineArrayItem {
    /// `new DoctrineArrayItem($key, $value)`.
    #[must_use]
    pub const fn new(key: Option<DoctrineArrayKey>, value: DoctrineValue) -> Self {
        Self {
            key,
            value,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DoctrineArrayItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key {
            Some(key) => write!(f, "{key}={}", self.value),
            None => write!(f, "{}", self.value),
        }
    }
}

/// `DoctrineTagValueNode`: an annotation and a description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineTagValueNode {
    /// `annotation`
    pub annotation: DoctrineAnnotation,
    /// `description`, may be empty.
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DoctrineTagValueNode {
    /// `new DoctrineTagValueNode($annotation, $description)`.
    pub fn new(annotation: DoctrineAnnotation, description: impl Into<String>) -> Self {
        Self {
            annotation,
            description: description.into(),
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DoctrineTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{} {}",
            self.annotation, self.description
        )))
    }
}

impl_node!(
    DoctrineAnnotation,
    DoctrineArgument,
    DoctrineArray,
    DoctrineArrayItem,
    DoctrineTagValueNode,
);
