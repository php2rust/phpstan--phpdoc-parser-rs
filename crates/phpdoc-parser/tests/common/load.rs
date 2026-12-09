//! Nodes from the JSON of `export_value()`, for the tests that build nodes
//! (the `ToString` tests).
//!
//! Upstream: none

use phpdoc_parser::ast::const_expr::{
    ConstExprArrayItemNode, ConstExprArrayNode, ConstExprFalseNode, ConstExprFloatNode,
    ConstExprIntegerNode, ConstExprNode, ConstExprNullNode, ConstExprStringNode, ConstExprTrueNode,
    ConstFetchNode, DoctrineConstExprStringNode, QuoteType,
};
use phpdoc_parser::ast::php_doc::TemplateTagValueNode;
use phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeKind, ArrayShapeNode,
    ArrayShapeUnsealedTypeNode, ArrayTypeNode, CallableTypeNode, CallableTypeParameterNode,
    ConditionalTypeForParameterNode, ConditionalTypeNode, ConstTypeNode, FullyQualifiedNameNode,
    GenericTypeNode, IdentifierTypeNode, IntersectionTypeNode, NullableTypeNode,
    ObjectShapeItemKey, ObjectShapeItemNode, ObjectShapeNode, OffsetAccessTypeNode,
    RelativeNameNode, TemplateDeclarationTypeNode, ThisTypeNode, TypeNode, UnionTypeNode, Variance,
};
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
