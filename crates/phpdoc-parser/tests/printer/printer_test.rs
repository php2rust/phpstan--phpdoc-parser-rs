//! Port of `PrinterTest`. The provider rows are recorded
//! (`tests/data/printer.json`); each `dataPrintFormatPreserving` row names
//! its visitor (the variable upstream assigns it to, or the line its
//! anonymous class starts on), and [`visitor`] builds the same one here.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Printer/PrinterTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::const_expr::{
    ConstExprArrayItemNode, ConstExprIntegerNode, ConstExprNode, ConstExprStringNode,
    ConstFetchNode, DoctrineConstExprStringNode, QuoteType,
};
use php2rs_phpstan_phpdoc_parser::ast::node_visitor::CloningVisitor;
use php2rs_phpstan_phpdoc_parser::ast::php_doc::doctrine::{
    DoctrineArgument, DoctrineArrayItem, DoctrineArrayKey, DoctrineValue,
};
use php2rs_phpstan_phpdoc_parser::ast::php_doc::{
    ParamTagValueNode, PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode,
    PhpDocTextNode, ReturnTagValueNode, TemplateTagValueNode, ThrowsTagValueNode,
    TypeAliasImportTagValueNode,
};
use php2rs_phpstan_phpdoc_parser::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeKind, ArrayShapeUnsealedTypeNode,
    CallableTypeParameterNode, ConstTypeNode, FullyQualifiedNameNode, GenericTypeNode,
    IdentifierTypeNode, NullableTypeNode, ObjectShapeItemKey, ObjectShapeItemNode,
    RelativeNameNode, TypeNode, UnionTypeNode, Variance,
};
use php2rs_phpstan_phpdoc_parser::ast::{
    AnyNode, Attribute, Comment, Node, NodeTraverser, NodeVisitor, Visit,
};
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};
use php2rs_phpstan_phpdoc_parser::printer::Printer;

use crate::common::{PRINTER, load, rows};

const fn config() -> ParserConfig {
    ParserConfig::new(true, true, true)
}

fn php_doc_parser() -> PhpDocParser {
    let config = config();
    let const_expr_parser = ConstExprParser::new(config);
    PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    )
}

const fn type_parser() -> TypeParser {
    TypeParser::new(config(), ConstExprParser::new(config()))
}

fn tokens(config: ParserConfig, input: &str) -> TokenIterator {
    TokenIterator::new(Lexer::new(config).tokenize(input), 0)
}

/// An anonymous `AbstractNodeVisitor` with only `enterNode()`.
struct EnterNode<F>(F);

impl<F: FnMut(&mut AnyNode) -> Visit> NodeVisitor for EnterNode<F> {
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        (self.0)(node)
    }
}

/// A visitor that changes a node in place.
fn change(mut f: impl FnMut(&mut AnyNode) + 'static) -> Box<dyn NodeVisitor> {
    Box::new(EnterNode(move |node: &mut AnyNode| {
        f(node);
        Visit::Keep
    }))
}

fn ident(name: &str) -> TypeNode {
    TypeNode::identifier(name)
}

fn union(names: &[&str]) -> TypeNode {
    TypeNode::Union(UnionTypeNode::new(names.iter().map(|n| ident(n)).collect()))
}

/// `PrinterTest::withComment()`.
fn with_comment<T: Node>(mut node: T, comment: &str) -> T {
    node.set_attribute(
        Attribute::COMMENTS,
        Some(vec![Comment::new(comment, -1, -1)].into()),
    );
    node
}

fn param_tag(r#type: &str, name: &str) -> PhpDocChildNode {
    PhpDocChildNode::Tag(PhpDocTagNode::new(
        "@param",
        PhpDocTagValueNode::Param(ParamTagValueNode::new(
            ident(r#type),
            false,
            name.to_owned(),
            String::new(),
            false,
        )),
    ))
}

fn template(name: &str, bound: &str) -> TemplateTagValueNode {
    TemplateTagValueNode::new(name, Some(ident(bound)), "", None, None)
}

fn shape_item(key: Option<&str>, value: &str) -> ArrayShapeItemNode {
    ArrayShapeItemNode::new(
        key.map(|k| ArrayShapeItemKey::Identifier(IdentifierTypeNode::new(k))),
        false,
        ident(value),
    )
}

fn object_item(key: &str, value: &str) -> ObjectShapeItemNode {
    ObjectShapeItemNode::new(
        ObjectShapeItemKey::Identifier(IdentifierTypeNode::new(key)),
        false,
        ident(value),
    )
}

fn callable_parameter(r#type: &str, name: &str) -> CallableTypeParameterNode {
    CallableTypeParameterNode::new(ident(r#type), false, false, name, false)
}

fn doctrine_int(value: &str) -> DoctrineValue {
    DoctrineValue::ConstExpr(ConstExprNode::Integer(ConstExprIntegerNode::new(value)))
}

/// `array_splice($list, 1, 0, [$item])`, or `$list[] = $item` on an empty
/// list.
fn insert_second<T>(list: &mut Vec<T>, item: T) {
    let at = list.len().min(1);
    list.insert(at, item);
}

/// `unset($list[$index])`. PHP leaves a gap in the list, a Vec has none.
fn unset<T>(list: &mut Vec<T>, index: usize) {
    if index < list.len() {
        list.remove(index);
    }
}

/// The visitor of a `dataPrintFormatPreserving` row.
#[expect(clippy::too_many_lines, reason = "one arm per upstream visitor")]
fn visitor(label: &str, args: &[String]) -> Box<dyn NodeVisitor> {
    match label {
        "noopVisitor" | "line 2560" | "line 2568" => change(|_| {}),
        "removeFirst" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.remove(0);
            }
        }),
        "addThrows" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.push(PhpDocChildNode::Tag(PhpDocTagNode::new(
                    "@throws",
                    PhpDocTagValueNode::Throws(ThrowsTagValueNode::new(ident("Exception"), "")),
                )));
            }
        }),
        "removeLast" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.pop();
            }
        }),
        "removeSecond" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.remove(1);
            }
        }),
        "changeReturnType" => change(|node| {
            if let AnyNode::ReturnTagValueNode(node) = node {
                node.r#type = ident("Bar");
            }
        }),
        "wrapNullableTypeInAnotherOne" => change(|node| {
            if let AnyNode::NullableTypeNode(node) = node
                && matches!(&*node.r#type, TypeNode::Identifier(t) if t.name == "Foo")
            {
                *node.r#type = TypeNode::Nullable(NullableTypeNode::new(ident("Bar")));
            }
        }),
        "changeConditionalSubjectType" => change(|node| {
            if let AnyNode::ConditionalTypeNode(node) = node
                && matches!(*node.subject_type, TypeNode::Identifier(_))
            {
                *node.subject_type = TypeNode::Nullable(NullableTypeNode::new(ident("Bar")));
            }
        }),
        "replaceFirst" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children[0] = param_tag("Baz", "$a");
            }
        }),
        "insertFirst" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.insert(0, param_tag("Baz", "$a"));
            }
        }),
        "insertSecond" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.insert(1, param_tag("Baz", "$a"));
            }
        }),
        "replaceLast" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node
                && let Some(last) = node.children.last_mut()
            {
                *last = param_tag("Baz", "$a");
            }
        }),
        "insertFirstTypeInUnionType" => change(|node| {
            if let AnyNode::UnionTypeNode(node) = node {
                node.types.insert(0, ident("Foo"));
            }
        }),
        "replaceTypesInUnionType" => change(|node| {
            if let AnyNode::UnionTypeNode(node) = node {
                node.types = vec![ident("Lorem"), ident("Ipsum")];
            }
        }),
        "replaceParametersInCallableType" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                node.parameters = vec![
                    callable_parameter("Foo", "$foo"),
                    callable_parameter("Bar", "$bar"),
                ];
            }
        }),
        "addCallableTemplateType" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                node.template_types.push(template("T", "int"));
            }
        }),
        "removeParametersInCallableType" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                node.parameters = vec![];
            }
        }),
        "changeCallableTypeIdentifier" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                *node.identifier = ident("Closure");
            }
        }),
        "addItemsToArrayShape" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.items.insert(1, shape_item(None, "int"));
                node.items.push(shape_item(None, "string"));
            }
        }),
        "addItemsToObjectShape" => change(|node| {
            if let AnyNode::ObjectShapeNode(node) = node {
                node.items.push(object_item("foo", "int"));
            }
        }),
        "addItemsWithCommentsToMultilineArrayShape" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.items
                    .insert(1, with_comment(shape_item(Some("b"), "int"), "// bar"));
                node.items.push(with_comment(
                    shape_item(Some("d"), "string"),
                    "// first comment",
                ));
                node.items.push(with_comment(
                    shape_item(Some("e"), "string"),
                    "// second comment",
                ));
                let mut item = shape_item(Some("f"), "string");
                item.set_attribute(
                    Attribute::COMMENTS,
                    Some(
                        vec![
                            Comment::new("// third comment", -1, -1),
                            Comment::new("// fourth comment", -1, -1),
                        ]
                        .into(),
                    ),
                );
                node.items.push(item);
            }
        }),
        "prependItemsWithCommentsToMultilineArrayShape" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.items.insert(
                    0,
                    with_comment(shape_item(Some("a"), "int"), "// first item"),
                );
            }
        }),
        "changeCommentOnArrayShapeItem" => change(|node| {
            if let AnyNode::ArrayShapeItemNode(node) = node {
                node.set_attribute(
                    Attribute::COMMENTS,
                    Some(vec![Comment::new("// puppies", -1, -1)].into()),
                );
            }
        }),
        "addItemsWithCommentsToObjectShape" => change(|node| {
            if let AnyNode::ObjectShapeNode(node) = node {
                node.items
                    .push(with_comment(object_item("foo", "int"), "// favorite foo"));
            }
        }),
        "removeItemWithComment" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.items.retain(|item| {
                    !item.key_name.as_ref().is_some_and(|key| {
                        AnyNode::from(key.clone())
                            .get_attribute(Attribute::COMMENTS)
                            .and_then(|c| c.as_comments())
                            .is_some_and(|c| !c.is_empty())
                    })
                });
            }
        }),
        "addItemsToConstExprArray" => change(|node| {
            if let AnyNode::ConstExprArrayNode(node) = node {
                node.items.push(ConstExprArrayItemNode::new(
                    None,
                    ConstExprNode::Integer(ConstExprIntegerNode::new("123")),
                ));
            }
        }),
        "removeKeyFromConstExprArrayItem" => change(|node| {
            if let AnyNode::ConstExprArrayNode(node) = node {
                node.items[0].key = None;
            }
        }),
        "addKeyToConstExprArrayItem" => change(|node| {
            if let AnyNode::ConstExprArrayNode(node) = node {
                node.items[0].key = Some(Box::new(ConstExprNode::Integer(
                    ConstExprIntegerNode::new("123"),
                )));
            }
        }),
        "addTemplateTagBound" => change(|node| {
            if let AnyNode::TemplateTagValueNode(node) = node {
                node.bound = Some(Box::new(ident("int")));
            }
        }),
        "removeTemplateTagBound" => change(|node| {
            if let AnyNode::TemplateTagValueNode(node) = node {
                node.bound = None;
            }
        }),
        "addTemplateTagLowerBound" => change(|node| {
            if let AnyNode::TemplateTagValueNode(node) = node {
                node.lower_bound = Some(Box::new(ident("int")));
            }
        }),
        "removeTemplateTagLowerBound" => change(|node| {
            if let AnyNode::TemplateTagValueNode(node) = node {
                node.lower_bound = None;
            }
        }),
        "addKeyNameToArrayShapeItemNode" => change(|node| {
            if let AnyNode::ArrayShapeItemNode(node) = node {
                node.key_name = Some(ArrayShapeItemKey::String(ConstExprStringNode::new(
                    "test",
                    QuoteType::SingleQuoted,
                )));
            }
        }),
        "removeKeyNameToArrayShapeItemNode" => change(|node| {
            if let AnyNode::ArrayShapeItemNode(node) = node {
                node.key_name = None;
            }
        }),
        "changeArrayShapeKind" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.kind = ArrayShapeKind::List;
            }
        }),
        "changeParameterName" => change(|node| {
            if let AnyNode::ParamTagValueNode(node) = node {
                node.parameter_name = "$bz".into();
            }
        }),
        "changeParameterDescription" => change(|node| {
            if let AnyNode::ParamTagValueNode(node) = node {
                node.description = "hehe".into();
            }
        }),
        "changeOffsetAccess" => change(|node| {
            if let AnyNode::OffsetAccessTypeNode(node) = node {
                *node.offset = ident("baz");
            }
        }),
        "changeTypeAliasImportAs" => change(|node| {
            if let AnyNode::TypeAliasImportTagValueNode(node) = node {
                node.imported_as = Some("Ciao".to_owned());
            }
        }),
        "removeImportAs" => change(|node| {
            if let AnyNode::TypeAliasImportTagValueNode(node) = node {
                node.imported_as = None;
            }
        }),
        "addTypeAliasTemplateType" => change(|node| {
            if let AnyNode::TypeAliasTagValueNode(node) = node {
                node.template_types.push(template("T", "int"));
            }
        }),
        "removeTypeAliasTemplateType" => change(|node| {
            if let AnyNode::TypeAliasTagValueNode(node) = node {
                node.template_types.pop();
            }
        }),
        "changeTypeAliasTemplateBound" => change(|node| {
            if let AnyNode::TypeAliasTagValueNode(node) = node {
                node.template_types[1].bound = Some(Box::new(ident("object")));
            }
        }),
        "addMethodTemplateType" => change(|node| {
            if let AnyNode::MethodTagValueNode(node) = node {
                node.template_types.push(template("T", "int"));
            }
        }),
        "changeCallableReturnTypeFactory" => {
            let r#type = match args[0].as_str() {
                "string" => ident("string"),
                "(int | string)" => union(&["int", "string"]),
                "(string | int)" => union(&["string", "int"]),
                other => panic!("no type for {other}"),
            };
            change(move |node| {
                if let AnyNode::CallableTypeNode(node) = node {
                    *node.return_type = r#type.clone();
                }
            })
        }
        "changeCallableReturnTypeCallbackFactory" => {
            // the closures at lines 1857 and 1863 return a new node, those
            // at 1869 and 1879 rename the one they are given
            let rename = match args[0].as_str() {
                "closure at line 1857" | "closure at line 1863" => false,
                "closure at line 1869" | "closure at line 1879" => true,
                other => panic!("no callback for {other}"),
            };
            change(move |node| {
                if let AnyNode::CallableTypeNode(node) = node {
                    match &mut *node.return_type {
                        TypeNode::Identifier(t) if rename => t.name = "string".into(),
                        _ if rename => panic!("not an IdentifierTypeNode"),
                        r#type => *r#type = ident("string"),
                    }
                }
            })
        }
        "line 1889" => change(|node| {
            if let AnyNode::IntersectionTypeNode(node) = node {
                node.types[2] = union(&["Lorem", "Ipsum"]);
            }
        }),
        "line 1909" => change(|node| {
            if let AnyNode::IntersectionTypeNode(node) = node {
                node.types.push(union(&["Lorem", "Ipsum"]));
            }
        }),
        "line 1929" => change(|node| {
            if let AnyNode::IntersectionTypeNode(node) = node {
                node.types.insert(0, union(&["Lorem", "Ipsum"]));
            }
        }),
        "line 1949" => change(|node| {
            if let AnyNode::IntersectionTypeNode(node) = node {
                node.types = vec![union(&["Lorem", "Ipsum"]), ident("Baz"), ident("Dolor")];
            }
        }),
        "line 1973" => change(|node| {
            if let AnyNode::IdentifierTypeNode(node) = node
                && node.name == "integer"
            {
                node.name = "int".into();
            }
        }),
        "line 1990" => Box::new(EnterNode(|node: &mut AnyNode| {
            if let AnyNode::ArrayTypeNode(_) = node {
                return Visit::Replace(
                    GenericTypeNode::new(
                        ident("array"),
                        vec![ident("int")],
                        vec![Variance::Invariant],
                    )
                    .into(),
                );
            }
            Visit::Keep
        })),
        "line 2011" => change(|node| {
            if let AnyNode::UnionTypeNode(node) = node {
                node.types = vec![ident("int"), ident("null")];
            }
        }),
        "line 2031" => change(|node| {
            if let AnyNode::ParamTagValueNode(node) = node {
                node.r#type = TypeNode::Const(ConstTypeNode::new(ConstExprNode::ConstFetch(
                    ConstFetchNode::new("DateTimeImmutable", "ATOM"),
                )));
            }
        }),
        "line 2048" => change(|node| {
            if let AnyNode::ParamTagValueNode(node) = node {
                node.r#type = ident("Ipsum");
            }
        }),
        "line 2065" => change(|node| {
            if let AnyNode::TypeAliasImportTagValueNode(node) = node {
                node.imported_from = ident("Bar");
            }
        }),
        "line 2082" => change(|node| {
            if let AnyNode::DoctrineArrayItem(node) = node {
                node.key = None;
            }
        }),
        "line 2099" | "line 2116" => change(|node| {
            if let AnyNode::DoctrineArrayItem(node) = node {
                node.key = Some(DoctrineArrayKey::Identifier(IdentifierTypeNode::new("b")));
            }
        }),
        "line 2143" => change(|node| {
            if let AnyNode::ParamTagValueNode(node) = node {
                node.parameter_name = "$bar".into();
            }
        }),
        "line 2160" => change(|node| {
            if let AnyNode::PhpDocTextNode(node) = node
                && !node.text.is_empty()
            {
                node.text = "Changed line\nsecond line".into();
            }
        }),
        "line 2177" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children.push(PhpDocChildNode::Tag(PhpDocTagNode::new(
                    "@return",
                    PhpDocTagValueNode::Return(ReturnTagValueNode::new(
                        ident("int"),
                        "first\n\n  second",
                    )),
                )));
            }
        }),
        "changeDoctrineDescriptionVisitor" => change(|node| {
            if let AnyNode::DoctrineTagValueNode(node) = node {
                node.description = "other description".into();
            }
        }),
        "line 2245" => change(|node| {
            if let AnyNode::DoctrineAnnotation(node) = node {
                node.arguments = ["1", "2", "3"]
                    .into_iter()
                    .map(|v| DoctrineArgument::new(None, doctrine_int(v)))
                    .collect();
            }
        }),
        "line 2277" => change(|node| {
            if let AnyNode::DoctrineAnnotation(node) = node {
                node.arguments
                    .push(DoctrineArgument::new(None, doctrine_int("3")));
            }
        }),
        "renameDoctrineTagVisitor" => change(|node| {
            if let AnyNode::PhpDocTagNode(node) = node
                && let PhpDocTagValueNode::Doctrine(value) = &mut node.value
            {
                node.name = "@Bar".into();
                value.annotation.name = "@Bar".into();
            }
        }),
        "line 2330" => change(|node| {
            if let AnyNode::PhpDocTagNode(node) = node {
                node.name = "@phpstan-param".into();
            }
        }),
        "line 2364" => change(|node| {
            if let AnyNode::DoctrineArray(node) = node {
                node.items
                    .push(DoctrineArrayItem::new(None, doctrine_int("4")));
            }
        }),
        "line 2381" => change(|node| {
            if let AnyNode::DoctrineArgument(node) = node
                && node.key.as_ref().is_some_and(|key| key.name == "name")
            {
                node.value = DoctrineValue::ConstExpr(ConstExprNode::DoctrineString(
                    DoctrineConstExprStringNode::new("bar"),
                ));
            }
        }),
        "line 2398" => change(|node| match node {
            AnyNode::PhpDocTagNode(node) => node.name = "@Bar".into(),
            AnyNode::DoctrineAnnotation(node) => node.name = "@Bar".into(),
            _ => {}
        }),
        "line 2418" => change(|node| {
            if let AnyNode::ParamImmediatelyInvokedCallableTagValueNode(node) = node {
                node.parameter_name = "$bar".into();
                node.description = "foo".into();
            }
        }),
        "line 2436" => change(|node| {
            if let AnyNode::ParamLaterInvokedCallableTagValueNode(node) = node {
                node.parameter_name = "$bar".into();
                node.description = "foo".into();
            }
        }),
        "line 2454" => change(|node| {
            if let AnyNode::ParamClosureThisTagValueNode(node) = node {
                node.r#type = ident("Bar");
                node.parameter_name = "$taste".into();
                node.description = "hehe".into();
            }
        }),
        "line 2473" => change(|node| {
            if let AnyNode::PureUnlessCallableIsImpureTagValueNode(node) = node {
                node.parameter_name = "$bar".into();
                node.description = "foo".into();
            }
        }),
        "line 2491" => change(|node| {
            if let AnyNode::PureUnlessParameterIsPassedTagValueNode(node) = node {
                node.parameter_name = "$bar".into();
                node.description = "foo".into();
            }
        }),
        "line 2509" => change(|node| {
            if let AnyNode::ReturnTagValueNode(node) = node
                && let TypeNode::OffsetAccess(r#type) = &mut node.r#type
            {
                *r#type.r#type = TypeNode::Const(ConstTypeNode::new(ConstExprNode::ConstFetch(
                    ConstFetchNode::new("self", "FOO"),
                )));
            }
        }),
        "line 2526" | "line 2648" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.sealed = true;
            }
        }),
        "line 2543" | "line 2665" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.unsealed_type = Some(ArrayShapeUnsealedTypeNode::new(ident("string"), None));
            }
        }),
        "line 2576" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                let unsealed = node.unsealed_type.as_mut().expect("an unsealed type");
                *unsealed.value_type = ident("bool");
            }
        }),
        "line 2594" | "line 2612" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                let unsealed = node.unsealed_type.as_mut().expect("an unsealed type");
                unsealed.key_type = Some(Box::new(ident("int")));
            }
        }),
        "line 2630" | "line 2682" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.sealed = true;
                node.unsealed_type = None;
            }
        }),
        "singleCommentLineAddFront" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                node.items.insert(
                    0,
                    with_comment(shape_item(None, "float"), "// A fractional number"),
                );
            }
        }),
        "singleCommentLineAddMiddle" => change(|node| {
            if let AnyNode::ArrayShapeNode(node) = node {
                insert_second(
                    &mut node.items,
                    with_comment(shape_item(None, "float"), "// A fractional number"),
                );
            }
        }),
        "addCommentToCallableParamsFront" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                node.parameters.insert(
                    0,
                    with_comment(
                        callable_parameter("Foo", "$foo"),
                        "// never pet a burning dog",
                    ),
                );
            }
        }),
        "addCommentToCallableParamsMiddle" => change(|node| {
            if let AnyNode::CallableTypeNode(node) = node {
                node.parameters.push(with_comment(
                    callable_parameter("Bar", "$bar"),
                    "// never pet a burning dog",
                ));
            }
        }),
        "addCommentToObjectShapeItemFront" => change(|node| {
            if let AnyNode::ObjectShapeNode(node) = node {
                node.items.insert(
                    0,
                    with_comment(object_item("foo", "float"), "// A fractional number"),
                );
            }
        }),
        "addCommentToObjectShapeItemMiddle" => change(|node| {
            if let AnyNode::ObjectShapeNode(node) = node {
                insert_second(
                    &mut node.items,
                    with_comment(object_item("bar", "float"), "// A fractional number"),
                );
            }
        }),
        "removeFirstType" => change(|node| match node {
            AnyNode::UnionTypeNode(node) => {
                node.types.remove(0);
            }
            AnyNode::IntersectionTypeNode(node) => {
                node.types.remove(0);
            }
            _ => {}
        }),
        "line 3102" => change(|node| {
            if let AnyNode::UnionTypeNode(node) = node {
                node.types = node.types.drain(2..4).collect();
            }
        }),
        "unsetSecond" => change(|node| match node {
            AnyNode::PhpDocNode(node) => unset(&mut node.children, 1),
            AnyNode::UnionTypeNode(node) => unset(&mut node.types, 1),
            _ => {}
        }),
        "line 3165" => change(|node| {
            if let AnyNode::PhpDocNode(node) = node {
                node.children
                    .push(PhpDocChildNode::Text(PhpDocTextNode::new("")));
                node.children.push(PhpDocChildNode::Tag(PhpDocTagNode::new(
                    "@return",
                    PhpDocTagValueNode::Return(ReturnTagValueNode::new(ident("int"), "")),
                )));
            }
        }),
        "line 3189" => change(|node| {
            if let AnyNode::TemplateDeclarationTypeNode(node) = node {
                *node.bound = ident("Bar");
            }
        }),
        other => panic!("no visitor for {other}"),
    }
}

/// The visitor of `unsetAttributes()`.
struct UnsetAttributes;

impl NodeVisitor for UnsetAttributes {
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        for key in [
            Attribute::START_LINE,
            Attribute::END_LINE,
            Attribute::START_INDEX,
            Attribute::END_INDEX,
            Attribute::ORIGINAL_NODE,
            Attribute::COMMENTS,
        ] {
            node.set_attribute(key, None);
        }
        Visit::Keep
    }
}

/// `unsetAttributes()`.
fn unset_attributes(node: impl Into<AnyNode>) -> AnyNode {
    let mut visitor = UnsetAttributes;
    let mut nodes = NodeTraverser::new(vec![&mut visitor])
        .traverse(vec![node.into()])
        .expect("a traversal");
    nodes.remove(0)
}

/// Parses `php_doc`, changes a copy with `visitor` and prints it.
fn print_changed(php_doc: &str, visitor: &mut dyn NodeVisitor) -> (String, PhpDocNode) {
    let parser = php_doc_parser();
    let mut tokens = tokens(config(), php_doc);
    let php_doc_node = parser.parse(&mut tokens).expect("a PHPDoc");
    let mut cloning_visitor = CloningVisitor;
    let new_nodes = NodeTraverser::new(vec![&mut cloning_visitor])
        .traverse(vec![php_doc_node.clone().into()])
        .expect("a traversal");
    let mut new_nodes = NodeTraverser::new(vec![visitor])
        .traverse(new_nodes)
        .expect("a traversal");
    let AnyNode::PhpDocNode(new_node) = new_nodes.remove(0) else {
        panic!("not a PhpDocNode");
    };
    let printed = Printer::new()
        .print_format_preserving(&new_node, &php_doc_node, &tokens)
        .expect("a printed PHPDoc");
    (printed, new_node)
}

#[test]
fn testPrintFormatPreserving() {
    let failures: Vec<String> = rows(&PRINTER, "print_format_preserving")
        .iter()
        .filter_map(|row| {
            let label = row["visitor"].as_str().expect("visitor");
            let args: Vec<String> = row["args"]
                .as_array()
                .expect("args")
                .iter()
                .map(|a| a.as_str().expect("arg").to_owned())
                .collect();
            let mut visitor = visitor(label, &args);
            let (actual, new_node) =
                print_changed(row["input"].as_str().expect("input"), visitor.as_mut());
            if row["expected"] != actual.as_str() {
                return Some(format!(
                    "{} ({label}): expected\n{}\ngot\n{actual}",
                    row["name"],
                    row["expected"].as_str().unwrap_or_default()
                ));
            }
            let reparsed = php_doc_parser()
                .parse(&mut tokens(config(), &actual))
                .expect("a PHPDoc");
            (unset_attributes(new_node) != unset_attributes(reparsed))
                .then(|| format!("{} ({label}): the reparsed node differs", row["name"]))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn testPrintType() {
    for row in rows(&PRINTER, "print_type") {
        let node = load::r#type(&row["node"]);
        let php_doc = Printer::new().print(&node);
        assert_eq!(row["expected"], php_doc.as_str(), "row {}", row["name"]);

        let reparsed = type_parser()
            .parse(&mut tokens(ParserConfig::default(), &php_doc))
            .expect("a type");
        assert_eq!(
            unset_attributes(node),
            unset_attributes(reparsed),
            "row {}",
            row["name"]
        );
    }
}

#[test]
fn testPrintNameNodes() {
    for row in rows(&PRINTER, "print_name_nodes") {
        let node = load::r#type(&row["node"]);
        assert_eq!(
            row["expected"],
            Printer::new().print(&node).as_str(),
            "row {}",
            row["name"]
        );
        assert_eq!(
            row["expected_to_string"],
            node.to_string().as_str(),
            "row {}",
            row["name"]
        );
    }
}

#[test]
fn testPrintTypeAliasImportWithNameNode() {
    let node = TypeAliasImportTagValueNode::new(
        "Foo".to_owned(),
        TypeNode::FullyQualifiedName(FullyQualifiedNameNode::new("Some\\Bar")),
        Some("Baz".to_owned()),
    );
    assert_eq!("Foo from \\Some\\Bar as Baz", Printer::new().print(&node));
    assert_eq!("Foo from \\Some\\Bar as Baz", node.to_string());
}

#[test]
fn testPrintFormatPreservingNameNodes() {
    let mut visitor = EnterNode(|node: &mut AnyNode| match node {
        AnyNode::IdentifierTypeNode(node) if node.name == "Foo" => {
            Visit::Replace(FullyQualifiedNameNode::new("Some\\Foo").into())
        }
        AnyNode::IdentifierTypeNode(node) if node.name == "Some\\Bar" => Visit::Replace(
            RelativeNameNode::new("Bar")
                .expect("a relative name")
                .into(),
        ),
        _ => Visit::Keep,
    });

    let php_doc =
        "/**\n * @param  Foo<int,  Some\\Bar>  $a  description\n * @return array<Foo|null>\n */";
    let expected = "/**\n * @param  \\Some\\Foo<int,  Bar>  $a  description\n * @return array<\\Some\\Foo|null>\n */";

    assert_eq!(expected, print_changed(php_doc, &mut visitor).0);
}

#[test]
fn testPrintPhpDocNode() {
    for row in rows(&PRINTER, "print_php_doc_node") {
        let node = load::php_doc(&row["node"]);
        let php_doc = Printer::new().print(&node);
        assert_eq!(row["expected"], php_doc.as_str(), "row {}", row["name"]);

        let reparsed = php_doc_parser()
            .parse(&mut tokens(ParserConfig::default(), &php_doc))
            .expect("a PHPDoc");
        assert_eq!(
            unset_attributes(node),
            unset_attributes(reparsed),
            "row {}",
            row["name"]
        );
    }
}
