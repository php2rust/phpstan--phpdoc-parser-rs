//! Any node, whatever its class: what PHP's `Node` type hints accept.
//!
//! The parsers build typed trees ([`TypeNode`], [`ConstExprNode`], ...).
//! The traverser and the printer walk a tree without knowing its classes,
//! as PHP does with `get_object_vars()`: [`AnyNode`] owns a node of any
//! class, [`AnyNodeRef`] borrows one, and each class lists its public
//! properties in PHP's declaration order.
//!
//! Upstream: none

use std::{fmt, mem};

use php2rs_compatibility_tools::value::string::PhpString;

use super::const_expr::{
    ConstExprArrayItemNode, ConstExprArrayNode, ConstExprFalseNode, ConstExprFloatNode,
    ConstExprIntegerNode, ConstExprNode, ConstExprNullNode, ConstExprStringNode, ConstExprTrueNode,
    ConstFetchNode, DoctrineConstExprStringNode, QuoteType,
};
use super::php_doc::doctrine::{
    DoctrineAnnotation, DoctrineArgument, DoctrineArray, DoctrineArrayItem, DoctrineArrayKey,
    DoctrineTagValueNode, DoctrineValue,
};
use super::php_doc::{
    AssertTagMethodValueNode, AssertTagPropertyValueNode, AssertTagValueNode,
    DeprecatedTagValueNode, ExtendsTagValueNode, GenericTagValueNode, ImplementsTagValueNode,
    InvalidTagValueNode, MethodTagValueNode, MethodTagValueParameterNode, MixinTagValueNode,
    ParamClosureThisTagValueNode, ParamImmediatelyInvokedCallableTagValueNode,
    ParamLaterInvokedCallableTagValueNode, ParamOutTagValueNode, ParamTagValueNode,
    PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode, PhpDocTextNode,
    PropertyTagValueNode, PureUnlessCallableIsImpureTagValueNode,
    PureUnlessParameterIsPassedTagValueNode, RequireExtendsTagValueNode,
    RequireImplementsTagValueNode, ReturnTagValueNode, SealedTagValueNode, SelfOutTagValueNode,
    TemplateTagValueNode, ThrowsTagValueNode, TypeAliasImportTagValueNode, TypeAliasTagValueNode,
    TypelessParamTagValueNode, UsesTagValueNode, VarTagValueNode,
};
use super::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeKind, ArrayShapeNode,
    ArrayShapeUnsealedTypeNode, ArrayTypeNode, CallableTypeNode, CallableTypeParameterNode,
    ConditionalTypeForParameterNode, ConditionalTypeNode, ConstTypeNode, FullyQualifiedNameNode,
    GenericTypeNode, IdentifierTypeNode, IntersectionTypeNode, InvalidTypeNode, NullableTypeNode,
    ObjectShapeItemKey, ObjectShapeItemNode, ObjectShapeNode, OffsetAccessTypeNode,
    RelativeNameNode, TemplateDeclarationTypeNode, ThisTypeNode, TypeNode, UnionTypeNode, Variance,
};
use super::{Attributes, LogicException, Node};

/// A property value that is not a node, as PHP's `===` compares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar<'a> {
    /// `null`
    Null,
    /// A bool.
    Bool(bool),
    /// An int (`ConstExprStringNode::$quoteType`).
    Int(i64),
    /// A string.
    Str(&'a str),
    /// A byte string (`ConstExprStringNode::$value`).
    Bytes(&'a [u8]),
}

/// One public property of a node, read.
#[derive(Debug, Clone)]
pub enum Prop<'a> {
    /// A scalar.
    Scalar(Scalar<'a>),
    /// A list of scalars (`GenericTypeNode::$variances`).
    Scalars(Vec<Scalar<'a>>),
    /// A node, or `null`.
    Node(Option<AnyNodeRef<'a>>),
    /// A list of nodes.
    List(Vec<AnyNodeRef<'a>>),
}

/// One public property of a node, to change.
pub enum PropMut<'a> {
    /// A scalar, or a list of scalars: the traverser leaves them alone.
    Scalar,
    /// A node, or `null`.
    Node(&'a mut dyn Slot),
    /// A list of nodes.
    List(&'a mut dyn ListSlot),
}

impl fmt::Debug for PropMut<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Scalar => "Scalar",
            Self::Node(_) => "Node",
            Self::List(_) => "List",
        })
    }
}

/// A property that holds a node (or `null`).
pub trait Slot {
    /// The node, if any.
    fn view(&self) -> Option<AnyNodeRef<'_>>;

    /// Takes the node out; a required property keeps a placeholder until
    /// [`Slot::put`] fills it again.
    fn take(&mut self) -> Option<AnyNode>;

    /// Puts a node in; a node of a class the property cannot hold is an
    /// error.
    fn put(&mut self, node: AnyNode) -> Result<(), LogicException>;
}

/// A property that holds a list of nodes.
pub trait ListSlot {
    /// The nodes.
    fn view(&self) -> Vec<AnyNodeRef<'_>>;

    /// Takes the nodes out.
    fn take_all(&mut self) -> Vec<AnyNode>;

    /// Puts nodes in; a node of a class the list cannot hold is an
    /// error.
    fn put_all(&mut self, nodes: Vec<AnyNode>) -> Result<(), LogicException>;
}

/// A node put in a property that cannot hold its class (no upstream
/// message: PHP throws a `TypeError`, or for an array item takes the
/// node).
fn misplaced(node: &AnyNode) -> LogicException {
    LogicException(format!(
        "Trying to replace a node with {}",
        node.class_name()
    ))
}

/// A value of a node property type: a node class or one of the enums
/// that stand for a PHP interface or union type.
pub trait NodeValue: Sized + Into<AnyNode> + TryFrom<AnyNode, Error = AnyNode> {
    /// The node, borrowed.
    fn view(&self) -> AnyNodeRef<'_>;
}

/// What a required node property holds while the traverser has its node
/// out.
pub trait Placeholder {
    /// A cheap node of the property's type.
    fn placeholder() -> Self;
}

impl<T: NodeValue> ListSlot for Vec<T> {
    fn view(&self) -> Vec<AnyNodeRef<'_>> {
        self.iter().map(NodeValue::view).collect()
    }

    fn take_all(&mut self) -> Vec<AnyNode> {
        mem::take(self).into_iter().map(Into::into).collect()
    }

    fn put_all(&mut self, nodes: Vec<AnyNode>) -> Result<(), LogicException> {
        let mut out = Self::with_capacity(nodes.len());
        for node in nodes {
            out.push(T::try_from(node).map_err(|node| misplaced(&node))?);
        }
        *self = out;
        Ok(())
    }
}

/// Implements [`Slot`] for a node value type `T`, and for `Box<T>`,
/// `Option<T>` and `Option<Box<T>>`; `T` and `Box<T>` need a
/// [`Placeholder`].
macro_rules! slots {
    (required: $($ty:ty),+ ; optional: $($opt:ty),+ $(,)?) => {
        $(
            impl Slot for $ty {
                fn view(&self) -> Option<AnyNodeRef<'_>> {
                    Some(NodeValue::view(self))
                }

                fn take(&mut self) -> Option<AnyNode> {
                    Some(mem::replace(self, Placeholder::placeholder()).into())
                }

                fn put(&mut self, node: AnyNode) -> Result<(), LogicException> {
                    *self = <$ty>::try_from(node).map_err(|node| misplaced(&node))?;
                    Ok(())
                }
            }

            impl Slot for Box<$ty> {
                fn view(&self) -> Option<AnyNodeRef<'_>> {
                    Some(NodeValue::view(&**self))
                }

                fn take(&mut self) -> Option<AnyNode> {
                    Some(mem::replace(&mut **self, Placeholder::placeholder()).into())
                }

                fn put(&mut self, node: AnyNode) -> Result<(), LogicException> {
                    **self = <$ty>::try_from(node).map_err(|node| misplaced(&node))?;
                    Ok(())
                }
            }
        )+
        $(
            impl Slot for Option<$opt> {
                fn view(&self) -> Option<AnyNodeRef<'_>> {
                    self.as_ref().map(NodeValue::view)
                }

                fn take(&mut self) -> Option<AnyNode> {
                    Option::take(self).map(Into::into)
                }

                fn put(&mut self, node: AnyNode) -> Result<(), LogicException> {
                    *self = Some(<$opt>::try_from(node).map_err(|node| misplaced(&node))?);
                    Ok(())
                }
            }

            impl Slot for Option<Box<$opt>> {
                fn view(&self) -> Option<AnyNodeRef<'_>> {
                    self.as_deref().map(NodeValue::view)
                }

                fn take(&mut self) -> Option<AnyNode> {
                    Option::take(self).map(|node| (*node).into())
                }

                fn put(&mut self, node: AnyNode) -> Result<(), LogicException> {
                    *self = Some(Box::new(<$opt>::try_from(node).map_err(|node| misplaced(&node))?));
                    Ok(())
                }
            }
        )+
    };
}

slots!(
    required: TypeNode, ConstExprNode, PhpDocTagValueNode, GenericTypeNode, DoctrineAnnotation,
        ObjectShapeItemKey, DoctrineValue;
    optional: TypeNode, ConstExprNode, IdentifierTypeNode, ArrayShapeItemKey, DoctrineArrayKey,
        ArrayShapeUnsealedTypeNode,
);

impl Placeholder for TypeNode {
    fn placeholder() -> Self {
        Self::This(ThisTypeNode::new())
    }
}

impl Placeholder for ConstExprNode {
    fn placeholder() -> Self {
        Self::Null(ConstExprNullNode::new())
    }
}

impl Placeholder for PhpDocTagValueNode {
    fn placeholder() -> Self {
        Self::Generic(GenericTagValueNode::new(""))
    }
}

impl Placeholder for GenericTypeNode {
    fn placeholder() -> Self {
        Self::new(TypeNode::placeholder(), Vec::new(), Vec::new())
    }
}

impl Placeholder for DoctrineAnnotation {
    fn placeholder() -> Self {
        Self::new("", Vec::new())
    }
}

impl Placeholder for ObjectShapeItemKey {
    fn placeholder() -> Self {
        Self::Identifier(IdentifierTypeNode::new(""))
    }
}

impl Placeholder for DoctrineValue {
    fn placeholder() -> Self {
        Self::Identifier(IdentifierTypeNode::new(""))
    }
}

/// A property value that is not a node.
pub trait AsScalar {
    /// The value as PHP's `===` compares it.
    fn as_scalar(&self) -> Scalar<'_>;
}

impl AsScalar for String {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Str(self)
    }
}

impl AsScalar for Option<String> {
    fn as_scalar(&self) -> Scalar<'_> {
        self.as_deref().map_or(Scalar::Null, Scalar::Str)
    }
}

impl AsScalar for bool {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Bool(*self)
    }
}

impl AsScalar for PhpString {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Bytes(&self[..])
    }
}

impl AsScalar for QuoteType {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Int(*self as i64)
    }
}

impl AsScalar for ArrayShapeKind {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Str(self.as_str())
    }
}

impl AsScalar for Variance {
    fn as_scalar(&self) -> Scalar<'_> {
        Scalar::Str(self.as_str())
    }
}

/// The public properties of a node class, in PHP's declaration order.
pub trait Properties {
    /// The properties, read.
    fn props(&self) -> Vec<(&'static str, Prop<'_>)>;

    /// The properties, to change.
    fn props_mut(&mut self) -> Vec<(&'static str, PropMut<'_>)>;
}

/// Implements [`Properties`]: `field: "phpName" kind`, kind being
/// `scalar`, `scalars` (a list of scalars), `node` or `list`.
macro_rules! properties {
    ($($ty:ty { $($field:ident: $php:literal $kind:ident),* $(,)? })+) => {
        $(
            impl Properties for $ty {
                #[allow(unused_variables, reason = "classes without properties")]
                fn props(&self) -> Vec<(&'static str, Prop<'_>)> {
                    vec![$(($php, properties!(@read $kind self.$field)),)*]
                }

                #[allow(unused_variables, reason = "classes without properties")]
                fn props_mut(&mut self) -> Vec<(&'static str, PropMut<'_>)> {
                    let Self { $($field,)* .. } = self;
                    vec![$(($php, properties!(@write $kind $field)),)*]
                }
            }
        )+
    };
    (@read scalar $value:expr) => { Prop::Scalar(AsScalar::as_scalar(&$value)) };
    (@read scalars $value:expr) => {
        Prop::Scalars($value.iter().map(AsScalar::as_scalar).collect())
    };
    (@read node $value:expr) => { Prop::Node(Slot::view(&$value)) };
    (@read list $value:expr) => { Prop::List(ListSlot::view(&$value)) };
    (@write scalar $value:ident) => { { let _ = $value; PropMut::Scalar } };
    (@write scalars $value:ident) => { { let _ = $value; PropMut::Scalar } };
    (@write node $value:ident) => { PropMut::Node($value) };
    (@write list $value:ident) => { PropMut::List($value) };
}

properties! {
    ConstExprArrayItemNode { key: "key" node, value: "value" node }
    ConstExprArrayNode { items: "items" list }
    ConstExprFalseNode {}
    ConstExprFloatNode { value: "value" scalar }
    ConstExprIntegerNode { value: "value" scalar }
    ConstExprNullNode {}
    ConstExprStringNode { value: "value" scalar, quote_type: "quoteType" scalar }
    ConstExprTrueNode {}
    ConstFetchNode { class_name: "className" scalar, name: "name" scalar }
    DoctrineConstExprStringNode { value: "value" scalar }
    AssertTagMethodValueNode {
        r#type: "type" node, parameter: "parameter" scalar, method: "method" scalar,
        is_negated: "isNegated" scalar, is_equality: "isEquality" scalar,
        description: "description" scalar,
    }
    AssertTagPropertyValueNode {
        r#type: "type" node, parameter: "parameter" scalar, property: "property" scalar,
        is_negated: "isNegated" scalar, is_equality: "isEquality" scalar,
        description: "description" scalar,
    }
    AssertTagValueNode {
        r#type: "type" node, parameter: "parameter" scalar, is_negated: "isNegated" scalar,
        is_equality: "isEquality" scalar, description: "description" scalar,
    }
    DeprecatedTagValueNode { description: "description" scalar }
    DoctrineAnnotation { name: "name" scalar, arguments: "arguments" list }
    DoctrineArgument { key: "key" node, value: "value" node }
    DoctrineArray { items: "items" list }
    DoctrineArrayItem { key: "key" node, value: "value" node }
    DoctrineTagValueNode { annotation: "annotation" node, description: "description" scalar }
    ExtendsTagValueNode { r#type: "type" node, description: "description" scalar }
    GenericTagValueNode { value: "value" scalar }
    ImplementsTagValueNode { r#type: "type" node, description: "description" scalar }
    InvalidTagValueNode { value: "value" scalar }
    MethodTagValueNode {
        is_static: "isStatic" scalar, return_type: "returnType" node,
        method_name: "methodName" scalar, template_types: "templateTypes" list,
        parameters: "parameters" list, description: "description" scalar,
    }
    MethodTagValueParameterNode {
        r#type: "type" node, is_reference: "isReference" scalar,
        is_variadic: "isVariadic" scalar, parameter_name: "parameterName" scalar,
        default_value: "defaultValue" node,
    }
    MixinTagValueNode { r#type: "type" node, description: "description" scalar }
    ParamClosureThisTagValueNode {
        r#type: "type" node, parameter_name: "parameterName" scalar,
        description: "description" scalar,
    }
    ParamImmediatelyInvokedCallableTagValueNode {
        parameter_name: "parameterName" scalar, description: "description" scalar,
    }
    ParamLaterInvokedCallableTagValueNode {
        parameter_name: "parameterName" scalar, description: "description" scalar,
    }
    ParamOutTagValueNode {
        r#type: "type" node, parameter_name: "parameterName" scalar,
        description: "description" scalar,
    }
    ParamTagValueNode {
        r#type: "type" node, is_reference: "isReference" scalar,
        is_variadic: "isVariadic" scalar, parameter_name: "parameterName" scalar,
        description: "description" scalar,
    }
    PhpDocNode { children: "children" list }
    PhpDocTagNode { name: "name" scalar, value: "value" node }
    PhpDocTextNode { text: "text" scalar }
    PropertyTagValueNode {
        r#type: "type" node, property_name: "propertyName" scalar,
        description: "description" scalar,
    }
    PureUnlessCallableIsImpureTagValueNode {
        parameter_name: "parameterName" scalar, description: "description" scalar,
    }
    PureUnlessParameterIsPassedTagValueNode {
        parameter_name: "parameterName" scalar, description: "description" scalar,
    }
    RequireExtendsTagValueNode { r#type: "type" node, description: "description" scalar }
    RequireImplementsTagValueNode { r#type: "type" node, description: "description" scalar }
    ReturnTagValueNode { r#type: "type" node, description: "description" scalar }
    SealedTagValueNode { r#type: "type" node, description: "description" scalar }
    SelfOutTagValueNode { r#type: "type" node, description: "description" scalar }
    TemplateTagValueNode {
        name: "name" scalar, bound: "bound" node, default: "default" node,
        lower_bound: "lowerBound" node, description: "description" scalar,
    }
    ThrowsTagValueNode { r#type: "type" node, description: "description" scalar }
    TypeAliasImportTagValueNode {
        imported_alias: "importedAlias" scalar, imported_from: "importedFrom" node,
        imported_as: "importedAs" scalar,
    }
    TypeAliasTagValueNode {
        alias: "alias" scalar, template_types: "templateTypes" list, r#type: "type" node,
    }
    TypelessParamTagValueNode {
        is_reference: "isReference" scalar, is_variadic: "isVariadic" scalar,
        parameter_name: "parameterName" scalar, description: "description" scalar,
    }
    UsesTagValueNode { r#type: "type" node, description: "description" scalar }
    VarTagValueNode {
        r#type: "type" node, variable_name: "variableName" scalar,
        description: "description" scalar,
    }
    ArrayShapeItemNode {
        key_name: "keyName" node, optional: "optional" scalar, value_type: "valueType" node,
    }
    ArrayShapeNode {
        items: "items" list, sealed: "sealed" scalar, kind: "kind" scalar,
        unsealed_type: "unsealedType" node,
    }
    ArrayShapeUnsealedTypeNode { key_type: "keyType" node, value_type: "valueType" node }
    ArrayTypeNode { r#type: "type" node }
    CallableTypeNode {
        identifier: "identifier" node, template_types: "templateTypes" list,
        parameters: "parameters" list, return_type: "returnType" node,
    }
    CallableTypeParameterNode {
        r#type: "type" node, is_reference: "isReference" scalar,
        is_variadic: "isVariadic" scalar, parameter_name: "parameterName" scalar,
        is_optional: "isOptional" scalar,
    }
    ConditionalTypeForParameterNode {
        parameter_name: "parameterName" scalar, target_type: "targetType" node,
        r#if: "if" node, r#else: "else" node, negated: "negated" scalar,
    }
    ConditionalTypeNode {
        subject_type: "subjectType" node, target_type: "targetType" node, r#if: "if" node,
        r#else: "else" node, negated: "negated" scalar,
    }
    ConstTypeNode { const_expr: "constExpr" node }
    FullyQualifiedNameNode { name: "name" scalar }
    GenericTypeNode {
        r#type: "type" node, generic_types: "genericTypes" list, variances: "variances" scalars,
    }
    IdentifierTypeNode { name: "name" scalar }
    IntersectionTypeNode { types: "types" list }
    InvalidTypeNode {}
    NullableTypeNode { r#type: "type" node }
    ObjectShapeItemNode {
        key_name: "keyName" node, optional: "optional" scalar, value_type: "valueType" node,
    }
    ObjectShapeNode { items: "items" list }
    OffsetAccessTypeNode { r#type: "type" node, offset: "offset" node }
    RelativeNameNode { name: "name" scalar }
    TemplateDeclarationTypeNode { name: "name" scalar, bound: "bound" node }
    ThisTypeNode {}
    UnionTypeNode { types: "types" list }
}

/// Builds [`AnyNode`] and [`AnyNodeRef`] from the node classes and their
/// PHP namespaces.
macro_rules! any_node {
    ($($class:ident in $ns:literal),+ $(,)?) => {
        /// A node of any class, owned: one variant per PHP class.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum AnyNode {
            $(
                #[doc = concat!("`", stringify!($class), "`")]
                $class($class),
            )+
        }

        /// A node of any class, borrowed.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum AnyNodeRef<'a> {
            $(
                #[doc = concat!("`", stringify!($class), "`")]
                $class(&'a $class),
            )+
        }

        $(
            impl From<$class> for AnyNode {
                fn from(node: $class) -> Self {
                    Self::$class(node)
                }
            }

            impl TryFrom<AnyNode> for $class {
                type Error = AnyNode;

                fn try_from(node: AnyNode) -> Result<Self, AnyNode> {
                    match node {
                        AnyNode::$class(node) => Ok(node),
                        other => Err(other),
                    }
                }
            }

            impl<'a> From<&'a $class> for AnyNodeRef<'a> {
                fn from(node: &'a $class) -> Self {
                    Self::$class(node)
                }
            }

            impl NodeValue for $class {
                fn view(&self) -> AnyNodeRef<'_> {
                    AnyNodeRef::$class(self)
                }
            }
        )+

        impl AnyNode {
            /// The node, borrowed.
            #[must_use]
            pub const fn view(&self) -> AnyNodeRef<'_> {
                match self {
                    $(Self::$class(node) => AnyNodeRef::$class(node),)+
                }
            }

            /// The properties, to change.
            pub fn props_mut(&mut self) -> Vec<(&'static str, PropMut<'_>)> {
                match self {
                    $(Self::$class(node) => node.props_mut(),)+
                }
            }

        }

        impl Node for AnyNode {
            fn attributes(&self) -> &Attributes {
                self.view().attributes()
            }

            fn attributes_mut(&mut self) -> &mut Attributes {
                match self {
                    $(Self::$class(node) => &mut node.attributes,)+
                }
            }
        }

        impl<'a> AnyNodeRef<'a> {
            /// `get_class($node)`: the fully qualified class name.
            #[must_use]
            pub const fn class_name(self) -> &'static str {
                match self {
                    $(
                        Self::$class(_) => concat!(
                            "PHPStan\\PhpDocParser\\Ast\\", $ns, "\\", stringify!($class)
                        ),
                    )+
                }
            }

            /// The class name without its namespace.
            #[must_use]
            pub const fn short_class_name(self) -> &'static str {
                match self {
                    $(Self::$class(_) => stringify!($class),)+
                }
            }

            /// The node's attributes.
            #[must_use]
            pub const fn attributes(self) -> &'a Attributes {
                match self {
                    $(Self::$class(node) => &node.attributes,)+
                }
            }

            /// The properties, in PHP's declaration order.
            #[must_use]
            pub fn props(self) -> Vec<(&'static str, Prop<'a>)> {
                match self {
                    $(Self::$class(node) => node.props(),)+
                }
            }

            /// A copy of the node.
            #[must_use]
            pub fn to_owned_node(self) -> AnyNode {
                match self {
                    $(Self::$class(node) => AnyNode::$class(node.clone()),)+
                }
            }
        }

        impl fmt::Display for AnyNodeRef<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$class(node) => fmt::Display::fmt(node, f),)+
                }
            }
        }
    };
}

any_node!(
    ConstExprArrayItemNode in "ConstExpr",
    ConstExprArrayNode in "ConstExpr",
    ConstExprFalseNode in "ConstExpr",
    ConstExprFloatNode in "ConstExpr",
    ConstExprIntegerNode in "ConstExpr",
    ConstExprNullNode in "ConstExpr",
    ConstExprStringNode in "ConstExpr",
    ConstExprTrueNode in "ConstExpr",
    ConstFetchNode in "ConstExpr",
    DoctrineConstExprStringNode in "ConstExpr",
    AssertTagMethodValueNode in "PhpDoc",
    AssertTagPropertyValueNode in "PhpDoc",
    AssertTagValueNode in "PhpDoc",
    DeprecatedTagValueNode in "PhpDoc",
    DoctrineAnnotation in "PhpDoc\\Doctrine",
    DoctrineArgument in "PhpDoc\\Doctrine",
    DoctrineArray in "PhpDoc\\Doctrine",
    DoctrineArrayItem in "PhpDoc\\Doctrine",
    DoctrineTagValueNode in "PhpDoc\\Doctrine",
    ExtendsTagValueNode in "PhpDoc",
    GenericTagValueNode in "PhpDoc",
    ImplementsTagValueNode in "PhpDoc",
    InvalidTagValueNode in "PhpDoc",
    MethodTagValueNode in "PhpDoc",
    MethodTagValueParameterNode in "PhpDoc",
    MixinTagValueNode in "PhpDoc",
    ParamClosureThisTagValueNode in "PhpDoc",
    ParamImmediatelyInvokedCallableTagValueNode in "PhpDoc",
    ParamLaterInvokedCallableTagValueNode in "PhpDoc",
    ParamOutTagValueNode in "PhpDoc",
    ParamTagValueNode in "PhpDoc",
    PhpDocNode in "PhpDoc",
    PhpDocTagNode in "PhpDoc",
    PhpDocTextNode in "PhpDoc",
    PropertyTagValueNode in "PhpDoc",
    PureUnlessCallableIsImpureTagValueNode in "PhpDoc",
    PureUnlessParameterIsPassedTagValueNode in "PhpDoc",
    RequireExtendsTagValueNode in "PhpDoc",
    RequireImplementsTagValueNode in "PhpDoc",
    ReturnTagValueNode in "PhpDoc",
    SealedTagValueNode in "PhpDoc",
    SelfOutTagValueNode in "PhpDoc",
    TemplateTagValueNode in "PhpDoc",
    ThrowsTagValueNode in "PhpDoc",
    TypeAliasImportTagValueNode in "PhpDoc",
    TypeAliasTagValueNode in "PhpDoc",
    TypelessParamTagValueNode in "PhpDoc",
    UsesTagValueNode in "PhpDoc",
    VarTagValueNode in "PhpDoc",
    ArrayShapeItemNode in "Type",
    ArrayShapeNode in "Type",
    ArrayShapeUnsealedTypeNode in "Type",
    ArrayTypeNode in "Type",
    CallableTypeNode in "Type",
    CallableTypeParameterNode in "Type",
    ConditionalTypeForParameterNode in "Type",
    ConditionalTypeNode in "Type",
    ConstTypeNode in "Type",
    FullyQualifiedNameNode in "Type",
    GenericTypeNode in "Type",
    IdentifierTypeNode in "Type",
    IntersectionTypeNode in "Type",
    InvalidTypeNode in "Type",
    NullableTypeNode in "Type",
    ObjectShapeItemNode in "Type",
    ObjectShapeNode in "Type",
    OffsetAccessTypeNode in "Type",
    RelativeNameNode in "Type",
    TemplateDeclarationTypeNode in "Type",
    ThisTypeNode in "Type",
    UnionTypeNode in "Type",
);

impl<'a> From<&'a AnyNode> for AnyNodeRef<'a> {
    fn from(node: &'a AnyNode) -> Self {
        node.view()
    }
}

/// Converts the enums that stand for a PHP interface or union type to and
/// from [`AnyNode`]; `nested` variants hold another such enum.
macro_rules! union_type {
    ($ty:ident { $($variant:ident($class:ident)),+ $(,)? } $(nested { $($nvariant:ident($nty:ident)),+ })?) => {
        impl From<$ty> for AnyNode {
            fn from(node: $ty) -> Self {
                match node {
                    $($ty::$variant(node) => Self::$class(node),)+
                    $($($ty::$nvariant(node) => node.into(),)+)?
                }
            }
        }

        impl TryFrom<AnyNode> for $ty {
            type Error = AnyNode;

            fn try_from(node: AnyNode) -> Result<Self, AnyNode> {
                match node {
                    $(AnyNode::$class(node) => Ok(Self::$variant(node)),)+
                    other => {
                        $($(
                            let other = match $nty::try_from(other) {
                                Ok(node) => return Ok(Self::$nvariant(node)),
                                Err(other) => other,
                            };
                        )+)?
                        Err(other)
                    }
                }
            }
        }

        impl NodeValue for $ty {
            fn view(&self) -> AnyNodeRef<'_> {
                match self {
                    $(Self::$variant(node) => AnyNodeRef::$class(node),)+
                    $($(Self::$nvariant(node) => NodeValue::view(node),)+)?
                }
            }
        }

        impl<'a> From<&'a $ty> for AnyNodeRef<'a> {
            fn from(node: &'a $ty) -> Self {
                NodeValue::view(node)
            }
        }
    };
}

union_type!(TypeNode {
    ArrayShape(ArrayShapeNode),
    Array(ArrayTypeNode),
    Callable(CallableTypeNode),
    ConditionalForParameter(ConditionalTypeForParameterNode),
    Conditional(ConditionalTypeNode),
    Const(ConstTypeNode),
    FullyQualifiedName(FullyQualifiedNameNode),
    Generic(GenericTypeNode),
    Identifier(IdentifierTypeNode),
    Intersection(IntersectionTypeNode),
    Invalid(InvalidTypeNode),
    Nullable(NullableTypeNode),
    ObjectShape(ObjectShapeNode),
    OffsetAccess(OffsetAccessTypeNode),
    RelativeName(RelativeNameNode),
    TemplateDeclaration(TemplateDeclarationTypeNode),
    This(ThisTypeNode),
    Union(UnionTypeNode),
});

union_type!(ConstExprNode {
    Array(ConstExprArrayNode),
    False(ConstExprFalseNode),
    Float(ConstExprFloatNode),
    Integer(ConstExprIntegerNode),
    Null(ConstExprNullNode),
    String(ConstExprStringNode),
    True(ConstExprTrueNode),
    ConstFetch(ConstFetchNode),
    DoctrineString(DoctrineConstExprStringNode),
});

union_type!(PhpDocTagValueNode {
    AssertMethod(AssertTagMethodValueNode),
    AssertProperty(AssertTagPropertyValueNode),
    Assert(AssertTagValueNode),
    Deprecated(DeprecatedTagValueNode),
    Doctrine(DoctrineTagValueNode),
    Extends(ExtendsTagValueNode),
    Generic(GenericTagValueNode),
    Implements(ImplementsTagValueNode),
    Invalid(InvalidTagValueNode),
    Method(MethodTagValueNode),
    Mixin(MixinTagValueNode),
    ParamClosureThis(ParamClosureThisTagValueNode),
    ParamImmediatelyInvokedCallable(ParamImmediatelyInvokedCallableTagValueNode),
    ParamLaterInvokedCallable(ParamLaterInvokedCallableTagValueNode),
    ParamOut(ParamOutTagValueNode),
    Param(ParamTagValueNode),
    Property(PropertyTagValueNode),
    PureUnlessCallableIsImpure(PureUnlessCallableIsImpureTagValueNode),
    PureUnlessParameterIsPassed(PureUnlessParameterIsPassedTagValueNode),
    RequireExtends(RequireExtendsTagValueNode),
    RequireImplements(RequireImplementsTagValueNode),
    Return(ReturnTagValueNode),
    Sealed(SealedTagValueNode),
    SelfOut(SelfOutTagValueNode),
    Template(TemplateTagValueNode),
    Throws(ThrowsTagValueNode),
    TypeAliasImport(TypeAliasImportTagValueNode),
    TypeAlias(TypeAliasTagValueNode),
    TypelessParam(TypelessParamTagValueNode),
    Uses(UsesTagValueNode),
    Var(VarTagValueNode),
});

union_type!(PhpDocChildNode {
    Tag(PhpDocTagNode),
    Text(PhpDocTextNode),
});

union_type!(ArrayShapeItemKey {
    Integer(ConstExprIntegerNode),
    String(ConstExprStringNode),
    ConstFetch(ConstFetchNode),
    Identifier(IdentifierTypeNode),
});

union_type!(ObjectShapeItemKey {
    String(ConstExprStringNode),
    Identifier(IdentifierTypeNode),
});

union_type!(DoctrineValue {
    Annotation(DoctrineAnnotation),
    Identifier(IdentifierTypeNode),
    Array(DoctrineArray),
} nested {
    ConstExpr(ConstExprNode)
});

union_type!(DoctrineArrayKey {
    Identifier(IdentifierTypeNode),
} nested {
    ConstExpr(ConstExprNode)
});

impl AnyNodeRef<'_> {
    /// `$node instanceof TypeNode`.
    #[must_use]
    pub const fn is_type_node(self) -> bool {
        matches!(
            self,
            Self::ArrayShapeNode(_)
                | Self::ArrayTypeNode(_)
                | Self::CallableTypeNode(_)
                | Self::ConditionalTypeForParameterNode(_)
                | Self::ConditionalTypeNode(_)
                | Self::ConstTypeNode(_)
                | Self::FullyQualifiedNameNode(_)
                | Self::GenericTypeNode(_)
                | Self::IdentifierTypeNode(_)
                | Self::IntersectionTypeNode(_)
                | Self::InvalidTypeNode(_)
                | Self::NullableTypeNode(_)
                | Self::ObjectShapeNode(_)
                | Self::OffsetAccessTypeNode(_)
                | Self::RelativeNameNode(_)
                | Self::TemplateDeclarationTypeNode(_)
                | Self::ThisTypeNode(_)
                | Self::UnionTypeNode(_)
        )
    }

    /// `$node instanceof ConstExprNode`.
    #[must_use]
    pub const fn is_const_expr_node(self) -> bool {
        matches!(
            self,
            Self::ConstExprArrayItemNode(_)
                | Self::ConstExprArrayNode(_)
                | Self::ConstExprFalseNode(_)
                | Self::ConstExprFloatNode(_)
                | Self::ConstExprIntegerNode(_)
                | Self::ConstExprNullNode(_)
                | Self::ConstExprStringNode(_)
                | Self::ConstExprTrueNode(_)
                | Self::ConstFetchNode(_)
                | Self::DoctrineConstExprStringNode(_)
        )
    }

    /// `$node instanceof PhpDocChildNode`.
    #[must_use]
    pub const fn is_php_doc_child_node(self) -> bool {
        matches!(self, Self::PhpDocTagNode(_) | Self::PhpDocTextNode(_))
    }

    /// `$node instanceof PhpDocTagValueNode`.
    #[must_use]
    pub const fn is_php_doc_tag_value_node(self) -> bool {
        matches!(
            self,
            Self::AssertTagMethodValueNode(_)
                | Self::AssertTagPropertyValueNode(_)
                | Self::AssertTagValueNode(_)
                | Self::DeprecatedTagValueNode(_)
                | Self::DoctrineTagValueNode(_)
                | Self::ExtendsTagValueNode(_)
                | Self::GenericTagValueNode(_)
                | Self::ImplementsTagValueNode(_)
                | Self::InvalidTagValueNode(_)
                | Self::MethodTagValueNode(_)
                | Self::MixinTagValueNode(_)
                | Self::ParamClosureThisTagValueNode(_)
                | Self::ParamImmediatelyInvokedCallableTagValueNode(_)
                | Self::ParamLaterInvokedCallableTagValueNode(_)
                | Self::ParamOutTagValueNode(_)
                | Self::ParamTagValueNode(_)
                | Self::PropertyTagValueNode(_)
                | Self::PureUnlessCallableIsImpureTagValueNode(_)
                | Self::PureUnlessParameterIsPassedTagValueNode(_)
                | Self::RequireExtendsTagValueNode(_)
                | Self::RequireImplementsTagValueNode(_)
                | Self::ReturnTagValueNode(_)
                | Self::SealedTagValueNode(_)
                | Self::SelfOutTagValueNode(_)
                | Self::TemplateTagValueNode(_)
                | Self::ThrowsTagValueNode(_)
                | Self::TypeAliasImportTagValueNode(_)
                | Self::TypeAliasTagValueNode(_)
                | Self::TypelessParamTagValueNode(_)
                | Self::UsesTagValueNode(_)
                | Self::VarTagValueNode(_)
        )
    }
}

impl fmt::Display for AnyNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.view(), f)
    }
}

impl AnyNode {
    /// `get_class($node)`.
    #[must_use]
    pub const fn class_name(&self) -> &'static str {
        self.view().class_name()
    }
}
