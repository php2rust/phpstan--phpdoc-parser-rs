//! Port of the `PHPStan\PhpDocParser\Ast\PhpDoc` namespace: the PHPDoc
//! node and its tag values.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/PhpDoc/TemplateTagValueNode.php

use std::fmt;
use std::fmt::Write as _;

use super::types::TypeNode;
use super::{Attributes, impl_node};

/// `TemplateTagValueNode`: `@template T of Bound super Lower = Default
/// description`, also a template of a callable type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateTagValueNode {
    /// `name`, never empty.
    pub name: String,
    /// `bound`: the upper bound.
    pub bound: Option<Box<TypeNode>>,
    /// `default`
    pub default: Option<Box<TypeNode>>,
    /// `lowerBound`
    pub lower_bound: Option<Box<TypeNode>>,
    /// `description`, may be empty.
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl TemplateTagValueNode {
    /// `new TemplateTagValueNode($name, $bound, $description, $default,
    /// $lowerBound)`.
    pub fn new(
        name: impl Into<String>,
        bound: Option<TypeNode>,
        description: impl Into<String>,
        default: Option<TypeNode>,
        lower_bound: Option<TypeNode>,
    ) -> Self {
        Self {
            name: name.into(),
            bound: bound.map(Box::new),
            default: default.map(Box::new),
            lower_bound: lower_bound.map(Box::new),
            description: description.into(),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for TemplateTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = self.name.clone();
        if let Some(bound) = &self.bound {
            write!(s, " of {bound}")?;
        }
        if let Some(lower_bound) = &self.lower_bound {
            write!(s, " super {lower_bound}")?;
        }
        if let Some(default) = &self.default {
            write!(s, " = {default}")?;
        }
        write!(s, " {}", self.description)?;
        f.write_str(php_trim(&s))
    }
}

/// PHP's `trim()` with its default characters.
pub(crate) fn php_trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

impl_node!(TemplateTagValueNode);
