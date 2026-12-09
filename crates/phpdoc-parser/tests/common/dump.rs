//! Nodes as the JSON of `export_value()`.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::str;

use phpdoc_parser::ast::const_expr::{ConstExprArrayItemNode, ConstExprNode};
use phpdoc_parser::ast::php_doc::TemplateTagValueNode;
use phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeUnsealedTypeNode, CallableTypeParameterNode,
    ObjectShapeItemKey, ObjectShapeItemNode, TypeNode,
};
use phpdoc_parser::ast::{AttributeValue, Attributes, Node};
use serde_json::{Map, Value, json};

/// The attributes as JSON.
pub fn attributes(attributes: &Attributes) -> Value {
    let mut out = Map::new();
    for (k, v) in attributes.iter() {
        let v = match v {
            AttributeValue::Int(i) => json!(i),
            AttributeValue::String(s) => json!(s),
            AttributeValue::Comments(comments) => Value::Array(
                comments
                    .iter()
                    .map(|c| {
                        json!({"class": "Comment", "text": c.text, "startLine": c.start_line, "startIndex": c.start_index})
                    })
                    .collect(),
            ),
        };
        out.insert(k.to_owned(), v);
    }
    Value::Object(out)
}

fn node(class: &str, node: &impl Node, props: Value) -> Value {
    let mut out = Map::new();
    out.insert("class".into(), json!(class));
    if let Value::Object(props) = props {
        out.extend(props);
    }
    out.insert("attributes".into(), attributes(node.attributes()));
    Value::Object(out)
}

fn string_value(bytes: &[u8]) -> Value {
    str::from_utf8(bytes).map_or_else(
        |_| {
            let hex: String = bytes.iter().fold(String::new(), |mut hex, b| {
                let _ = write!(hex, "{b:02x}");
                hex
            });
            json!({ "bytes": hex })
        },
        |s| json!(s),
    )
}

fn opt<T>(value: Option<&T>, f: impl Fn(&T) -> Value) -> Value {
    value.map_or(Value::Null, f)
}

/// A constant expression.
pub fn const_expr(n: &ConstExprNode) -> Value {
    match n {
        ConstExprNode::Array(a) => node(
            "ConstExprArrayNode",
            a,
            json!({"items": a.items.iter().map(array_item).collect::<Vec<_>>()}),
        ),
        ConstExprNode::False(x) => node("ConstExprFalseNode", x, json!({})),
        ConstExprNode::True(x) => node("ConstExprTrueNode", x, json!({})),
        ConstExprNode::Null(x) => node("ConstExprNullNode", x, json!({})),
        ConstExprNode::Float(x) => node("ConstExprFloatNode", x, json!({"value": x.value})),
        ConstExprNode::Integer(x) => node("ConstExprIntegerNode", x, json!({"value": x.value})),
        ConstExprNode::String(x) => node(
            "ConstExprStringNode",
            x,
            json!({"value": string_value(&x.value), "quoteType": x.quote_type as i64}),
        ),
        ConstExprNode::DoctrineString(x) => node(
            "DoctrineConstExprStringNode",
            x,
            json!({"value": x.value, "quoteType": 2}),
        ),
        ConstExprNode::ConstFetch(x) => node(
            "ConstFetchNode",
            x,
            json!({"className": x.class_name, "name": x.name}),
        ),
    }
}

fn array_item(item: &ConstExprArrayItemNode) -> Value {
    node(
        "ConstExprArrayItemNode",
        item,
        json!({"key": opt(item.key.as_deref(), const_expr), "value": const_expr(&item.value)}),
    )
}

/// A template tag value.
pub fn template(t: &TemplateTagValueNode) -> Value {
    node(
        "TemplateTagValueNode",
        t,
        json!({
            "name": t.name,
            "bound": opt(t.bound.as_deref(), r#type),
            "default": opt(t.default.as_deref(), r#type),
            "lowerBound": opt(t.lower_bound.as_deref(), r#type),
            "description": t.description,
        }),
    )
}

fn shape_item(item: &ArrayShapeItemNode) -> Value {
    let key = item.key_name.as_ref().map_or(Value::Null, |key| match key {
        ArrayShapeItemKey::Integer(k) => const_expr(&ConstExprNode::Integer(k.clone())),
        ArrayShapeItemKey::String(k) => const_expr(&ConstExprNode::String(k.clone())),
        ArrayShapeItemKey::ConstFetch(k) => const_expr(&ConstExprNode::ConstFetch(k.clone())),
        ArrayShapeItemKey::Identifier(k) => r#type(&TypeNode::Identifier(k.clone())),
    });
    node(
        "ArrayShapeItemNode",
        item,
        json!({"keyName": key, "optional": item.optional, "valueType": r#type(&item.value_type)}),
    )
}

fn object_item(item: &ObjectShapeItemNode) -> Value {
    let key = match &item.key_name {
        ObjectShapeItemKey::String(k) => const_expr(&ConstExprNode::String(k.clone())),
        ObjectShapeItemKey::Identifier(k) => r#type(&TypeNode::Identifier(k.clone())),
    };
    node(
        "ObjectShapeItemNode",
        item,
        json!({"keyName": key, "optional": item.optional, "valueType": r#type(&item.value_type)}),
    )
}

fn unsealed(u: &ArrayShapeUnsealedTypeNode) -> Value {
    node(
        "ArrayShapeUnsealedTypeNode",
        u,
        json!({"keyType": opt(u.key_type.as_deref(), r#type), "valueType": r#type(&u.value_type)}),
    )
}

fn parameter(p: &CallableTypeParameterNode) -> Value {
    node(
        "CallableTypeParameterNode",
        p,
        json!({
            "type": r#type(&p.r#type),
            "isReference": p.is_reference,
            "isVariadic": p.is_variadic,
            "parameterName": p.parameter_name,
            "isOptional": p.is_optional,
        }),
    )
}

fn types(list: &[TypeNode]) -> Value {
    Value::Array(list.iter().map(r#type).collect())
}

/// A type.
pub fn r#type(t: &TypeNode) -> Value {
    let class = t.class_name();
    let props = match t {
        TypeNode::ArrayShape(x) => json!({
            "items": x.items.iter().map(shape_item).collect::<Vec<_>>(),
            "sealed": x.sealed,
            "kind": x.kind.as_str(),
            "unsealedType": opt(x.unsealed_type.as_ref(), unsealed),
        }),
        TypeNode::Array(x) => json!({"type": r#type(&x.r#type)}),
        TypeNode::Callable(x) => json!({
            "identifier": r#type(&x.identifier),
            "templateTypes": x.template_types.iter().map(template).collect::<Vec<_>>(),
            "parameters": x.parameters.iter().map(parameter).collect::<Vec<_>>(),
            "returnType": r#type(&x.return_type),
        }),
        TypeNode::ConditionalForParameter(x) => json!({
            "parameterName": x.parameter_name,
            "targetType": r#type(&x.target_type),
            "if": r#type(&x.r#if),
            "else": r#type(&x.r#else),
            "negated": x.negated,
        }),
        TypeNode::Conditional(x) => json!({
            "subjectType": r#type(&x.subject_type),
            "targetType": r#type(&x.target_type),
            "if": r#type(&x.r#if),
            "else": r#type(&x.r#else),
            "negated": x.negated,
        }),
        TypeNode::Const(x) => json!({"constExpr": const_expr(&x.const_expr)}),
        TypeNode::FullyQualifiedName(x) => json!({"name": x.name}),
        TypeNode::RelativeName(x) => json!({"name": x.name}),
        TypeNode::Generic(x) => json!({
            "type": r#type(&x.r#type),
            "genericTypes": types(&x.generic_types),
            "variances": x.variances.iter().map(|v| v.as_str()).collect::<Vec<_>>(),
        }),
        TypeNode::Identifier(x) => json!({"name": x.name}),
        TypeNode::Intersection(x) => json!({"types": types(&x.types)}),
        TypeNode::Union(x) => json!({"types": types(&x.types)}),
        TypeNode::Invalid(x) => json!({"exception": x.get_exception().get_message()}),
        TypeNode::Nullable(x) => json!({"type": r#type(&x.r#type)}),
        TypeNode::ObjectShape(x) => {
            json!({"items": x.items.iter().map(object_item).collect::<Vec<_>>()})
        }
        TypeNode::OffsetAccess(x) => {
            json!({"type": r#type(&x.r#type), "offset": r#type(&x.offset)})
        }
        TypeNode::TemplateDeclaration(x) => {
            json!({"name": x.name, "bound": r#type(&x.bound)})
        }
        TypeNode::This(_) => json!({}),
    };
    node(class, t, props)
}
