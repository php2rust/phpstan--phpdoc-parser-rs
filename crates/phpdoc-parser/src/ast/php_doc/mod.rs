//! Port of the `PHPStan\PhpDocParser\Ast\PhpDoc` namespace: the PHPDoc
//! node, its children and the tag values.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/PhpDoc/PhpDocChildNode.php src/Ast/PhpDoc/PhpDocNode.php src/Ast/PhpDoc/PhpDocTagNode.php src/Ast/PhpDoc/PhpDocTagValueNode.php src/Ast/PhpDoc/PhpDocTextNode.php

pub mod doctrine;
mod tag_values;
mod template;

use std::fmt;

pub use doctrine::DoctrineTagValueNode;
pub use tag_values::{
    AssertTagMethodValueNode, AssertTagPropertyValueNode, AssertTagValueNode,
    DeprecatedTagValueNode, ExtendsTagValueNode, GenericTagValueNode, ImplementsTagValueNode,
    InvalidTagValueNode, MethodTagValueNode, MethodTagValueParameterNode, MixinTagValueNode,
    ParamClosureThisTagValueNode, ParamImmediatelyInvokedCallableTagValueNode,
    ParamLaterInvokedCallableTagValueNode, ParamOutTagValueNode, ParamTagValueNode,
    PropertyTagValueNode, PureUnlessCallableIsImpureTagValueNode,
    PureUnlessParameterIsPassedTagValueNode, RequireExtendsTagValueNode,
    RequireImplementsTagValueNode, ReturnTagValueNode, SealedTagValueNode, SelfOutTagValueNode,
    ThrowsTagValueNode, TypeAliasImportTagValueNode, TypeAliasTagValueNode,
    TypelessParamTagValueNode, UsesTagValueNode, VarTagValueNode,
};
pub use template::TemplateTagValueNode;

use super::{Attributes, impl_node, impl_node_enum};

/// PHP's `trim()` with its default characters.
pub(crate) fn php_trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// `PhpDocTagValueNode`: one variant per class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhpDocTagValueNode {
    /// `AssertTagMethodValueNode`
    AssertMethod(AssertTagMethodValueNode),
    /// `AssertTagPropertyValueNode`
    AssertProperty(AssertTagPropertyValueNode),
    /// `AssertTagValueNode`
    Assert(AssertTagValueNode),
    /// `DeprecatedTagValueNode`
    Deprecated(DeprecatedTagValueNode),
    /// `DoctrineTagValueNode`
    Doctrine(DoctrineTagValueNode),
    /// `ExtendsTagValueNode`
    Extends(ExtendsTagValueNode),
    /// `GenericTagValueNode`
    Generic(GenericTagValueNode),
    /// `ImplementsTagValueNode`
    Implements(ImplementsTagValueNode),
    /// `InvalidTagValueNode`
    Invalid(InvalidTagValueNode),
    /// `MethodTagValueNode`
    Method(MethodTagValueNode),
    /// `MixinTagValueNode`
    Mixin(MixinTagValueNode),
    /// `ParamClosureThisTagValueNode`
    ParamClosureThis(ParamClosureThisTagValueNode),
    /// `ParamImmediatelyInvokedCallableTagValueNode`
    ParamImmediatelyInvokedCallable(ParamImmediatelyInvokedCallableTagValueNode),
    /// `ParamLaterInvokedCallableTagValueNode`
    ParamLaterInvokedCallable(ParamLaterInvokedCallableTagValueNode),
    /// `ParamOutTagValueNode`
    ParamOut(ParamOutTagValueNode),
    /// `ParamTagValueNode`
    Param(ParamTagValueNode),
    /// `PropertyTagValueNode`
    Property(PropertyTagValueNode),
    /// `PureUnlessCallableIsImpureTagValueNode`
    PureUnlessCallableIsImpure(PureUnlessCallableIsImpureTagValueNode),
    /// `PureUnlessParameterIsPassedTagValueNode`
    PureUnlessParameterIsPassed(PureUnlessParameterIsPassedTagValueNode),
    /// `RequireExtendsTagValueNode`
    RequireExtends(RequireExtendsTagValueNode),
    /// `RequireImplementsTagValueNode`
    RequireImplements(RequireImplementsTagValueNode),
    /// `ReturnTagValueNode`
    Return(ReturnTagValueNode),
    /// `SealedTagValueNode`
    Sealed(SealedTagValueNode),
    /// `SelfOutTagValueNode`
    SelfOut(SelfOutTagValueNode),
    /// `TemplateTagValueNode`
    Template(TemplateTagValueNode),
    /// `ThrowsTagValueNode`
    Throws(ThrowsTagValueNode),
    /// `TypeAliasImportTagValueNode`
    TypeAliasImport(TypeAliasImportTagValueNode),
    /// `TypeAliasTagValueNode`
    TypeAlias(TypeAliasTagValueNode),
    /// `TypelessParamTagValueNode`
    TypelessParam(TypelessParamTagValueNode),
    /// `UsesTagValueNode`
    Uses(UsesTagValueNode),
    /// `VarTagValueNode`
    Var(VarTagValueNode),
}

impl_node_enum!(PhpDocTagValueNode {
    AssertMethod,
    AssertProperty,
    Assert,
    Deprecated,
    Doctrine,
    Extends,
    Generic,
    Implements,
    Invalid,
    Method,
    Mixin,
    ParamClosureThis,
    ParamImmediatelyInvokedCallable,
    ParamLaterInvokedCallable,
    ParamOut,
    Param,
    Property,
    PureUnlessCallableIsImpure,
    PureUnlessParameterIsPassed,
    RequireExtends,
    RequireImplements,
    Return,
    Sealed,
    SelfOut,
    Template,
    Throws,
    TypeAliasImport,
    TypeAlias,
    TypelessParam,
    Uses,
    Var,
});

impl PhpDocTagValueNode {
    /// The PHP class name without its namespace.
    #[must_use]
    pub const fn class_name(&self) -> &'static str {
        match self {
            Self::AssertMethod(_) => "AssertTagMethodValueNode",
            Self::AssertProperty(_) => "AssertTagPropertyValueNode",
            Self::Assert(_) => "AssertTagValueNode",
            Self::Deprecated(_) => "DeprecatedTagValueNode",
            Self::Doctrine(_) => "DoctrineTagValueNode",
            Self::Extends(_) => "ExtendsTagValueNode",
            Self::Generic(_) => "GenericTagValueNode",
            Self::Implements(_) => "ImplementsTagValueNode",
            Self::Invalid(_) => "InvalidTagValueNode",
            Self::Method(_) => "MethodTagValueNode",
            Self::Mixin(_) => "MixinTagValueNode",
            Self::ParamClosureThis(_) => "ParamClosureThisTagValueNode",
            Self::ParamImmediatelyInvokedCallable(_) => {
                "ParamImmediatelyInvokedCallableTagValueNode"
            }
            Self::ParamLaterInvokedCallable(_) => "ParamLaterInvokedCallableTagValueNode",
            Self::ParamOut(_) => "ParamOutTagValueNode",
            Self::Param(_) => "ParamTagValueNode",
            Self::Property(_) => "PropertyTagValueNode",
            Self::PureUnlessCallableIsImpure(_) => "PureUnlessCallableIsImpureTagValueNode",
            Self::PureUnlessParameterIsPassed(_) => "PureUnlessParameterIsPassedTagValueNode",
            Self::RequireExtends(_) => "RequireExtendsTagValueNode",
            Self::RequireImplements(_) => "RequireImplementsTagValueNode",
            Self::Return(_) => "ReturnTagValueNode",
            Self::Sealed(_) => "SealedTagValueNode",
            Self::SelfOut(_) => "SelfOutTagValueNode",
            Self::Template(_) => "TemplateTagValueNode",
            Self::Throws(_) => "ThrowsTagValueNode",
            Self::TypeAliasImport(_) => "TypeAliasImportTagValueNode",
            Self::TypeAlias(_) => "TypeAliasTagValueNode",
            Self::TypelessParam(_) => "TypelessParamTagValueNode",
            Self::Uses(_) => "UsesTagValueNode",
            Self::Var(_) => "VarTagValueNode",
        }
    }
}

/// `PhpDocTagNode`: a tag name and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpDocTagNode {
    /// `name`, e.g. `@param`.
    pub name: String,
    /// `value`
    pub value: PhpDocTagValueNode,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl PhpDocTagNode {
    /// `new PhpDocTagNode($name, $value)`.
    pub fn new(name: impl Into<String>, value: PhpDocTagValueNode) -> Self {
        Self {
            name: name.into(),
            value,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for PhpDocTagNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let PhpDocTagValueNode::Doctrine(value) = &self.value {
            return write!(f, "{value}");
        }
        f.write_str(php_trim(&format!("{} {}", self.name, self.value)))
    }
}

/// `PhpDocTextNode`: text between the tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpDocTextNode {
    /// `text`
    pub text: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl PhpDocTextNode {
    /// `new PhpDocTextNode($text)`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for PhpDocTextNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// `PhpDocChildNode`: a tag or text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "children are read in place, as upstream's objects"
)]
pub enum PhpDocChildNode {
    /// `PhpDocTagNode`
    Tag(PhpDocTagNode),
    /// `PhpDocTextNode`
    Text(PhpDocTextNode),
}

impl_node_enum!(PhpDocChildNode { Tag, Text });

/// `PhpDocNode`: a whole PHPDoc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpDocNode {
    /// `children`
    pub children: Vec<PhpDocChildNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

/// The `get*TagValues()` getters: the values of the tags named `tag_name`
/// that are of one class.
macro_rules! tag_value_getters {
    ($($(#[$doc:meta])* $fn:ident => $variant:ident($ty:ty)),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[must_use]
            pub fn $fn(&self, tag_name: &str) -> Vec<&$ty> {
                self.get_tags_by_name(tag_name)
                    .into_iter()
                    .filter_map(|tag| match &tag.value {
                        PhpDocTagValueNode::$variant(value) => Some(value),
                        _ => None,
                    })
                    .collect()
            }
        )+
    };
}

impl PhpDocNode {
    /// `new PhpDocNode($children)`.
    #[must_use]
    pub const fn new(children: Vec<PhpDocChildNode>) -> Self {
        Self {
            children,
            attributes: Attributes::new(),
        }
    }

    /// `getTags()`.
    #[must_use]
    pub fn get_tags(&self) -> Vec<&PhpDocTagNode> {
        self.children
            .iter()
            .filter_map(|child| match child {
                PhpDocChildNode::Tag(tag) => Some(tag),
                PhpDocChildNode::Text(_) => None,
            })
            .collect()
    }

    /// `getTagsByName($tagName)`: the name includes the `@`.
    #[must_use]
    pub fn get_tags_by_name(&self, tag_name: &str) -> Vec<&PhpDocTagNode> {
        self.get_tags()
            .into_iter()
            .filter(|tag| tag.name == tag_name)
            .collect()
    }

    /// `getDeprecatedTagValues()`: the values of the `@deprecated` tags.
    #[must_use]
    pub fn get_deprecated_tag_values(&self) -> Vec<&DeprecatedTagValueNode> {
        self.get_tags_by_name("@deprecated")
            .into_iter()
            .filter_map(|tag| match &tag.value {
                PhpDocTagValueNode::Deprecated(value) => Some(value),
                _ => None,
            })
            .collect()
    }

    tag_value_getters!(
        /// `getVarTagValues($tagName = '@var')`.
        get_var_tag_values => Var(VarTagValueNode),
        /// `getParamTagValues($tagName = '@param')`.
        get_param_tag_values => Param(ParamTagValueNode),
        /// `getTypelessParamTagValues($tagName = '@param')`.
        get_typeless_param_tag_values => TypelessParam(TypelessParamTagValueNode),
        /// `getParamImmediatelyInvokedCallableTagValues($tagName =
        /// '@param-immediately-invoked-callable')`.
        get_param_immediately_invoked_callable_tag_values =>
            ParamImmediatelyInvokedCallable(ParamImmediatelyInvokedCallableTagValueNode),
        /// `getParamLaterInvokedCallableTagValues($tagName =
        /// '@param-later-invoked-callable')`.
        get_param_later_invoked_callable_tag_values =>
            ParamLaterInvokedCallable(ParamLaterInvokedCallableTagValueNode),
        /// `getParamClosureThisTagValues($tagName = '@param-closure-this')`.
        get_param_closure_this_tag_values => ParamClosureThis(ParamClosureThisTagValueNode),
        /// `getPureUnlessCallableIsImpureTagValues($tagName =
        /// '@pure-unless-callable-is-impure')`.
        get_pure_unless_callable_is_impure_tag_values =>
            PureUnlessCallableIsImpure(PureUnlessCallableIsImpureTagValueNode),
        /// `getPureUnlessParameterIsPassedTagValues($tagName =
        /// '@pure-unless-parameter-passed')`.
        get_pure_unless_parameter_is_passed_tag_values =>
            PureUnlessParameterIsPassed(PureUnlessParameterIsPassedTagValueNode),
        /// `getTemplateTagValues($tagName = '@template')`.
        get_template_tag_values => Template(TemplateTagValueNode),
        /// `getExtendsTagValues($tagName = '@extends')`.
        get_extends_tag_values => Extends(ExtendsTagValueNode),
        /// `getImplementsTagValues($tagName = '@implements')`.
        get_implements_tag_values => Implements(ImplementsTagValueNode),
        /// `getUsesTagValues($tagName = '@use')`.
        get_uses_tag_values => Uses(UsesTagValueNode),
        /// `getReturnTagValues($tagName = '@return')`.
        get_return_tag_values => Return(ReturnTagValueNode),
        /// `getThrowsTagValues($tagName = '@throws')`.
        get_throws_tag_values => Throws(ThrowsTagValueNode),
        /// `getMixinTagValues($tagName = '@mixin')`.
        get_mixin_tag_values => Mixin(MixinTagValueNode),
        /// `getRequireExtendsTagValues($tagName = '@phpstan-require-extends')`.
        get_require_extends_tag_values => RequireExtends(RequireExtendsTagValueNode),
        /// `getRequireImplementsTagValues($tagName =
        /// '@phpstan-require-implements')`.
        get_require_implements_tag_values => RequireImplements(RequireImplementsTagValueNode),
        /// `getSealedTagValues($tagName = '@phpstan-sealed')`.
        get_sealed_tag_values => Sealed(SealedTagValueNode),
        /// `getPropertyTagValues($tagName = '@property')`, and
        /// `getPropertyReadTagValues()` and `getPropertyWriteTagValues()`
        /// with `@property-read` and `@property-write`.
        get_property_tag_values => Property(PropertyTagValueNode),
        /// `getMethodTagValues($tagName = '@method')`.
        get_method_tag_values => Method(MethodTagValueNode),
        /// `getTypeAliasTagValues($tagName = '@phpstan-type')`.
        get_type_alias_tag_values => TypeAlias(TypeAliasTagValueNode),
        /// `getTypeAliasImportTagValues($tagName = '@phpstan-import-type')`.
        get_type_alias_import_tag_values => TypeAliasImport(TypeAliasImportTagValueNode),
        /// `getAssertTagValues($tagName = '@phpstan-assert')`.
        get_assert_tag_values => Assert(AssertTagValueNode),
        /// `getAssertPropertyTagValues($tagName = '@phpstan-assert')`.
        get_assert_property_tag_values => AssertProperty(AssertTagPropertyValueNode),
        /// `getAssertMethodTagValues($tagName = '@phpstan-assert')`.
        get_assert_method_tag_values => AssertMethod(AssertTagMethodValueNode),
        /// `getSelfOutTypeTagValues($tagName = '@phpstan-this-out')`.
        get_self_out_type_tag_values => SelfOut(SelfOutTagValueNode),
        /// `getParamOutTypeTagValues($tagName = '@param-out')`.
        get_param_out_type_tag_values => ParamOut(ParamOutTagValueNode),
    );
}

impl fmt::Display for PhpDocNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let children: Vec<String> = self
            .children
            .iter()
            .map(|child| {
                let s = child.to_string();
                if s.is_empty() { s } else { format!(" {s}") }
            })
            .collect();
        write!(f, "/**\n *{}\n */", children.join("\n *"))
    }
}

impl_node!(PhpDocNode, PhpDocTagNode, PhpDocTextNode);
