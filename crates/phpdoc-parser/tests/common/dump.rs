//! Nodes as the JSON of `export_value()`.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::str;

use php2rs_phpstan_phpdoc_parser::ast::const_expr::{ConstExprArrayItemNode, ConstExprNode};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::doctrine::{
    DoctrineAnnotation, DoctrineArrayItem, DoctrineArrayKey, DoctrineValue,
};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::{
    MethodTagValueParameterNode, PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode,
    TemplateTagValueNode,
};
use php2rs_phpstan_phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeUnsealedTypeNode, CallableTypeParameterNode,
    GenericTypeNode, IdentifierTypeNode, ObjectShapeItemKey, ObjectShapeItemNode, TypeNode,
};
use php2rs_phpstan_phpdoc_parser::ast::{AttributeValue, Attributes, Node};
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
            AttributeValue::Node(node) => json!({"class": node.view().short_class_name()}),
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

fn generic(t: &GenericTypeNode) -> Value {
    r#type(&TypeNode::Generic(t.clone()))
}

fn identifier(t: &IdentifierTypeNode) -> Value {
    r#type(&TypeNode::Identifier(t.clone()))
}

fn doctrine_value(v: &DoctrineValue) -> Value {
    match v {
        DoctrineValue::Annotation(a) => doctrine_annotation(a),
        DoctrineValue::Identifier(i) => identifier(i),
        DoctrineValue::Array(a) => node(
            "DoctrineArray",
            a,
            json!({"items": a.items.iter().map(doctrine_array_item).collect::<Vec<_>>()}),
        ),
        DoctrineValue::ConstExpr(c) => const_expr(c),
    }
}

fn doctrine_array_item(item: &DoctrineArrayItem) -> Value {
    let key = item.key.as_ref().map_or(Value::Null, |key| match key {
        DoctrineArrayKey::Identifier(i) => identifier(i),
        DoctrineArrayKey::ConstExpr(c) => const_expr(c),
    });
    node(
        "DoctrineArrayItem",
        item,
        json!({"key": key, "value": doctrine_value(&item.value)}),
    )
}

fn doctrine_annotation(a: &DoctrineAnnotation) -> Value {
    let arguments: Vec<_> = a
        .arguments
        .iter()
        .map(|arg| {
            node(
                "DoctrineArgument",
                arg,
                json!({"key": opt(arg.key.as_ref(), identifier), "value": doctrine_value(&arg.value)}),
            )
        })
        .collect();
    node(
        "DoctrineAnnotation",
        a,
        json!({"name": a.name, "arguments": arguments}),
    )
}

fn method_parameter(p: &MethodTagValueParameterNode) -> Value {
    node(
        "MethodTagValueParameterNode",
        p,
        json!({
            "type": opt(p.r#type.as_ref(), r#type),
            "isReference": p.is_reference,
            "isVariadic": p.is_variadic,
            "parameterName": p.parameter_name,
            "defaultValue": opt(p.default_value.as_ref(), const_expr),
        }),
    )
}

/// A tag value.
pub fn tag_value(v: &PhpDocTagValueNode) -> Value {
    use PhpDocTagValueNode as V;
    let props = match v {
        V::AssertMethod(x) => json!({
            "type": r#type(&x.r#type), "parameter": x.parameter, "method": x.method,
            "isNegated": x.is_negated, "isEquality": x.is_equality, "description": x.description,
        }),
        V::AssertProperty(x) => json!({
            "type": r#type(&x.r#type), "parameter": x.parameter, "property": x.property,
            "isNegated": x.is_negated, "isEquality": x.is_equality, "description": x.description,
        }),
        V::Assert(x) => json!({
            "type": r#type(&x.r#type), "parameter": x.parameter,
            "isNegated": x.is_negated, "isEquality": x.is_equality, "description": x.description,
        }),
        V::Deprecated(x) => json!({"description": x.description}),
        V::Doctrine(x) => json!({
            "annotation": doctrine_annotation(&x.annotation), "description": x.description,
        }),
        V::Extends(x) => json!({"type": generic(&x.r#type), "description": x.description}),
        V::Implements(x) => json!({"type": generic(&x.r#type), "description": x.description}),
        V::Uses(x) => json!({"type": generic(&x.r#type), "description": x.description}),
        V::Generic(x) => json!({"value": x.value}),
        V::Invalid(x) => json!({"value": x.value, "exception": x.exception().get_message()}),
        V::Method(x) => json!({
            "isStatic": x.is_static,
            "returnType": opt(x.return_type.as_ref(), r#type),
            "methodName": x.method_name,
            "templateTypes": x.template_types.iter().map(template).collect::<Vec<_>>(),
            "parameters": x.parameters.iter().map(method_parameter).collect::<Vec<_>>(),
            "description": x.description,
        }),
        V::Mixin(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::RequireExtends(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::RequireImplements(x) => {
            json!({"type": r#type(&x.r#type), "description": x.description})
        }
        V::Return(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::Sealed(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::SelfOut(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::Throws(x) => json!({"type": r#type(&x.r#type), "description": x.description}),
        V::ParamClosureThis(x) => json!({
            "type": r#type(&x.r#type), "parameterName": x.parameter_name, "description": x.description,
        }),
        V::ParamOut(x) => json!({
            "type": r#type(&x.r#type), "parameterName": x.parameter_name, "description": x.description,
        }),
        V::Property(x) => json!({
            "type": r#type(&x.r#type), "propertyName": x.property_name, "description": x.description,
        }),
        V::ParamImmediatelyInvokedCallable(x) => {
            json!({"parameterName": x.parameter_name, "description": x.description})
        }
        V::ParamLaterInvokedCallable(x) => {
            json!({"parameterName": x.parameter_name, "description": x.description})
        }
        V::PureUnlessCallableIsImpure(x) => {
            json!({"parameterName": x.parameter_name, "description": x.description})
        }
        V::PureUnlessParameterIsPassed(x) => {
            json!({"parameterName": x.parameter_name, "description": x.description})
        }
        V::Param(x) => json!({
            "type": r#type(&x.r#type), "isReference": x.is_reference, "isVariadic": x.is_variadic,
            "parameterName": x.parameter_name, "description": x.description,
        }),
        V::TypelessParam(x) => json!({
            "isReference": x.is_reference, "isVariadic": x.is_variadic,
            "parameterName": x.parameter_name, "description": x.description,
        }),
        V::Template(x) => return template(x),
        V::TypeAliasImport(x) => json!({
            "importedAlias": x.imported_alias, "importedFrom": r#type(&x.imported_from),
            "importedAs": x.imported_as,
        }),
        V::TypeAlias(x) => json!({
            "alias": x.alias,
            "templateTypes": x.template_types.iter().map(template).collect::<Vec<_>>(),
            "type": r#type(&x.r#type),
        }),
        V::Var(x) => json!({
            "type": r#type(&x.r#type), "variableName": x.variable_name, "description": x.description,
        }),
    };
    node(v.class_name(), v, props)
}

/// A PHPDoc child: a tag or text.
pub fn child(c: &PhpDocChildNode) -> Value {
    match c {
        PhpDocChildNode::Tag(t) => tag(t),
        PhpDocChildNode::Text(t) => node("PhpDocTextNode", t, json!({"text": t.text})),
    }
}

/// A tag.
pub fn tag(t: &PhpDocTagNode) -> Value {
    node(
        "PhpDocTagNode",
        t,
        json!({"name": t.name, "value": tag_value(&t.value)}),
    )
}

/// A whole PHPDoc.
pub fn php_doc(d: &PhpDocNode) -> Value {
    node(
        "PhpDocNode",
        d,
        json!({"children": d.children.iter().map(child).collect::<Vec<_>>()}),
    )
}
