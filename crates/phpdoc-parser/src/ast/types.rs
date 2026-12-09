//! Port of the `PHPStan\PhpDocParser\Ast\Type` namespace: the nodes of the
//! PHPDoc type grammar.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/Type/TypeNode.php src/Ast/Type/ArrayShapeItemNode.php src/Ast/Type/ArrayShapeNode.php src/Ast/Type/ArrayShapeUnsealedTypeNode.php src/Ast/Type/ArrayTypeNode.php src/Ast/Type/CallableTypeNode.php src/Ast/Type/CallableTypeParameterNode.php src/Ast/Type/ConditionalTypeForParameterNode.php src/Ast/Type/ConditionalTypeNode.php src/Ast/Type/ConstTypeNode.php src/Ast/Type/FullyQualifiedNameNode.php src/Ast/Type/GenericTypeNode.php src/Ast/Type/IdentifierTypeNode.php src/Ast/Type/IntersectionTypeNode.php src/Ast/Type/InvalidTypeNode.php src/Ast/Type/NameNode.php src/Ast/Type/NameNodeTrait.php src/Ast/Type/NullableTypeNode.php src/Ast/Type/ObjectShapeItemNode.php src/Ast/Type/ObjectShapeNode.php src/Ast/Type/OffsetAccessTypeNode.php src/Ast/Type/RelativeNameNode.php src/Ast/Type/TemplateDeclarationTypeNode.php src/Ast/Type/ThisTypeNode.php src/Ast/Type/UnionTypeNode.php

use std::{error, fmt};

use super::const_expr::{
    ConstExprIntegerNode, ConstExprNode, ConstExprStringNode, ConstFetchNode, write_joined,
};
use super::php_doc::{TemplateTagValueNode, php_trim};
use super::{Attributes, impl_node, impl_node_enum};
use crate::parser::ParserException;

/// `TypeNode`: one variant per class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeNode {
    /// `ArrayShapeNode`
    ArrayShape(ArrayShapeNode),
    /// `ArrayTypeNode`
    Array(ArrayTypeNode),
    /// `CallableTypeNode`
    Callable(CallableTypeNode),
    /// `ConditionalTypeForParameterNode`
    ConditionalForParameter(ConditionalTypeForParameterNode),
    /// `ConditionalTypeNode`
    Conditional(ConditionalTypeNode),
    /// `ConstTypeNode`
    Const(ConstTypeNode),
    /// `FullyQualifiedNameNode`
    FullyQualifiedName(FullyQualifiedNameNode),
    /// `GenericTypeNode`
    Generic(GenericTypeNode),
    /// `IdentifierTypeNode`
    Identifier(IdentifierTypeNode),
    /// `IntersectionTypeNode`
    Intersection(IntersectionTypeNode),
    /// `InvalidTypeNode`
    Invalid(InvalidTypeNode),
    /// `NullableTypeNode`
    Nullable(NullableTypeNode),
    /// `ObjectShapeNode`
    ObjectShape(ObjectShapeNode),
    /// `OffsetAccessTypeNode`
    OffsetAccess(OffsetAccessTypeNode),
    /// `RelativeNameNode`
    RelativeName(RelativeNameNode),
    /// `TemplateDeclarationTypeNode`
    TemplateDeclaration(TemplateDeclarationTypeNode),
    /// `ThisTypeNode`
    This(ThisTypeNode),
    /// `UnionTypeNode`
    Union(UnionTypeNode),
}

impl_node_enum!(TypeNode {
    ArrayShape,
    Array,
    Callable,
    ConditionalForParameter,
    Conditional,
    Const,
    FullyQualifiedName,
    Generic,
    Identifier,
    Intersection,
    Invalid,
    Nullable,
    ObjectShape,
    OffsetAccess,
    RelativeName,
    TemplateDeclaration,
    This,
    Union,
});

impl TypeNode {
    /// The PHP class name without its namespace, e.g. `UnionTypeNode`.
    #[must_use]
    pub const fn class_name(&self) -> &'static str {
        match self {
            Self::ArrayShape(_) => "ArrayShapeNode",
            Self::Array(_) => "ArrayTypeNode",
            Self::Callable(_) => "CallableTypeNode",
            Self::ConditionalForParameter(_) => "ConditionalTypeForParameterNode",
            Self::Conditional(_) => "ConditionalTypeNode",
            Self::Const(_) => "ConstTypeNode",
            Self::FullyQualifiedName(_) => "FullyQualifiedNameNode",
            Self::Generic(_) => "GenericTypeNode",
            Self::Identifier(_) => "IdentifierTypeNode",
            Self::Intersection(_) => "IntersectionTypeNode",
            Self::Invalid(_) => "InvalidTypeNode",
            Self::Nullable(_) => "NullableTypeNode",
            Self::ObjectShape(_) => "ObjectShapeNode",
            Self::OffsetAccess(_) => "OffsetAccessTypeNode",
            Self::RelativeName(_) => "RelativeNameNode",
            Self::TemplateDeclaration(_) => "TemplateDeclarationTypeNode",
            Self::This(_) => "ThisTypeNode",
            Self::Union(_) => "UnionTypeNode",
        }
    }

    /// `new IdentifierTypeNode($name)`.
    pub fn identifier(name: impl Into<String>) -> Self {
        Self::Identifier(IdentifierTypeNode::new(name))
    }
}

/// The key of an array shape item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrayShapeItemKey {
    /// `ConstExprIntegerNode`
    Integer(ConstExprIntegerNode),
    /// `ConstExprStringNode`
    String(ConstExprStringNode),
    /// `ConstFetchNode`
    ConstFetch(ConstFetchNode),
    /// `IdentifierTypeNode`
    Identifier(IdentifierTypeNode),
}

impl_node_enum!(ArrayShapeItemKey {
    Integer,
    String,
    ConstFetch,
    Identifier
});

/// `ArrayShapeItemNode`: `key?: Value`, or a value alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayShapeItemNode {
    /// `keyName`
    pub key_name: Option<ArrayShapeItemKey>,
    /// `optional`
    pub optional: bool,
    /// `valueType`
    pub value_type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ArrayShapeItemNode {
    /// `new ArrayShapeItemNode($keyName, $optional, $valueType)`.
    #[must_use]
    pub fn new(key_name: Option<ArrayShapeItemKey>, optional: bool, value_type: TypeNode) -> Self {
        Self {
            key_name,
            optional,
            value_type: Box::new(value_type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ArrayShapeItemNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key_name {
            Some(key) => write!(
                f,
                "{key}{}: {}",
                if self.optional { "?" } else { "" },
                self.value_type
            ),
            None => write!(f, "{}", self.value_type),
        }
    }
}

/// `ArrayShapeNode::KIND_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayShapeKind {
    /// `KIND_ARRAY`: `array`
    Array,
    /// `KIND_LIST`: `list`
    List,
    /// `KIND_NON_EMPTY_ARRAY`: `non-empty-array`
    NonEmptyArray,
    /// `KIND_NON_EMPTY_LIST`: `non-empty-list`
    NonEmptyList,
}

impl ArrayShapeKind {
    /// The kind as written, e.g. `non-empty-list`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Array => "array",
            Self::List => "list",
            Self::NonEmptyArray => "non-empty-array",
            Self::NonEmptyList => "non-empty-list",
        }
    }

    /// The kind named `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "array" => Self::Array,
            "list" => Self::List,
            "non-empty-array" => Self::NonEmptyArray,
            "non-empty-list" => Self::NonEmptyList,
            _ => return None,
        })
    }
}

/// `ArrayShapeNode`: `array{...}` and its list and non-empty kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayShapeNode {
    /// `items`
    pub items: Vec<ArrayShapeItemNode>,
    /// `sealed`
    pub sealed: bool,
    /// `kind`
    pub kind: ArrayShapeKind,
    /// `unsealedType`
    pub unsealed_type: Option<ArrayShapeUnsealedTypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ArrayShapeNode {
    /// `ArrayShapeNode::createSealed($items, $kind)`.
    #[must_use]
    pub fn create_sealed(items: Vec<ArrayShapeItemNode>, kind: ArrayShapeKind) -> Self {
        Self {
            items,
            sealed: true,
            kind,
            unsealed_type: None,
            attributes: Attributes::default(),
        }
    }

    /// `ArrayShapeNode::createUnsealed($items, $unsealedType, $kind)`.
    #[must_use]
    pub fn create_unsealed(
        items: Vec<ArrayShapeItemNode>,
        unsealed_type: Option<ArrayShapeUnsealedTypeNode>,
        kind: ArrayShapeKind,
    ) -> Self {
        Self {
            items,
            sealed: false,
            kind,
            unsealed_type,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ArrayShapeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut items: Vec<String> = self.items.iter().map(ToString::to_string).collect();
        if !self.sealed {
            items.push(
                self.unsealed_type
                    .as_ref()
                    .map_or_else(|| "...".to_owned(), |unsealed| format!("...{unsealed}")),
            );
        }
        write!(f, "{}{{{}}}", self.kind.as_str(), items.join(", "))
    }
}

/// `ArrayShapeUnsealedTypeNode`: the `<Key, Value>` after `...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayShapeUnsealedTypeNode {
    /// `keyType`
    pub key_type: Option<Box<TypeNode>>,
    /// `valueType`
    pub value_type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ArrayShapeUnsealedTypeNode {
    /// `new ArrayShapeUnsealedTypeNode($valueType, $keyType)`.
    #[must_use]
    pub fn new(value_type: TypeNode, key_type: Option<TypeNode>) -> Self {
        Self {
            key_type: key_type.map(Box::new),
            value_type: Box::new(value_type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ArrayShapeUnsealedTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.key_type {
            Some(key) => write!(f, "<{key}, {}>", self.value_type),
            None => write!(f, "<{}>", self.value_type),
        }
    }
}

/// `ArrayTypeNode`: `Type[]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayTypeNode {
    /// `type`
    pub r#type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ArrayTypeNode {
    /// `new ArrayTypeNode($type)`.
    #[must_use]
    pub fn new(r#type: TypeNode) -> Self {
        Self {
            r#type: Box::new(r#type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ArrayTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self.r#type {
            TypeNode::Callable(_) | TypeNode::Const(_) | TypeNode::Nullable(_) => {
                write!(f, "({})[]", self.r#type)
            }
            _ => write!(f, "{}[]", self.r#type),
        }
    }
}

/// `CallableTypeNode`: `callable<T>(Param $a): Return`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallableTypeNode {
    /// `identifier`: an `IdentifierTypeNode` or a name node.
    pub identifier: Box<TypeNode>,
    /// `templateTypes`
    pub template_types: Vec<TemplateTagValueNode>,
    /// `parameters`
    pub parameters: Vec<CallableTypeParameterNode>,
    /// `returnType`
    pub return_type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl CallableTypeNode {
    /// `new CallableTypeNode($identifier, $parameters, $returnType,
    /// $templateTypes)`.
    #[must_use]
    pub fn new(
        identifier: TypeNode,
        parameters: Vec<CallableTypeParameterNode>,
        return_type: TypeNode,
        template_types: Vec<TemplateTagValueNode>,
    ) -> Self {
        Self {
            identifier: Box::new(identifier),
            template_types,
            parameters,
            return_type: Box::new(return_type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for CallableTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.identifier)?;
        if !self.template_types.is_empty() {
            f.write_str("<")?;
            write_joined(f, &self.template_types, ", ")?;
            f.write_str(">")?;
        }
        f.write_str("(")?;
        write_joined(f, &self.parameters, ", ")?;
        f.write_str("): ")?;
        if let TypeNode::Callable(_) = *self.return_type {
            write!(f, "({})", self.return_type)
        } else {
            write!(f, "{}", self.return_type)
        }
    }
}

/// `CallableTypeParameterNode`: `Type &...$name=`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's three public flags"
)]
pub struct CallableTypeParameterNode {
    /// `type`
    pub r#type: Box<TypeNode>,
    /// `isReference`
    pub is_reference: bool,
    /// `isVariadic`
    pub is_variadic: bool,
    /// `parameterName`, may be empty.
    pub parameter_name: String,
    /// `isOptional`
    pub is_optional: bool,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl CallableTypeParameterNode {
    /// `new CallableTypeParameterNode($type, $isReference, $isVariadic,
    /// $parameterName, $isOptional)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub fn new(
        r#type: TypeNode,
        is_reference: bool,
        is_variadic: bool,
        parameter_name: impl Into<String>,
        is_optional: bool,
    ) -> Self {
        Self {
            r#type: Box::new(r#type),
            is_reference,
            is_variadic,
            parameter_name: parameter_name.into(),
            is_optional,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for CallableTypeParameterNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = format!(
            "{} {}{}{}",
            self.r#type,
            if self.is_reference { "&" } else { "" },
            if self.is_variadic { "..." } else { "" },
            self.parameter_name
        );
        write!(
            f,
            "{}{}",
            php_trim(&s),
            if self.is_optional { "=" } else { "" }
        )
    }
}

/// `ConditionalTypeForParameterNode`: `($param is Target ? If : Else)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalTypeForParameterNode {
    /// `parameterName`
    pub parameter_name: String,
    /// `targetType`
    pub target_type: Box<TypeNode>,
    /// `if`
    pub r#if: Box<TypeNode>,
    /// `else`
    pub r#else: Box<TypeNode>,
    /// `negated`
    pub negated: bool,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConditionalTypeForParameterNode {
    /// `new ConditionalTypeForParameterNode($parameterName, $targetType,
    /// $if, $else, $negated)`.
    #[must_use]
    pub fn new(
        parameter_name: impl Into<String>,
        target_type: TypeNode,
        r#if: TypeNode,
        r#else: TypeNode,
        negated: bool,
    ) -> Self {
        Self {
            parameter_name: parameter_name.into(),
            target_type: Box::new(target_type),
            r#if: Box::new(r#if),
            r#else: Box::new(r#else),
            negated,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConditionalTypeForParameterNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({} {} {} ? {} : {})",
            self.parameter_name,
            if self.negated { "is not" } else { "is" },
            self.target_type,
            self.r#if,
            self.r#else
        )
    }
}

/// `ConditionalTypeNode`: `(Subject is Target ? If : Else)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalTypeNode {
    /// `subjectType`
    pub subject_type: Box<TypeNode>,
    /// `targetType`
    pub target_type: Box<TypeNode>,
    /// `if`
    pub r#if: Box<TypeNode>,
    /// `else`
    pub r#else: Box<TypeNode>,
    /// `negated`
    pub negated: bool,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConditionalTypeNode {
    /// `new ConditionalTypeNode($subjectType, $targetType, $if, $else,
    /// $negated)`.
    #[must_use]
    pub fn new(
        subject_type: TypeNode,
        target_type: TypeNode,
        r#if: TypeNode,
        r#else: TypeNode,
        negated: bool,
    ) -> Self {
        Self {
            subject_type: Box::new(subject_type),
            target_type: Box::new(target_type),
            r#if: Box::new(r#if),
            r#else: Box::new(r#else),
            negated,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConditionalTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "?Foo is Bar ? ... : ..." reads as a nullable type followed by
        // something else, so the subject keeps the parentheses it was read
        // with
        let subject = if let TypeNode::Nullable(_) = *self.subject_type {
            format!("({})", self.subject_type)
        } else {
            self.subject_type.to_string()
        };
        write!(
            f,
            "({subject} {} {} ? {} : {})",
            if self.negated { "is not" } else { "is" },
            self.target_type,
            self.r#if,
            self.r#else
        )
    }
}

/// `ConstTypeNode`: a constant expression used as a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstTypeNode {
    /// `constExpr`
    pub const_expr: ConstExprNode,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ConstTypeNode {
    /// `new ConstTypeNode($constExpr)`.
    #[must_use]
    pub fn new(const_expr: ConstExprNode) -> Self {
        Self {
            const_expr,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ConstTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.const_expr)
    }
}

/// `NameNode` and `NameNodeTrait`: what a class name node offers.
pub trait NameNode: fmt::Display {
    /// `name`: the name without a leading backslash, e.g. `Foo\Bar`.
    fn name(&self) -> &str;

    /// `toCodeString()`: the name as written in PHPDoc, e.g. `\Foo\Bar`
    /// or `Bar`.
    fn to_code_string(&self) -> String;

    /// `isFullyQualified()`.
    fn is_fully_qualified(&self) -> bool;

    /// `toString()`: the same as [`NameNode::name`].
    fn to_name_string(&self) -> &str {
        self.name()
    }

    /// `getParts()`: the name split at `\`.
    fn get_parts(&self) -> Vec<&str> {
        self.name().split('\\').collect()
    }

    /// `getFirst()`.
    fn get_first(&self) -> &str {
        self.name().split('\\').next().unwrap_or_default()
    }

    /// `getLast()`.
    fn get_last(&self) -> &str {
        self.name().rsplit('\\').next().unwrap_or_default()
    }
}

/// `FullyQualifiedNameNode`: `\Foo\Bar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullyQualifiedNameNode {
    /// `name`, without a leading backslash.
    pub name: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl FullyQualifiedNameNode {
    /// `new FullyQualifiedNameNode($name)`: `name` with or without a
    /// leading backslash.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.trim_start_matches('\\').to_owned(),
            attributes: Attributes::default(),
        }
    }
}

impl NameNode for FullyQualifiedNameNode {
    fn name(&self) -> &str {
        &self.name
    }

    fn to_code_string(&self) -> String {
        format!("\\{}", self.name)
    }

    fn is_fully_qualified(&self) -> bool {
        true
    }
}

impl fmt::Display for FullyQualifiedNameNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_code_string())
    }
}

/// `RelativeNameNode`: `Foo\Bar`, relative to the namespace and uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeNameNode {
    /// `name`
    pub name: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

/// PHP's `InvalidArgumentException` from `new RelativeNameNode()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidArgumentException(pub String);

impl fmt::Display for InvalidArgumentException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl error::Error for InvalidArgumentException {}

impl RelativeNameNode {
    /// `new RelativeNameNode($name)`; a name with a leading backslash is
    /// refused.
    pub fn new(name: &str) -> Result<Self, InvalidArgumentException> {
        if name.starts_with('\\') {
            return Err(InvalidArgumentException(format!(
                "Name {name} is fully qualified, use FullyQualifiedNameNode."
            )));
        }
        Ok(Self {
            name: name.to_owned(),
            attributes: Attributes::default(),
        })
    }
}

impl NameNode for RelativeNameNode {
    fn name(&self) -> &str {
        &self.name
    }

    fn to_code_string(&self) -> String {
        self.name.clone()
    }

    fn is_fully_qualified(&self) -> bool {
        false
    }
}

impl fmt::Display for RelativeNameNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// `GenericTypeNode::VARIANCE_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variance {
    /// `VARIANCE_INVARIANT`
    Invariant,
    /// `VARIANCE_COVARIANT`
    Covariant,
    /// `VARIANCE_CONTRAVARIANT`
    Contravariant,
    /// `VARIANCE_BIVARIANT`
    Bivariant,
}

impl Variance {
    /// The constant's value, e.g. `covariant`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invariant => "invariant",
            Self::Covariant => "covariant",
            Self::Contravariant => "contravariant",
            Self::Bivariant => "bivariant",
        }
    }
}

/// `GenericTypeNode`: `Type<A, covariant B, *>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericTypeNode {
    /// `type`: an `IdentifierTypeNode` or a name node.
    pub r#type: Box<TypeNode>,
    /// `genericTypes`
    pub generic_types: Vec<TypeNode>,
    /// `variances`
    pub variances: Vec<Variance>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl GenericTypeNode {
    /// `new GenericTypeNode($type, $genericTypes, $variances)`.
    #[must_use]
    pub fn new(r#type: TypeNode, generic_types: Vec<TypeNode>, variances: Vec<Variance>) -> Self {
        Self {
            r#type: Box::new(r#type),
            generic_types,
            variances,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for GenericTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let generic_types: Vec<String> = self
            .generic_types
            .iter()
            .enumerate()
            .map(|(i, t)| {
                match self
                    .variances
                    .get(i)
                    .copied()
                    .unwrap_or(Variance::Invariant)
                {
                    Variance::Invariant => t.to_string(),
                    Variance::Bivariant => "*".to_owned(),
                    variance => format!("{} {t}", variance.as_str()),
                }
            })
            .collect();
        write!(f, "{}<{}>", self.r#type, generic_types.join(", "))
    }
}

/// `IdentifierTypeNode`: a keyword or class name, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifierTypeNode {
    /// `name`
    pub name: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl IdentifierTypeNode {
    /// `new IdentifierTypeNode($name)`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for IdentifierTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Writes `(A | B)` or `(A & B)`; nullable members keep parentheses.
fn write_compound(f: &mut fmt::Formatter<'_>, types: &[TypeNode], separator: &str) -> fmt::Result {
    let parts: Vec<String> = types
        .iter()
        .map(|t| match t {
            TypeNode::Nullable(_) => format!("({t})"),
            _ => t.to_string(),
        })
        .collect();
    write!(f, "({})", parts.join(separator))
}

/// `IntersectionTypeNode`: `(A & B)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntersectionTypeNode {
    /// `types`
    pub types: Vec<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl IntersectionTypeNode {
    /// `new IntersectionTypeNode($types)`.
    #[must_use]
    pub fn new(types: Vec<TypeNode>) -> Self {
        Self {
            types,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for IntersectionTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_compound(f, &self.types, " & ")
    }
}

/// `InvalidTypeNode`: a type that could not be parsed; it keeps the
/// parse error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidTypeNode {
    exception: ParserException,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl InvalidTypeNode {
    /// `new InvalidTypeNode($exception)`.
    #[must_use]
    pub fn new(exception: ParserException) -> Self {
        Self {
            exception,
            attributes: Attributes::default(),
        }
    }

    /// `getException()`.
    #[must_use]
    pub fn get_exception(&self) -> ParserException {
        self.exception.clone()
    }
}

impl fmt::Display for InvalidTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("*Invalid type*")
    }
}

/// `NullableTypeNode`: `?Type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NullableTypeNode {
    /// `type`
    pub r#type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl NullableTypeNode {
    /// `new NullableTypeNode($type)`.
    #[must_use]
    pub fn new(r#type: TypeNode) -> Self {
        Self {
            r#type: Box::new(r#type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for NullableTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let TypeNode::Nullable(_) = *self.r#type {
            // "??Foo" is no type at all, so the one written inside keeps the
            // parentheses it was read with
            write!(f, "?({})", self.r#type)
        } else {
            write!(f, "?{}", self.r#type)
        }
    }
}

/// The key of an object shape item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectShapeItemKey {
    /// `ConstExprStringNode`
    String(ConstExprStringNode),
    /// `IdentifierTypeNode`
    Identifier(IdentifierTypeNode),
}

impl_node_enum!(ObjectShapeItemKey { String, Identifier });

/// `ObjectShapeItemNode`: `key?: Value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectShapeItemNode {
    /// `keyName`
    pub key_name: ObjectShapeItemKey,
    /// `optional`
    pub optional: bool,
    /// `valueType`
    pub value_type: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ObjectShapeItemNode {
    /// `new ObjectShapeItemNode($keyName, $optional, $valueType)`.
    #[must_use]
    pub fn new(key_name: ObjectShapeItemKey, optional: bool, value_type: TypeNode) -> Self {
        Self {
            key_name,
            optional,
            value_type: Box::new(value_type),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ObjectShapeItemNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}: {}",
            self.key_name,
            if self.optional { "?" } else { "" },
            self.value_type
        )
    }
}

/// `ObjectShapeNode`: `object{...}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectShapeNode {
    /// `items`
    pub items: Vec<ObjectShapeItemNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ObjectShapeNode {
    /// `new ObjectShapeNode($items)`.
    #[must_use]
    pub fn new(items: Vec<ObjectShapeItemNode>) -> Self {
        Self {
            items,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for ObjectShapeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("object{")?;
        write_joined(f, &self.items, ", ")?;
        f.write_str("}")
    }
}

/// `OffsetAccessTypeNode`: `Type[Offset]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffsetAccessTypeNode {
    /// `type`
    pub r#type: Box<TypeNode>,
    /// `offset`
    pub offset: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl OffsetAccessTypeNode {
    /// `new OffsetAccessTypeNode($type, $offset)`.
    #[must_use]
    pub fn new(r#type: TypeNode, offset: TypeNode) -> Self {
        Self {
            r#type: Box::new(r#type),
            offset: Box::new(offset),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for OffsetAccessTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self.r#type {
            TypeNode::Callable(_) | TypeNode::Nullable(_) => {
                write!(f, "({})[{}]", self.r#type, self.offset)
            }
            _ => write!(f, "{}[{}]", self.r#type, self.offset),
        }
    }
}

/// `TemplateDeclarationTypeNode`: `T of Bound` in a generic argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateDeclarationTypeNode {
    /// `name`
    pub name: String,
    /// `bound`
    pub bound: Box<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl TemplateDeclarationTypeNode {
    /// `new TemplateDeclarationTypeNode($name, $bound)`.
    pub fn new(name: impl Into<String>, bound: TypeNode) -> Self {
        Self {
            name: name.into(),
            bound: Box::new(bound),
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for TemplateDeclarationTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} of {}", self.name, self.bound)
    }
}

/// `ThisTypeNode`: `$this`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThisTypeNode {
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ThisTypeNode {
    /// `new ThisTypeNode()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl fmt::Display for ThisTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("$this")
    }
}

/// `UnionTypeNode`: `(A | B)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionTypeNode {
    /// `types`
    pub types: Vec<TypeNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl UnionTypeNode {
    /// `new UnionTypeNode($types)`.
    #[must_use]
    pub fn new(types: Vec<TypeNode>) -> Self {
        Self {
            types,
            attributes: Attributes::default(),
        }
    }
}

impl fmt::Display for UnionTypeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_compound(f, &self.types, " | ")
    }
}

impl_node!(
    ArrayShapeItemNode,
    ArrayShapeNode,
    ArrayShapeUnsealedTypeNode,
    ArrayTypeNode,
    CallableTypeNode,
    CallableTypeParameterNode,
    ConditionalTypeForParameterNode,
    ConditionalTypeNode,
    ConstTypeNode,
    FullyQualifiedNameNode,
    GenericTypeNode,
    IdentifierTypeNode,
    IntersectionTypeNode,
    InvalidTypeNode,
    NullableTypeNode,
    ObjectShapeItemNode,
    ObjectShapeNode,
    OffsetAccessTypeNode,
    RelativeNameNode,
    TemplateDeclarationTypeNode,
    ThisTypeNode,
    UnionTypeNode,
);
