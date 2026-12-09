//! Port of the tag value nodes of `PHPStan\PhpDocParser\Ast\PhpDoc`.
//!
//! Upstream: phpstan/phpdoc-parser src/Ast/PhpDoc/AssertTagMethodValueNode.php src/Ast/PhpDoc/AssertTagPropertyValueNode.php src/Ast/PhpDoc/AssertTagValueNode.php src/Ast/PhpDoc/DeprecatedTagValueNode.php src/Ast/PhpDoc/ExtendsTagValueNode.php src/Ast/PhpDoc/GenericTagValueNode.php src/Ast/PhpDoc/ImplementsTagValueNode.php src/Ast/PhpDoc/InvalidTagValueNode.php src/Ast/PhpDoc/MethodTagValueNode.php src/Ast/PhpDoc/MethodTagValueParameterNode.php src/Ast/PhpDoc/MixinTagValueNode.php src/Ast/PhpDoc/ParamClosureThisTagValueNode.php src/Ast/PhpDoc/ParamImmediatelyInvokedCallableTagValueNode.php src/Ast/PhpDoc/ParamLaterInvokedCallableTagValueNode.php src/Ast/PhpDoc/ParamOutTagValueNode.php src/Ast/PhpDoc/ParamTagValueNode.php src/Ast/PhpDoc/PropertyTagValueNode.php src/Ast/PhpDoc/PureUnlessCallableIsImpureTagValueNode.php src/Ast/PhpDoc/PureUnlessParameterIsPassedTagValueNode.php src/Ast/PhpDoc/RequireExtendsTagValueNode.php src/Ast/PhpDoc/RequireImplementsTagValueNode.php src/Ast/PhpDoc/ReturnTagValueNode.php src/Ast/PhpDoc/SealedTagValueNode.php src/Ast/PhpDoc/SelfOutTagValueNode.php src/Ast/PhpDoc/ThrowsTagValueNode.php src/Ast/PhpDoc/TypeAliasImportTagValueNode.php src/Ast/PhpDoc/TypeAliasTagValueNode.php src/Ast/PhpDoc/TypelessParamTagValueNode.php src/Ast/PhpDoc/UsesTagValueNode.php src/Ast/PhpDoc/VarTagValueNode.php

use std::fmt;

use super::{TemplateTagValueNode, php_trim};
use crate::ast::const_expr::{ConstExprNode, write_joined};
use crate::ast::types::{GenericTypeNode, TypeNode};
use crate::ast::{Attributes, impl_node};
use crate::parser::ParserException;

/// Tag values of a type and a description: `trim("{type} {description}")`.
macro_rules! type_description_node {
    ($($(#[$doc:meta])* $name:ident: $ty:ty),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub struct $name {
                /// `type`
                pub r#type: $ty,
                /// `description`, may be empty.
                pub description: String,
                /// The node's attributes.
                pub attributes: Attributes,
            }

            impl $name {
                /// `new ...($type, $description)`.
                pub fn new(r#type: $ty, description: impl Into<String>) -> Self {
                    Self {
                        r#type,
                        description: description.into(),
                        attributes: Attributes::default(),
                    }
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(php_trim(&format!("{} {}", self.r#type, self.description)))
                }
            }

            impl_node!($name);
        )+
    };
}

type_description_node!(
    /// `ExtendsTagValueNode`: `@extends Foo<Bar>`.
    ExtendsTagValueNode: GenericTypeNode,
    /// `ImplementsTagValueNode`: `@implements Foo<Bar>`.
    ImplementsTagValueNode: GenericTypeNode,
    /// `UsesTagValueNode`: `@use Foo<Bar>`.
    UsesTagValueNode: GenericTypeNode,
    /// `MixinTagValueNode`: `@mixin Foo`.
    MixinTagValueNode: TypeNode,
    /// `RequireExtendsTagValueNode`: `@phpstan-require-extends Foo`.
    RequireExtendsTagValueNode: TypeNode,
    /// `RequireImplementsTagValueNode`: `@phpstan-require-implements Foo`.
    RequireImplementsTagValueNode: TypeNode,
    /// `ReturnTagValueNode`: `@return Foo`.
    ReturnTagValueNode: TypeNode,
    /// `SealedTagValueNode`: `@phpstan-sealed Foo|Bar`.
    SealedTagValueNode: TypeNode,
    /// `SelfOutTagValueNode`: `@phpstan-self-out Foo`.
    SelfOutTagValueNode: TypeNode,
    /// `ThrowsTagValueNode`: `@throws Foo`.
    ThrowsTagValueNode: TypeNode,
);

/// Tag values of a parameter name and a description.
macro_rules! parameter_description_node {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub struct $name {
                /// `parameterName`
                pub parameter_name: String,
                /// `description`, may be empty.
                pub description: String,
                /// The node's attributes.
                pub attributes: Attributes,
            }

            impl $name {
                /// `new ...($parameterName, $description)`.
                pub fn new(parameter_name: impl Into<String>, description: impl Into<String>) -> Self {
                    Self {
                        parameter_name: parameter_name.into(),
                        description: description.into(),
                        attributes: Attributes::default(),
                    }
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(php_trim(&format!("{} {}", self.parameter_name, self.description)))
                }
            }

            impl_node!($name);
        )+
    };
}

parameter_description_node!(
    /// `ParamImmediatelyInvokedCallableTagValueNode`.
    ParamImmediatelyInvokedCallableTagValueNode,
    /// `ParamLaterInvokedCallableTagValueNode`.
    ParamLaterInvokedCallableTagValueNode,
    /// `PureUnlessCallableIsImpureTagValueNode`.
    PureUnlessCallableIsImpureTagValueNode,
    /// `PureUnlessParameterIsPassedTagValueNode`.
    PureUnlessParameterIsPassedTagValueNode,
);

/// Tag values of a type, a name and a description:
/// `trim("{type} {name} {description}")`.
macro_rules! type_name_description_node {
    ($($(#[$doc:meta])* $name:ident { $field:ident: $php:literal }),+ $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, PartialEq, Eq)]
            pub struct $name {
                /// `type`
                pub r#type: TypeNode,
                #[doc = concat!("`", $php, "`")]
                pub $field: String,
                /// `description`, may be empty.
                pub description: String,
                /// The node's attributes.
                pub attributes: Attributes,
            }

            impl $name {
                /// `new ...($type, $name, $description)`.
                pub fn new(r#type: TypeNode, $field: impl Into<String>, description: impl Into<String>) -> Self {
                    Self {
                        r#type,
                        $field: $field.into(),
                        description: description.into(),
                        attributes: Attributes::default(),
                    }
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str(php_trim(&format!(
                        "{} {} {}",
                        self.r#type, self.$field, self.description
                    )))
                }
            }

            impl_node!($name);
        )+
    };
}

type_name_description_node!(
    /// `ParamClosureThisTagValueNode`: `@param-closure-this Foo $a`.
    ParamClosureThisTagValueNode {
        parameter_name: "parameterName"
    },
    /// `ParamOutTagValueNode`: `@param-out Foo $a`.
    ParamOutTagValueNode {
        parameter_name: "parameterName"
    },
    /// `PropertyTagValueNode`: `@property Foo $a`.
    PropertyTagValueNode {
        property_name: "propertyName"
    },
);

/// `AssertTagMethodValueNode`: `@phpstan-assert Foo $a->method()`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct AssertTagMethodValueNode {
    /// `type`
    pub r#type: TypeNode,
    /// `parameter`
    pub parameter: String,
    /// `method`
    pub method: String,
    /// `isNegated`
    pub is_negated: bool,
    /// `isEquality`
    pub is_equality: bool,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

/// `AssertTagPropertyValueNode`: `@phpstan-assert Foo $a->property`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct AssertTagPropertyValueNode {
    /// `type`
    pub r#type: TypeNode,
    /// `parameter`
    pub parameter: String,
    /// `property`
    pub property: String,
    /// `isNegated`
    pub is_negated: bool,
    /// `isEquality`
    pub is_equality: bool,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

/// `AssertTagValueNode`: `@phpstan-assert !=Foo $a`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct AssertTagValueNode {
    /// `type`
    pub r#type: TypeNode,
    /// `parameter`
    pub parameter: String,
    /// `isNegated`
    pub is_negated: bool,
    /// `isEquality`
    pub is_equality: bool,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

/// The `!` and `=` before an asserted type.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two flags of upstream's __toString"
)]
fn assert_prefix(is_negated: bool, is_equality: bool) -> String {
    format!(
        "{}{}",
        if is_negated { "!" } else { "" },
        if is_equality { "=" } else { "" }
    )
}

impl AssertTagMethodValueNode {
    /// `new AssertTagMethodValueNode($type, $parameter, $method,
    /// $isNegated, $description, $isEquality)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        r#type: TypeNode,
        parameter: String,
        method: String,
        is_negated: bool,
        description: String,
        is_equality: bool,
    ) -> Self {
        Self {
            r#type,
            parameter,
            method,
            is_negated,
            is_equality,
            description,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for AssertTagMethodValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{}{} {}->{}() {}",
            assert_prefix(self.is_negated, self.is_equality),
            self.r#type,
            self.parameter,
            self.method,
            self.description
        )))
    }
}

impl AssertTagPropertyValueNode {
    /// `new AssertTagPropertyValueNode($type, $parameter, $property,
    /// $isNegated, $description, $isEquality)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        r#type: TypeNode,
        parameter: String,
        property: String,
        is_negated: bool,
        description: String,
        is_equality: bool,
    ) -> Self {
        Self {
            r#type,
            parameter,
            property,
            is_negated,
            is_equality,
            description,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for AssertTagPropertyValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{}{} {}->{} {}",
            assert_prefix(self.is_negated, self.is_equality),
            self.r#type,
            self.parameter,
            self.property,
            self.description
        )))
    }
}

impl AssertTagValueNode {
    /// `new AssertTagValueNode($type, $parameter, $isNegated,
    /// $description, $isEquality)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        r#type: TypeNode,
        parameter: String,
        is_negated: bool,
        description: String,
        is_equality: bool,
    ) -> Self {
        Self {
            r#type,
            parameter,
            is_negated,
            is_equality,
            description,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for AssertTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{}{} {} {}",
            assert_prefix(self.is_negated, self.is_equality),
            self.r#type,
            self.parameter,
            self.description
        )))
    }
}

/// `DeprecatedTagValueNode`: `@deprecated description`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeprecatedTagValueNode {
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl DeprecatedTagValueNode {
    /// `new DeprecatedTagValueNode($description)`.
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for DeprecatedTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&self.description))
    }
}

/// `GenericTagValueNode`: the text after a tag the parser does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericTagValueNode {
    /// `value`
    pub value: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl GenericTagValueNode {
    /// `new GenericTagValueNode($value)`.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for GenericTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

/// `InvalidTagValueNode`: a tag value that did not parse, as text, with the
/// parse error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidTagValueNode {
    /// `value`: the text of the tag value.
    pub value: String,
    exception: ParserException,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl InvalidTagValueNode {
    /// `new InvalidTagValueNode($value, $exception)`.
    pub fn new(value: impl Into<String>, exception: ParserException) -> Self {
        Self {
            value: value.into(),
            exception,
            attributes: Attributes::new(),
        }
    }

    /// `$node->exception`.
    #[must_use]
    pub fn exception(&self) -> ParserException {
        self.exception.clone()
    }
}

impl fmt::Display for InvalidTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

/// `MethodTagValueNode`: `@method static Foo name<T>(Bar $a) description`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodTagValueNode {
    /// `isStatic`
    pub is_static: bool,
    /// `returnType`
    pub return_type: Option<TypeNode>,
    /// `methodName`
    pub method_name: String,
    /// `templateTypes`
    pub template_types: Vec<TemplateTagValueNode>,
    /// `parameters`
    pub parameters: Vec<MethodTagValueParameterNode>,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl MethodTagValueNode {
    /// `new MethodTagValueNode($isStatic, $returnType, $methodName,
    /// $parameters, $description, $templateTypes)`.
    #[must_use]
    pub const fn new(
        is_static: bool,
        return_type: Option<TypeNode>,
        method_name: String,
        parameters: Vec<MethodTagValueParameterNode>,
        description: String,
        template_types: Vec<TemplateTagValueNode>,
    ) -> Self {
        Self {
            is_static,
            return_type,
            method_name,
            template_types,
            parameters,
            description,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for MethodTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_static {
            f.write_str("static ")?;
        }
        if let Some(return_type) = &self.return_type {
            write!(f, "{return_type} ")?;
        }
        f.write_str(&self.method_name)?;
        if !self.template_types.is_empty() {
            f.write_str("<")?;
            write_joined(f, &self.template_types, ", ")?;
            f.write_str(">")?;
        }
        f.write_str("(")?;
        write_joined(f, &self.parameters, ", ")?;
        f.write_str(")")?;
        if !self.description.is_empty() {
            write!(f, " {}", self.description)?;
        }
        Ok(())
    }
}

/// `MethodTagValueParameterNode`: `Type &...$name = default`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct MethodTagValueParameterNode {
    /// `type`
    pub r#type: Option<TypeNode>,
    /// `isReference`
    pub is_reference: bool,
    /// `isVariadic`
    pub is_variadic: bool,
    /// `parameterName`
    pub parameter_name: String,
    /// `defaultValue`
    pub default_value: Option<ConstExprNode>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl MethodTagValueParameterNode {
    /// `new MethodTagValueParameterNode($type, $isReference, $isVariadic,
    /// $parameterName, $defaultValue)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        r#type: Option<TypeNode>,
        is_reference: bool,
        is_variadic: bool,
        parameter_name: String,
        default_value: Option<ConstExprNode>,
    ) -> Self {
        Self {
            r#type,
            is_reference,
            is_variadic,
            parameter_name,
            default_value,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for MethodTagValueParameterNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(r#type) = &self.r#type {
            write!(f, "{type} ")?;
        }
        if self.is_reference {
            f.write_str("&")?;
        }
        if self.is_variadic {
            f.write_str("...")?;
        }
        f.write_str(&self.parameter_name)?;
        if let Some(default) = &self.default_value {
            write!(f, " = {default}")?;
        }
        Ok(())
    }
}

/// `ParamTagValueNode`: `@param Type &...$name description`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct ParamTagValueNode {
    /// `type`
    pub r#type: TypeNode,
    /// `isReference`
    pub is_reference: bool,
    /// `isVariadic`
    pub is_variadic: bool,
    /// `parameterName`
    pub parameter_name: String,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl ParamTagValueNode {
    /// `new ParamTagValueNode($type, $isVariadic, $parameterName,
    /// $description, $isReference)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        r#type: TypeNode,
        is_variadic: bool,
        parameter_name: String,
        description: String,
        is_reference: bool,
    ) -> Self {
        Self {
            r#type,
            is_reference,
            is_variadic,
            parameter_name,
            description,
            attributes: Attributes::new(),
        }
    }
}

/// The `&` and `...` before a parameter name.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two flags of upstream's __toString"
)]
fn reference_variadic(is_reference: bool, is_variadic: bool) -> String {
    format!(
        "{}{}",
        if is_reference { "&" } else { "" },
        if is_variadic { "..." } else { "" }
    )
}

impl fmt::Display for ParamTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{} {}{} {}",
            self.r#type,
            reference_variadic(self.is_reference, self.is_variadic),
            self.parameter_name,
            self.description
        )))
    }
}

/// `TypelessParamTagValueNode`: `@param &...$name description`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct TypelessParamTagValueNode {
    /// `isReference`
    pub is_reference: bool,
    /// `isVariadic`
    pub is_variadic: bool,
    /// `parameterName`
    pub parameter_name: String,
    /// `description`
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl TypelessParamTagValueNode {
    /// `new TypelessParamTagValueNode($isVariadic, $parameterName,
    /// $description, $isReference)`.
    #[must_use]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(
        is_variadic: bool,
        parameter_name: String,
        description: String,
        is_reference: bool,
    ) -> Self {
        Self {
            is_reference,
            is_variadic,
            parameter_name,
            description,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for TypelessParamTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(php_trim(&format!(
            "{}{} {}",
            reference_variadic(self.is_reference, self.is_variadic),
            self.parameter_name,
            self.description
        )))
    }
}

/// `TypeAliasImportTagValueNode`: `@phpstan-import-type A from B as C`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAliasImportTagValueNode {
    /// `importedAlias`
    pub imported_alias: String,
    /// `importedFrom`: an `IdentifierTypeNode` or a name node.
    pub imported_from: TypeNode,
    /// `importedAs`
    pub imported_as: Option<String>,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl TypeAliasImportTagValueNode {
    /// `new TypeAliasImportTagValueNode($importedAlias, $importedFrom,
    /// $importedAs)`.
    #[must_use]
    pub const fn new(
        imported_alias: String,
        imported_from: TypeNode,
        imported_as: Option<String>,
    ) -> Self {
        Self {
            imported_alias,
            imported_from,
            imported_as,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for TypeAliasImportTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let alias = self
            .imported_as
            .as_ref()
            .map_or_else(String::new, |alias| format!(" as {alias}"));
        f.write_str(php_trim(&format!(
            "{} from {}{alias}",
            self.imported_alias, self.imported_from
        )))
    }
}

/// `TypeAliasTagValueNode`: `@phpstan-type Alias<T> Type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAliasTagValueNode {
    /// `alias`
    pub alias: String,
    /// `templateTypes`
    pub template_types: Vec<TemplateTagValueNode>,
    /// `type`
    pub r#type: TypeNode,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl TypeAliasTagValueNode {
    /// `new TypeAliasTagValueNode($alias, $type, $templateTypes)`.
    #[must_use]
    pub const fn new(
        alias: String,
        r#type: TypeNode,
        template_types: Vec<TemplateTagValueNode>,
    ) -> Self {
        Self {
            alias,
            template_types,
            r#type,
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for TypeAliasTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = self.alias.clone();
        if !self.template_types.is_empty() {
            let templates: Vec<String> = self
                .template_types
                .iter()
                .map(ToString::to_string)
                .collect();
            s.push('<');
            s.push_str(&templates.join(", "));
            s.push('>');
        }
        f.write_str(php_trim(&format!("{s} {}", self.r#type)))
    }
}

/// `VarTagValueNode`: `@var Type $name description`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarTagValueNode {
    /// `type`
    pub r#type: TypeNode,
    /// `variableName`, may be empty.
    pub variable_name: String,
    /// `description`, may be empty.
    pub description: String,
    /// The node's attributes.
    pub attributes: Attributes,
}

impl VarTagValueNode {
    /// `new VarTagValueNode($type, $variableName, $description)`.
    pub fn new(
        r#type: TypeNode,
        variable_name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            r#type,
            variable_name: variable_name.into(),
            description: description.into(),
            attributes: Attributes::new(),
        }
    }
}

impl fmt::Display for VarTagValueNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rest = format!("{} {}", self.variable_name, self.description);
        f.write_str(php_trim(&format!("{} {}", self.r#type, php_trim(&rest))))
    }
}

impl_node!(
    AssertTagMethodValueNode,
    AssertTagPropertyValueNode,
    AssertTagValueNode,
    DeprecatedTagValueNode,
    GenericTagValueNode,
    InvalidTagValueNode,
    MethodTagValueNode,
    MethodTagValueParameterNode,
    ParamTagValueNode,
    TypelessParamTagValueNode,
    TypeAliasImportTagValueNode,
    TypeAliasTagValueNode,
    VarTagValueNode,
);
