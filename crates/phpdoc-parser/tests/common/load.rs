//! Nodes from the JSON of `export_value()`, for the tests that build nodes
//! (the `ToString` tests).
//!
//! Upstream: none

use php2rs_phpstan_phpdoc_parser::ast::AnyNode;
use php2rs_phpstan_phpdoc_parser::ast::const_expr::{
    ConstExprArrayItemNode, ConstExprArrayNode, ConstExprFalseNode, ConstExprFloatNode,
    ConstExprIntegerNode, ConstExprNode, ConstExprNullNode, ConstExprStringNode, ConstExprTrueNode,
    ConstFetchNode, DoctrineConstExprStringNode, QuoteType,
};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::doctrine::{
    DoctrineAnnotation, DoctrineArgument, DoctrineArray, DoctrineArrayItem, DoctrineArrayKey,
    DoctrineValue,
};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::{
    AssertTagMethodValueNode, AssertTagPropertyValueNode, AssertTagValueNode,
    DeprecatedTagValueNode, DoctrineTagValueNode, ExtendsTagValueNode, GenericTagValueNode,
    ImplementsTagValueNode, InvalidTagValueNode, MethodTagValueNode, MethodTagValueParameterNode,
    MixinTagValueNode, ParamClosureThisTagValueNode, ParamImmediatelyInvokedCallableTagValueNode,
    ParamLaterInvokedCallableTagValueNode, ParamOutTagValueNode, ParamTagValueNode,
    PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode, PhpDocTextNode,
    PropertyTagValueNode, PureUnlessCallableIsImpureTagValueNode,
    PureUnlessParameterIsPassedTagValueNode, RequireExtendsTagValueNode,
    RequireImplementsTagValueNode, ReturnTagValueNode, SealedTagValueNode, SelfOutTagValueNode,
    TemplateTagValueNode, ThrowsTagValueNode, TypeAliasImportTagValueNode, TypeAliasTagValueNode,
    TypelessParamTagValueNode, UsesTagValueNode, VarTagValueNode,
};
use php2rs_phpstan_phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeKind, ArrayShapeNode,
    ArrayShapeUnsealedTypeNode, ArrayTypeNode, CallableTypeNode, CallableTypeParameterNode,
    ConditionalTypeForParameterNode, ConditionalTypeNode, ConstTypeNode, FullyQualifiedNameNode,
    GenericTypeNode, IdentifierTypeNode, IntersectionTypeNode, NullableTypeNode,
    ObjectShapeItemKey, ObjectShapeItemNode, ObjectShapeNode, OffsetAccessTypeNode,
    RelativeNameNode, TemplateDeclarationTypeNode, ThisTypeNode, TypeNode, UnionTypeNode, Variance,
};
use php2rs_phpstan_phpdoc_parser::lexer::TokenKind;
use php2rs_phpstan_phpdoc_parser::parser::ParserException;
use serde_json::Value;

use super::bytes;

fn s(v: &Value) -> String {
    v.as_str().expect("string").to_owned()
}

fn b(v: &Value) -> bool {
    v.as_bool().expect("bool")
}

fn list<T>(v: &Value, f: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().expect("list").iter().map(f).collect()
}

fn opt_type(v: &Value) -> Option<TypeNode> {
    (!v.is_null()).then(|| r#type(v))
}

/// A constant expression.
pub fn const_expr(v: &Value) -> ConstExprNode {
    match v["class"].as_str().expect("class") {
        "ConstExprArrayNode" => {
            ConstExprNode::Array(ConstExprArrayNode::new(list(&v["items"], |i| {
                let key = (!i["key"].is_null()).then(|| const_expr(&i["key"]));
                ConstExprArrayItemNode::new(key, const_expr(&i["value"]))
            })))
        }
        "ConstExprFalseNode" => ConstExprNode::False(ConstExprFalseNode::new()),
        "ConstExprTrueNode" => ConstExprNode::True(ConstExprTrueNode::new()),
        "ConstExprNullNode" => ConstExprNode::Null(ConstExprNullNode::new()),
        "ConstExprFloatNode" => ConstExprNode::Float(ConstExprFloatNode::new(s(&v["value"]))),
        "ConstExprIntegerNode" => ConstExprNode::Integer(ConstExprIntegerNode::new(s(&v["value"]))),
        "ConstExprStringNode" => ConstExprNode::String(ConstExprStringNode::new(
            bytes(&v["value"]),
            if v["quoteType"] == 1 {
                QuoteType::SingleQuoted
            } else {
                QuoteType::DoubleQuoted
            },
        )),
        "DoctrineConstExprStringNode" => {
            ConstExprNode::DoctrineString(DoctrineConstExprStringNode::new(s(&v["value"])))
        }
        "ConstFetchNode" => {
            ConstExprNode::ConstFetch(ConstFetchNode::new(s(&v["className"]), s(&v["name"])))
        }
        other => panic!("not a constant expression: {other}"),
    }
}

/// A template tag value.
pub fn template(v: &Value) -> TemplateTagValueNode {
    TemplateTagValueNode::new(
        s(&v["name"]),
        opt_type(&v["bound"]),
        s(&v["description"]),
        opt_type(&v["default"]),
        opt_type(&v["lowerBound"]),
    )
}

fn variance(v: &Value) -> Variance {
    match v.as_str() {
        Some("covariant") => Variance::Covariant,
        Some("contravariant") => Variance::Contravariant,
        Some("bivariant") => Variance::Bivariant,
        _ => Variance::Invariant,
    }
}

/// A type.
#[expect(clippy::too_many_lines, reason = "one arm per node class")]
pub fn r#type(v: &Value) -> TypeNode {
    match v["class"].as_str().expect("class") {
        "ArrayShapeNode" => {
            let items = list(&v["items"], |i| {
                let key = &i["keyName"];
                let key = (!key.is_null()).then(|| match key["class"].as_str() {
                    Some("IdentifierTypeNode") => {
                        ArrayShapeItemKey::Identifier(IdentifierTypeNode::new(s(&key["name"])))
                    }
                    _ => match const_expr(key) {
                        ConstExprNode::Integer(k) => ArrayShapeItemKey::Integer(k),
                        ConstExprNode::String(k) => ArrayShapeItemKey::String(k),
                        ConstExprNode::ConstFetch(k) => ArrayShapeItemKey::ConstFetch(k),
                        other => panic!("not an array shape key: {other:?}"),
                    },
                });
                ArrayShapeItemNode::new(key, b(&i["optional"]), r#type(&i["valueType"]))
            });
            let kind = ArrayShapeKind::from_name(v["kind"].as_str().expect("kind")).expect("kind");
            if b(&v["sealed"]) {
                TypeNode::ArrayShape(ArrayShapeNode::create_sealed(items, kind))
            } else {
                let unsealed = &v["unsealedType"];
                let unsealed = (!unsealed.is_null()).then(|| {
                    ArrayShapeUnsealedTypeNode::new(
                        r#type(&unsealed["valueType"]),
                        opt_type(&unsealed["keyType"]),
                    )
                });
                TypeNode::ArrayShape(ArrayShapeNode::create_unsealed(items, unsealed, kind))
            }
        }
        "ArrayTypeNode" => TypeNode::Array(ArrayTypeNode::new(r#type(&v["type"]))),
        "CallableTypeNode" => TypeNode::Callable(CallableTypeNode::new(
            r#type(&v["identifier"]),
            list(&v["parameters"], |p| {
                CallableTypeParameterNode::new(
                    r#type(&p["type"]),
                    b(&p["isReference"]),
                    b(&p["isVariadic"]),
                    s(&p["parameterName"]),
                    b(&p["isOptional"]),
                )
            }),
            r#type(&v["returnType"]),
            list(&v["templateTypes"], template),
        )),
        "ConditionalTypeForParameterNode" => {
            TypeNode::ConditionalForParameter(ConditionalTypeForParameterNode::new(
                s(&v["parameterName"]),
                r#type(&v["targetType"]),
                r#type(&v["if"]),
                r#type(&v["else"]),
                b(&v["negated"]),
            ))
        }
        "ConditionalTypeNode" => TypeNode::Conditional(ConditionalTypeNode::new(
            r#type(&v["subjectType"]),
            r#type(&v["targetType"]),
            r#type(&v["if"]),
            r#type(&v["else"]),
            b(&v["negated"]),
        )),
        "ConstTypeNode" => TypeNode::Const(ConstTypeNode::new(const_expr(&v["constExpr"]))),
        "FullyQualifiedNameNode" => {
            TypeNode::FullyQualifiedName(FullyQualifiedNameNode::new(&s(&v["name"])))
        }
        "RelativeNameNode" => {
            TypeNode::RelativeName(RelativeNameNode::new(&s(&v["name"])).expect("relative name"))
        }
        "GenericTypeNode" => TypeNode::Generic(GenericTypeNode::new(
            r#type(&v["type"]),
            list(&v["genericTypes"], r#type),
            list(&v["variances"], variance),
        )),
        "IdentifierTypeNode" => TypeNode::identifier(s(&v["name"])),
        "IntersectionTypeNode" => {
            TypeNode::Intersection(IntersectionTypeNode::new(list(&v["types"], r#type)))
        }
        "UnionTypeNode" => TypeNode::Union(UnionTypeNode::new(list(&v["types"], r#type))),
        "NullableTypeNode" => TypeNode::Nullable(NullableTypeNode::new(r#type(&v["type"]))),
        "ObjectShapeNode" => TypeNode::ObjectShape(ObjectShapeNode::new(list(&v["items"], |i| {
            let key = &i["keyName"];
            let key = if key["class"] == "IdentifierTypeNode" {
                ObjectShapeItemKey::Identifier(IdentifierTypeNode::new(s(&key["name"])))
            } else {
                match const_expr(key) {
                    ConstExprNode::String(k) => ObjectShapeItemKey::String(k),
                    other => panic!("not an object shape key: {other:?}"),
                }
            };
            ObjectShapeItemNode::new(key, b(&i["optional"]), r#type(&i["valueType"]))
        }))),
        "OffsetAccessTypeNode" => TypeNode::OffsetAccess(OffsetAccessTypeNode::new(
            r#type(&v["type"]),
            r#type(&v["offset"]),
        )),
        "TemplateDeclarationTypeNode" => TypeNode::TemplateDeclaration(
            TemplateDeclarationTypeNode::new(s(&v["name"]), r#type(&v["bound"])),
        ),
        "ThisTypeNode" => TypeNode::This(ThisTypeNode::new()),
        other => panic!("not a type: {other}"),
    }
}

fn opt_s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn generic(v: &Value) -> GenericTypeNode {
    match r#type(v) {
        TypeNode::Generic(g) => g,
        other => panic!("not a generic type: {other:?}"),
    }
}

fn identifier(v: &Value) -> IdentifierTypeNode {
    IdentifierTypeNode::new(s(&v["name"]))
}

fn doctrine_value(v: &Value) -> DoctrineValue {
    match v["class"].as_str().expect("class") {
        "DoctrineAnnotation" => DoctrineValue::Annotation(doctrine_annotation(v)),
        "IdentifierTypeNode" => DoctrineValue::Identifier(identifier(v)),
        "DoctrineArray" => DoctrineValue::Array(doctrine_array(v)),
        _ => DoctrineValue::ConstExpr(const_expr(v)),
    }
}

fn doctrine_array_item(v: &Value) -> DoctrineArrayItem {
    let key = &v["key"];
    let key = (!key.is_null()).then(|| {
        if key["class"] == "IdentifierTypeNode" {
            DoctrineArrayKey::Identifier(identifier(key))
        } else {
            DoctrineArrayKey::ConstExpr(const_expr(key))
        }
    });
    DoctrineArrayItem::new(key, doctrine_value(&v["value"]))
}

fn doctrine_array(v: &Value) -> DoctrineArray {
    DoctrineArray::new(list(&v["items"], doctrine_array_item))
}

fn doctrine_argument(v: &Value) -> DoctrineArgument {
    let key = (!v["key"].is_null()).then(|| identifier(&v["key"]));
    DoctrineArgument::new(key, doctrine_value(&v["value"]))
}

fn doctrine_annotation(v: &Value) -> DoctrineAnnotation {
    DoctrineAnnotation::new(s(&v["name"]), list(&v["arguments"], doctrine_argument))
}

fn method_parameter(v: &Value) -> MethodTagValueParameterNode {
    MethodTagValueParameterNode::new(
        opt_type(&v["type"]),
        b(&v["isReference"]),
        b(&v["isVariadic"]),
        s(&v["parameterName"]),
        (!v["defaultValue"].is_null()).then(|| const_expr(&v["defaultValue"])),
    )
}

/// A tag value.
#[expect(clippy::too_many_lines, reason = "one arm per node class")]
pub fn tag_value(v: &Value) -> PhpDocTagValueNode {
    use PhpDocTagValueNode as V;
    let ty = || r#type(&v["type"]);
    let description = || s(&v["description"]);
    match v["class"].as_str().expect("class") {
        "AssertTagMethodValueNode" => V::AssertMethod(AssertTagMethodValueNode::new(
            ty(),
            s(&v["parameter"]),
            s(&v["method"]),
            b(&v["isNegated"]),
            description(),
            b(&v["isEquality"]),
        )),
        "AssertTagPropertyValueNode" => V::AssertProperty(AssertTagPropertyValueNode::new(
            ty(),
            s(&v["parameter"]),
            s(&v["property"]),
            b(&v["isNegated"]),
            description(),
            b(&v["isEquality"]),
        )),
        "AssertTagValueNode" => V::Assert(AssertTagValueNode::new(
            ty(),
            s(&v["parameter"]),
            b(&v["isNegated"]),
            description(),
            b(&v["isEquality"]),
        )),
        "DeprecatedTagValueNode" => V::Deprecated(DeprecatedTagValueNode::new(description())),
        "DoctrineTagValueNode" => V::Doctrine(DoctrineTagValueNode::new(
            doctrine_annotation(&v["annotation"]),
            description(),
        )),
        "ExtendsTagValueNode" => {
            V::Extends(ExtendsTagValueNode::new(generic(&v["type"]), description()))
        }
        "ImplementsTagValueNode" => V::Implements(ImplementsTagValueNode::new(
            generic(&v["type"]),
            description(),
        )),
        "UsesTagValueNode" => V::Uses(UsesTagValueNode::new(generic(&v["type"]), description())),
        "GenericTagValueNode" => V::Generic(GenericTagValueNode::new(s(&v["value"]))),
        // The ToString tests read only the value; the exception is a stand-in.
        "InvalidTagValueNode" => V::Invalid(InvalidTagValueNode::new(
            s(&v["value"]),
            ParserException::new("", TokenKind::Other, 0, TokenKind::Identifier, None, None),
        )),
        "MethodTagValueNode" => V::Method(MethodTagValueNode::new(
            b(&v["isStatic"]),
            opt_type(&v["returnType"]),
            s(&v["methodName"]),
            list(&v["parameters"], method_parameter),
            description(),
            list(&v["templateTypes"], template),
        )),
        "MixinTagValueNode" => V::Mixin(MixinTagValueNode::new(ty(), description())),
        "RequireExtendsTagValueNode" => {
            V::RequireExtends(RequireExtendsTagValueNode::new(ty(), description()))
        }
        "RequireImplementsTagValueNode" => {
            V::RequireImplements(RequireImplementsTagValueNode::new(ty(), description()))
        }
        "ReturnTagValueNode" => V::Return(ReturnTagValueNode::new(ty(), description())),
        "SealedTagValueNode" => V::Sealed(SealedTagValueNode::new(ty(), description())),
        "SelfOutTagValueNode" => V::SelfOut(SelfOutTagValueNode::new(ty(), description())),
        "ThrowsTagValueNode" => V::Throws(ThrowsTagValueNode::new(ty(), description())),
        "ParamClosureThisTagValueNode" => V::ParamClosureThis(ParamClosureThisTagValueNode::new(
            ty(),
            s(&v["parameterName"]),
            description(),
        )),
        "ParamOutTagValueNode" => V::ParamOut(ParamOutTagValueNode::new(
            ty(),
            s(&v["parameterName"]),
            description(),
        )),
        "PropertyTagValueNode" => V::Property(PropertyTagValueNode::new(
            ty(),
            s(&v["propertyName"]),
            description(),
        )),
        "ParamImmediatelyInvokedCallableTagValueNode" => V::ParamImmediatelyInvokedCallable(
            ParamImmediatelyInvokedCallableTagValueNode::new(s(&v["parameterName"]), description()),
        ),
        "ParamLaterInvokedCallableTagValueNode" => V::ParamLaterInvokedCallable(
            ParamLaterInvokedCallableTagValueNode::new(s(&v["parameterName"]), description()),
        ),
        "PureUnlessCallableIsImpureTagValueNode" => V::PureUnlessCallableIsImpure(
            PureUnlessCallableIsImpureTagValueNode::new(s(&v["parameterName"]), description()),
        ),
        "PureUnlessParameterIsPassedTagValueNode" => V::PureUnlessParameterIsPassed(
            PureUnlessParameterIsPassedTagValueNode::new(s(&v["parameterName"]), description()),
        ),
        "ParamTagValueNode" => V::Param(ParamTagValueNode::new(
            ty(),
            b(&v["isVariadic"]),
            s(&v["parameterName"]),
            description(),
            b(&v["isReference"]),
        )),
        "TypelessParamTagValueNode" => V::TypelessParam(TypelessParamTagValueNode::new(
            b(&v["isVariadic"]),
            s(&v["parameterName"]),
            description(),
            b(&v["isReference"]),
        )),
        "TemplateTagValueNode" => V::Template(template(v)),
        "TypeAliasImportTagValueNode" => V::TypeAliasImport(TypeAliasImportTagValueNode::new(
            s(&v["importedAlias"]),
            r#type(&v["importedFrom"]),
            opt_s(&v["importedAs"]),
        )),
        "TypeAliasTagValueNode" => V::TypeAlias(TypeAliasTagValueNode::new(
            s(&v["alias"]),
            ty(),
            list(&v["templateTypes"], template),
        )),
        "VarTagValueNode" => V::Var(VarTagValueNode::new(
            ty(),
            s(&v["variableName"]),
            description(),
        )),
        other => panic!("not a tag value: {other}"),
    }
}

/// A PHPDoc child: a tag or text.
pub fn child(v: &Value) -> PhpDocChildNode {
    match v["class"].as_str().expect("class") {
        "PhpDocTagNode" => PhpDocChildNode::Tag(tag(v)),
        "PhpDocTextNode" => PhpDocChildNode::Text(PhpDocTextNode::new(s(&v["text"]))),
        other => panic!("not a PHPDoc child: {other}"),
    }
}

/// A tag.
pub fn tag(v: &Value) -> PhpDocTagNode {
    PhpDocTagNode::new(s(&v["name"]), tag_value(&v["value"]))
}

/// A whole PHPDoc.
pub fn php_doc(v: &Value) -> PhpDocNode {
    PhpDocNode::new(list(&v["children"], child))
}

/// Any node of the PHPDoc `ToString` tests.
pub fn php_doc_any(v: &Value) -> AnyNode {
    match v["class"].as_str().expect("class") {
        "PhpDocNode" => php_doc(v).into(),
        "PhpDocTagNode" | "PhpDocTextNode" => child(v).into(),
        "DoctrineAnnotation" => doctrine_annotation(v).into(),
        "DoctrineArgument" => doctrine_argument(v).into(),
        "DoctrineArray" => doctrine_array(v).into(),
        "DoctrineArrayItem" => doctrine_array_item(v).into(),
        "MethodTagValueParameterNode" => method_parameter(v).into(),
        _ => tag_value(v).into(),
    }
}
