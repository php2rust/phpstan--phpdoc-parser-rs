//! Port of `PHPStan\PhpDocParser\Printer\Printer`: prints nodes, and
//! reprints a changed PHPDoc keeping the formatting of what did not
//! change.
//!
//! PHP's `LogicException`s are [`LogicException`] errors (an empty
//! message, as upstream's). Upstream compares nodes by identity (`===`);
//! here nodes are values and compare equal, attributes included, which
//! for parsed nodes (each with its own token indexes) picks the same ones.
//!
//! Upstream: phpstan/phpdoc-parser src/Printer/Printer.php

mod differ;

use std::mem;

pub use differ::{DiffElem, DiffType, Differ};

use crate::ast::php_doc::{
    MethodTagValueParameterNode, PhpDocNode, PhpDocTagValueNode, TemplateTagValueNode, php_trim,
};
use crate::ast::types::{
    ArrayShapeItemNode, CallableTypeParameterNode, NameNode, ObjectShapeItemNode, TypeNode,
    Variance,
};
use crate::ast::{
    AnyNode, AnyNodeRef, Attribute, AttributeValue, Comment, LogicException, Node, NodeValue, Prop,
};
use crate::lexer::TokenKind;
use crate::parser::TokenIterator;
use crate::stack::with_room;

/// `$listInsertionMap`: what goes between the items of a list property.
fn list_insertion(map_key: &str) -> Option<&'static str> {
    Some(match map_key {
        "PhpDocNode->children" => "\n * ",
        "UnionTypeNode->types" => "|",
        "IntersectionTypeNode->types" => "&",
        "ArrayShapeNode->items"
        | "ObjectShapeNode->items"
        | "CallableTypeNode->parameters"
        | "CallableTypeNode->templateTypes"
        | "GenericTypeNode->genericTypes"
        | "ConstExprArrayNode->items"
        | "MethodTagValueNode->parameters"
        | "TypeAliasTagValueNode->templateTypes"
        | "DoctrineArray->items"
        | "DoctrineAnnotation->arguments" => ", ",
        _ => return None,
    })
}

/// `$emptyListInsertionMap`: `[$find, $extraLeft, $extraRight]` for adding
/// to an empty list.
fn empty_list_insertion(
    map_key: &str,
) -> Option<(Option<&'static str>, &'static str, &'static str)> {
    Some(match map_key {
        "CallableTypeNode->parameters" | "DoctrineAnnotation->arguments" => (Some("("), "", ""),
        "ArrayShapeNode->items" | "ObjectShapeNode->items" | "DoctrineArray->items" => {
            (Some("{"), "", "")
        }
        _ => return None,
    })
}

/// `$parenthesesMap`: the classes a node property puts in parentheses.
fn parentheses(map_key: &str) -> Option<&'static [&'static str]> {
    Some(match map_key {
        "CallableTypeNode->returnType" => {
            &["CallableTypeNode", "UnionTypeNode", "IntersectionTypeNode"]
        }
        "ArrayTypeNode->type" => &[
            "CallableTypeNode",
            "UnionTypeNode",
            "IntersectionTypeNode",
            "ConstTypeNode",
            "NullableTypeNode",
        ],
        "OffsetAccessTypeNode->type" => &[
            "CallableTypeNode",
            "UnionTypeNode",
            "IntersectionTypeNode",
            "NullableTypeNode",
        ],
        "NullableTypeNode->type" | "ConditionalTypeNode->subjectType" => {
            &["UnionTypeNode", "IntersectionTypeNode", "NullableTypeNode"]
        }
        _ => return None,
    })
}

/// `$parenthesesListMap`: the classes a list property puts in parentheses.
fn parentheses_list(map_key: &str) -> Option<&'static [&'static str]> {
    match map_key {
        "IntersectionTypeNode->types" | "UnionTypeNode->types" => {
            Some(&["IntersectionTypeNode", "UnionTypeNode", "NullableTypeNode"])
        }
        _ => None,
    }
}

/// `Printer`: writes a syntax tree as text.
#[derive(Debug, Clone)]
pub struct Printer {
    /// Newline, indentation and asterisk at the start of a PHPDoc line,
    /// written after each newline in a printed text or description.
    line_start: String,
}

impl Default for Printer {
    fn default() -> Self {
        Self::new()
    }
}

/// A node's `originalNode` attribute.
fn original_of(node: AnyNodeRef<'_>) -> Option<AnyNodeRef<'_>> {
    node.attributes()
        .get(Attribute::ORIGINAL_NODE)
        .and_then(AttributeValue::as_node)
        .map(AnyNode::view)
}

/// An int attribute as a token index; a missing or negative one is the
/// `LogicException` upstream throws for a negative one.
fn index_attribute(node: AnyNodeRef<'_>, key: &str) -> Result<usize, LogicException> {
    node.attributes()
        .get(key)
        .and_then(AttributeValue::as_int)
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(logic_exception)
}

/// An int attribute, as upstream reads it to compare.
fn int_attribute(node: AnyNodeRef<'_>, key: &str) -> Option<i64> {
    node.attributes().get(key).and_then(AttributeValue::as_int)
}

/// The `comments` attribute, `[]` when not set.
fn node_comments(node: AnyNodeRef<'_>) -> &[Comment] {
    node.attributes()
        .get(Attribute::COMMENTS)
        .and_then(AttributeValue::as_comments)
        .unwrap_or_default()
}

/// `new LogicException()`.
const fn logic_exception() -> LogicException {
    LogicException(String::new())
}

/// `getContentBetween()`, which throws past the last token.
fn content_between(
    tokens: &TokenIterator,
    start_pos: usize,
    end_pos: usize,
) -> Result<String, LogicException> {
    tokens
        .get_content_between(start_pos, end_pos)
        .ok_or_else(logic_exception)
}

/// `getDetectedNewline() ?? "\n"`.
fn newline(tokens: &TokenIterator) -> &'static str {
    tokens.get_detected_newline().unwrap_or("\n")
}

impl Printer {
    /// `new Printer()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            line_start: "\n *".to_owned(),
        }
    }

    /// `printFormatPreserving($node, $originalNode, $originalTokens)`:
    /// `node` is `original_node` changed (cloned with the
    /// [`crate::ast::node_visitor::CloningVisitor`] first), printed with the
    /// formatting of `original_tokens` where it did not change.
    pub fn print_format_preserving(
        &mut self,
        node: &PhpDocNode,
        original_node: &PhpDocNode,
        original_tokens: &TokenIterator,
    ) -> Result<String, LogicException> {
        let line_start = mem::replace(&mut self.line_start, detect_line_start(original_tokens));
        let result =
            self.print_format_preserving_with_line_start(node, original_node, original_tokens);
        self.line_start = line_start;
        result
    }

    fn print_format_preserving_with_line_start(
        &self,
        node: &PhpDocNode,
        original_node: &PhpDocNode,
        original_tokens: &TokenIterator,
    ) -> Result<String, LogicException> {
        let mut token_index = 0;
        let nodes: Vec<AnyNodeRef<'_>> = node.children.iter().map(AnyNodeRef::from).collect();
        let original_nodes: Vec<AnyNodeRef<'_>> = original_node
            .children
            .iter()
            .map(AnyNodeRef::from)
            .collect();
        let result = self.print_array_format_preserving(
            &nodes,
            &original_nodes,
            original_tokens,
            &mut token_index,
            "PhpDocNode",
            "children",
        )?;
        if let Some(result) = result {
            return Ok(result
                + &content_between(
                    original_tokens,
                    token_index,
                    original_tokens.get_token_count(),
                )?);
        }
        Ok(self.print(node))
    }

    /// `print(Node $node)`.
    pub fn print<'a>(&self, node: impl Into<AnyNodeRef<'a>>) -> String {
        let node = node.into();
        with_room(|| self.print_node(node))
    }

    fn print_node(&self, node: AnyNodeRef<'_>) -> String {
        match node {
            AnyNodeRef::PhpDocNode(node) => {
                let children: Vec<String> = node
                    .children
                    .iter()
                    .map(|child| {
                        let s = self.add_line_starts(&self.print(child));
                        if s.is_empty() { s } else { format!(" {s}") }
                    })
                    .collect();
                format!("/**\n *{}\n */", children.join("\n *"))
            }
            AnyNodeRef::PhpDocTextNode(node) => node.text.clone(),
            AnyNodeRef::PhpDocTagNode(node) => {
                if let PhpDocTagValueNode::Doctrine(value) = &node.value {
                    return self.print(value);
                }
                php_trim(&format!("{} {}", node.name, self.print(&node.value))).to_owned()
            }
            AnyNodeRef::MethodTagValueParameterNode(node) => self.print_method_parameter(node),
            AnyNodeRef::CallableTypeParameterNode(node) => self.print_callable_parameter(node),
            AnyNodeRef::ArrayShapeUnsealedTypeNode(node) => node.key_type.as_ref().map_or_else(
                || format!("<{}>", self.print_type(&node.value_type)),
                |key_type| {
                    format!(
                        "<{}, {}>",
                        self.print_type(key_type),
                        self.print_type(&node.value_type)
                    )
                },
            ),
            AnyNodeRef::DoctrineAnnotation(node) => node.to_string(),
            AnyNodeRef::DoctrineArgument(node) => node.to_string(),
            AnyNodeRef::DoctrineArray(node) => node.to_string(),
            AnyNodeRef::DoctrineArrayItem(node) => node.to_string(),
            AnyNodeRef::ArrayShapeItemNode(node) => self.print_array_shape_item(node),
            AnyNodeRef::ObjectShapeItemNode(node) => self.print_object_shape_item(node),
            AnyNodeRef::ConstExprArrayItemNode(node) => node.to_string(),
            other if other.is_php_doc_tag_value_node() => self.print_tag_value(other),
            other if other.is_type_node() => self.print_type_ref(other),
            // ConstExprNode classes do not contain nodes that need smart
            // printer logic.
            other => other.to_string(),
        }
    }

    fn print_method_parameter(&self, node: &MethodTagValueParameterNode) -> String {
        let r#type = node
            .r#type
            .as_ref()
            .map_or_else(String::new, |t| format!("{} ", self.print(t)));
        let is_reference = if node.is_reference { "&" } else { "" };
        let is_variadic = if node.is_variadic { "..." } else { "" };
        let default = node
            .default_value
            .as_ref()
            .map_or_else(String::new, |d| format!(" = {}", self.print(d)));
        format!(
            "{type}{is_reference}{is_variadic}{}{default}",
            node.parameter_name
        )
    }

    fn print_callable_parameter(&self, node: &CallableTypeParameterNode) -> String {
        let r#type = format!("{} ", self.print(&*node.r#type));
        let is_reference = if node.is_reference { "&" } else { "" };
        let is_variadic = if node.is_variadic { "..." } else { "" };
        let is_optional = if node.is_optional { "=" } else { "" };
        php_trim(&format!(
            "{type}{is_reference}{is_variadic}{}",
            node.parameter_name
        ))
        .to_owned()
            + is_optional
    }

    fn print_array_shape_item(&self, node: &ArrayShapeItemNode) -> String {
        node.key_name.as_ref().map_or_else(
            || self.print_type(&node.value_type),
            |key_name| {
                format!(
                    "{}{}: {}",
                    self.print(key_name),
                    if node.optional { "?" } else { "" },
                    self.print_type(&node.value_type)
                )
            },
        )
    }

    fn print_object_shape_item(&self, node: &ObjectShapeItemNode) -> String {
        format!(
            "{}{}: {}",
            self.print(&node.key_name),
            if node.optional { "?" } else { "" },
            self.print_type(&node.value_type)
        )
    }

    fn print_template_types(&self, template_types: &[TemplateTagValueNode]) -> String {
        template_types
            .iter()
            .map(|t| self.print(t))
            .collect::<Vec<_>>()
            .join(", ")
    }

    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn print_tag_value(&self, node: AnyNodeRef<'_>) -> String {
        // only nodes that contain another node are handled here
        // the rest falls back on (string) $node
        let trim = |s: String| php_trim(&s).to_owned();
        match node {
            AnyNodeRef::AssertTagMethodValueNode(node) => trim(format!(
                "{}{}{} {}->{}() {}",
                if node.is_negated { "!" } else { "" },
                if node.is_equality { "=" } else { "" },
                self.print_type(&node.r#type),
                node.parameter,
                node.method,
                node.description
            )),
            AnyNodeRef::AssertTagPropertyValueNode(node) => trim(format!(
                "{}{}{} {}->{} {}",
                if node.is_negated { "!" } else { "" },
                if node.is_equality { "=" } else { "" },
                self.print_type(&node.r#type),
                node.parameter,
                node.property,
                node.description
            )),
            AnyNodeRef::AssertTagValueNode(node) => trim(format!(
                "{}{}{} {} {}",
                if node.is_negated { "!" } else { "" },
                if node.is_equality { "=" } else { "" },
                self.print_type(&node.r#type),
                node.parameter,
                node.description
            )),
            AnyNodeRef::ExtendsTagValueNode(node) => {
                trim(format!("{} {}", self.print(&node.r#type), node.description))
            }
            AnyNodeRef::ImplementsTagValueNode(node) => {
                trim(format!("{} {}", self.print(&node.r#type), node.description))
            }
            AnyNodeRef::MethodTagValueNode(node) => {
                let r#static = if node.is_static { "static " } else { "" };
                let return_type = node
                    .return_type
                    .as_ref()
                    .map_or_else(String::new, |t| format!("{} ", self.print_type(t)));
                let parameters = node
                    .parameters
                    .iter()
                    .map(|p| self.print(p))
                    .collect::<Vec<_>>()
                    .join(", ");
                let description = if node.description.is_empty() {
                    String::new()
                } else {
                    format!(" {}", node.description)
                };
                let template_types = if node.template_types.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", self.print_template_types(&node.template_types))
                };
                format!(
                    "{static}{return_type}{}{template_types}({parameters}){description}",
                    node.method_name
                )
            }
            AnyNodeRef::MixinTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::RequireExtendsTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::RequireImplementsTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::SealedTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::ParamOutTagValueNode(node) => trim(format!(
                "{} {} {}",
                self.print_type(&node.r#type),
                node.parameter_name,
                node.description
            )),
            AnyNodeRef::ParamTagValueNode(node) => trim(format!(
                "{} {}{}{} {}",
                self.print_type(&node.r#type),
                if node.is_reference { "&" } else { "" },
                if node.is_variadic { "..." } else { "" },
                node.parameter_name,
                node.description
            )),
            AnyNodeRef::ParamImmediatelyInvokedCallableTagValueNode(node) => {
                trim(format!("{} {}", node.parameter_name, node.description))
            }
            AnyNodeRef::ParamLaterInvokedCallableTagValueNode(node) => {
                trim(format!("{} {}", node.parameter_name, node.description))
            }
            AnyNodeRef::ParamClosureThisTagValueNode(node) => trim(format!(
                "{} {} {}",
                node.r#type, node.parameter_name, node.description
            )),
            AnyNodeRef::PureUnlessCallableIsImpureTagValueNode(node) => {
                trim(format!("{} {}", node.parameter_name, node.description))
            }
            AnyNodeRef::PureUnlessParameterIsPassedTagValueNode(node) => {
                trim(format!("{} {}", node.parameter_name, node.description))
            }
            AnyNodeRef::PropertyTagValueNode(node) => trim(format!(
                "{} {} {}",
                self.print_type(&node.r#type),
                node.property_name,
                node.description
            )),
            AnyNodeRef::ReturnTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::SelfOutTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::TemplateTagValueNode(node) => {
                let upper_bound = node
                    .bound
                    .as_ref()
                    .map_or_else(String::new, |b| format!(" of {}", self.print_type(b)));
                let lower_bound = node
                    .lower_bound
                    .as_ref()
                    .map_or_else(String::new, |b| format!(" super {}", self.print_type(b)));
                let default = node
                    .default
                    .as_ref()
                    .map_or_else(String::new, |d| format!(" = {}", self.print_type(d)));
                trim(format!(
                    "{}{upper_bound}{lower_bound}{default} {}",
                    node.name, node.description
                ))
            }
            AnyNodeRef::ThrowsTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                node.description
            )),
            AnyNodeRef::TypeAliasImportTagValueNode(node) => trim(format!(
                "{} from {}{}",
                node.imported_alias,
                self.print_type(&node.imported_from),
                node.imported_as
                    .as_ref()
                    .map_or_else(String::new, |a| format!(" as {a}"))
            )),
            AnyNodeRef::TypeAliasTagValueNode(node) => {
                let template_types = if node.template_types.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", self.print_template_types(&node.template_types))
                };
                trim(format!(
                    "{}{template_types} {}",
                    node.alias,
                    self.print_type(&node.r#type)
                ))
            }
            AnyNodeRef::UsesTagValueNode(node) => {
                trim(format!("{} {}", self.print(&node.r#type), node.description))
            }
            AnyNodeRef::VarTagValueNode(node) => trim(format!(
                "{} {}",
                self.print_type(&node.r#type),
                php_trim(&format!("{} {}", node.variable_name, node.description))
            )),
            other => other.to_string(),
        }
    }

    fn print_type(&self, node: &TypeNode) -> String {
        self.print_type_ref(NodeValue::view(node))
    }

    fn print_type_ref(&self, node: AnyNodeRef<'_>) -> String {
        with_room(|| self.print_type_node(node))
    }

    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn print_type_node(&self, node: AnyNodeRef<'_>) -> String {
        match node {
            AnyNodeRef::ArrayShapeNode(node) => {
                let mut items: Vec<String> = node.items.iter().map(|i| self.print(i)).collect();
                if !node.sealed {
                    items.push(format!(
                        "...{}",
                        node.unsealed_type
                            .as_ref()
                            .map_or_else(String::new, |u| self.print(u))
                    ));
                }
                format!("{}{{{}}}", node.kind.as_str(), items.join(", "))
            }
            AnyNodeRef::ArrayTypeNode(node) => {
                format!("{}[]", self.print_offset_access_type(&node.r#type))
            }
            AnyNodeRef::CallableTypeNode(node) => {
                let return_type = if matches!(
                    *node.return_type,
                    TypeNode::Callable(_) | TypeNode::Union(_) | TypeNode::Intersection(_)
                ) {
                    self.wrap_in_parentheses(&node.return_type)
                } else {
                    self.print_type(&node.return_type)
                };
                let template = if node.template_types.is_empty() {
                    String::new()
                } else {
                    format!("<{}>", self.print_template_types(&node.template_types))
                };
                let parameters = node
                    .parameters
                    .iter()
                    .map(|p| self.print(p))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{}{template}({parameters}): {return_type}",
                    self.print_type(&node.identifier)
                )
            }
            AnyNodeRef::ConditionalTypeForParameterNode(node) => format!(
                "({} {} {} ? {} : {})",
                node.parameter_name,
                if node.negated { "is not" } else { "is" },
                self.print_type(&node.target_type),
                self.print_type(&node.r#if),
                self.print_type(&node.r#else)
            ),
            AnyNodeRef::ConditionalTypeNode(node) => format!(
                "({} {} {} ? {} : {})",
                self.print_conditional_subject_type(&node.subject_type),
                if node.negated { "is not" } else { "is" },
                self.print_type(&node.target_type),
                self.print_type(&node.r#if),
                self.print_type(&node.r#else)
            ),
            AnyNodeRef::ConstTypeNode(node) => node.const_expr.to_string(),
            AnyNodeRef::GenericTypeNode(node) => {
                let generic_types: Vec<String> = node
                    .generic_types
                    .iter()
                    .enumerate()
                    .map(|(index, r#type)| {
                        match node
                            .variances
                            .get(index)
                            .copied()
                            .unwrap_or(Variance::Invariant)
                        {
                            Variance::Invariant => self.print_type(r#type),
                            Variance::Bivariant => "*".to_owned(),
                            variance => format!("{} {}", variance.as_str(), self.print(r#type)),
                        }
                    })
                    .collect();
                format!(
                    "{}<{}>",
                    self.print_type(&node.r#type),
                    generic_types.join(", ")
                )
            }
            AnyNodeRef::IdentifierTypeNode(node) => node.name.clone(),
            AnyNodeRef::TemplateDeclarationTypeNode(node) => {
                format!("{} of {}", node.name, self.print_type(&node.bound))
            }
            AnyNodeRef::FullyQualifiedNameNode(node) => node.to_code_string(),
            AnyNodeRef::RelativeNameNode(node) => node.to_code_string(),
            AnyNodeRef::IntersectionTypeNode(node) => self.print_list_type(&node.types, "&"),
            AnyNodeRef::UnionTypeNode(node) => self.print_list_type(&node.types, "|"),
            AnyNodeRef::InvalidTypeNode(node) => node.to_string(),
            AnyNodeRef::NullableTypeNode(node) => {
                if matches!(
                    *node.r#type,
                    TypeNode::Intersection(_) | TypeNode::Union(_) | TypeNode::Nullable(_)
                ) {
                    format!("?({})", self.print_type(&node.r#type))
                } else {
                    format!("?{}", self.print_type(&node.r#type))
                }
            }
            AnyNodeRef::ObjectShapeNode(node) => {
                let items: Vec<String> = node.items.iter().map(|i| self.print(i)).collect();
                format!("object{{{}}}", items.join(", "))
            }
            AnyNodeRef::OffsetAccessTypeNode(node) => format!(
                "{}[{}]",
                self.print_offset_access_type(&node.r#type),
                self.print_type(&node.offset)
            ),
            // ThisTypeNode, and what is not a type (upstream throws "Unknown
            // node type").
            other => other.to_string(),
        }
    }

    fn print_list_type(&self, types: &[TypeNode], separator: &str) -> String {
        types
            .iter()
            .map(|r#type| {
                if matches!(
                    r#type,
                    TypeNode::Intersection(_) | TypeNode::Union(_) | TypeNode::Nullable(_)
                ) {
                    self.wrap_in_parentheses(r#type)
                } else {
                    self.print_type(r#type)
                }
            })
            .collect::<Vec<_>>()
            .join(separator)
    }

    fn wrap_in_parentheses(&self, node: &TypeNode) -> String {
        format!("({})", self.print_type(node))
    }

    /// What a conditional type asks about, written so that it is read back
    /// as the very same type.
    fn print_conditional_subject_type(&self, r#type: &TypeNode) -> String {
        if matches!(
            r#type,
            TypeNode::Union(_) | TypeNode::Intersection(_) | TypeNode::Nullable(_)
        ) {
            return self.wrap_in_parentheses(r#type);
        }
        self.print_type(r#type)
    }

    fn print_offset_access_type(&self, r#type: &TypeNode) -> String {
        if matches!(
            r#type,
            TypeNode::Callable(_)
                | TypeNode::Union(_)
                | TypeNode::Intersection(_)
                | TypeNode::Nullable(_)
        ) {
            return self.wrap_in_parentheses(r#type);
        }
        self.print_type(r#type)
    }

    /// `printArrayFormatPreserving()`; `None` is upstream's `null`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn print_array_format_preserving(
        &self,
        nodes: &[AnyNodeRef<'_>],
        original_nodes: &[AnyNodeRef<'_>],
        original_tokens: &TokenIterator,
        token_index: &mut usize,
        parent_node_class: &str,
        sub_node_name: &str,
    ) -> Result<Option<String>, LogicException> {
        let differ = Differ::new(|a: &AnyNodeRef<'_>, b: &AnyNodeRef<'_>| {
            original_of(*b).is_some_and(|original| original == *a)
        });
        let diff = differ.diff_with_replacements(original_nodes, nodes);
        let map_key = format!("{parent_node_class}->{sub_node_name}");
        let mut insert_str = list_insertion(&map_key).map(str::to_owned);
        let parentheses_list = parentheses_list(&map_key);
        let in_parentheses_list = |node: AnyNodeRef<'_>| {
            parentheses_list.is_some_and(|l| l.contains(&node.short_class_name()))
        };
        let mut result = String::new();
        let mut before_first_keep_or_replace = true;
        let mut skip_removed_node = false;
        let mut delayed_add: Vec<AnyNodeRef<'_>> = Vec::new();
        let mut insert_newline = false;
        let newline = newline(original_tokens);

        let (is_multiline, mut before_asterisk_indent, mut after_asterisk_indent) =
            is_multiline(*token_index, original_nodes, original_tokens)?;

        if insert_str.as_deref() == Some("\n * ") {
            if let Some((before, after)) = detect_last_child_indent(original_nodes, original_tokens)
            {
                before_asterisk_indent = before;
                after_asterisk_indent = after;
            }
            insert_str = Some(format!(
                "{newline}{before_asterisk_indent}*{after_asterisk_indent}"
            ));
        }
        let line_break = format!("{newline}{before_asterisk_indent}*{after_asterisk_indent}");

        for (i, diff_elem) in diff.iter().enumerate() {
            match diff_elem.r#type {
                DiffType::Keep | DiffType::Replace => {
                    before_first_keep_or_replace = false;
                    let (Some(&arr_item), Some(&orig_array_item)) = (diff_elem.new, diff_elem.old)
                    else {
                        return Ok(None);
                    };
                    let item_start_pos = index_attribute(orig_array_item, Attribute::START_INDEX)?;
                    let item_end_pos = index_attribute(orig_array_item, Attribute::END_INDEX)?;
                    if item_start_pos < *token_index {
                        return Err(logic_exception());
                    }

                    let comments = node_comments(arr_item);
                    let orig_comments = node_comments(orig_array_item);

                    if skip_removed_node {
                        // the separator after the removed first item belongs to it
                        skip_removed_node = false;
                    } else {
                        result += &content_between(original_tokens, *token_index, item_start_pos)?;
                    }

                    for delayed_add_node in mem::take(&mut delayed_add) {
                        let parentheses_needed = in_parentheses_list(delayed_add_node);
                        if parentheses_needed {
                            result.push('(');
                        }
                        if insert_newline {
                            let delayed_add_comments = node_comments(delayed_add_node);
                            if !delayed_add_comments.is_empty() {
                                result += &print_comments(
                                    delayed_add_comments,
                                    &before_asterisk_indent,
                                    &after_asterisk_indent,
                                );
                                result += &line_break;
                            }
                        }
                        let printed =
                            self.print_node_format_preserving(delayed_add_node, original_tokens)?;
                        result = append_node(result, &printed, &after_asterisk_indent);
                        if parentheses_needed {
                            result.push(')');
                        }
                        result += insert_str.as_deref().unwrap_or_default();
                        if insert_newline {
                            result += &line_break;
                        }
                    }

                    let parentheses_needed =
                        in_parentheses_list(arr_item) && !in_parentheses_list(orig_array_item);
                    let add_parentheses = parentheses_needed
                        && !original_tokens.has_parentheses(item_start_pos, item_end_pos);
                    if add_parentheses {
                        result.push('(');
                    }

                    if comments != orig_comments && !comments.is_empty() {
                        result += &print_comments(
                            comments,
                            &before_asterisk_indent,
                            &after_asterisk_indent,
                        );
                        result += &line_break;
                    }

                    result += &self.print_node_format_preserving(arr_item, original_tokens)?;

                    if add_parentheses {
                        result.push(')');
                    }

                    *token_index = item_end_pos + 1;
                }
                DiffType::Add => {
                    let Some(current_insert_str) = insert_str.clone() else {
                        return Ok(None);
                    };
                    let Some(&arr_item) = diff_elem.new else {
                        return Ok(None);
                    };

                    if (current_insert_str == ", " && is_multiline)
                        || !node_comments(arr_item).is_empty()
                    {
                        insert_str = Some(",".to_owned());
                        insert_newline = true;
                    }

                    if before_first_keep_or_replace {
                        // Will be inserted at the next "replace" or "keep" element
                        delayed_add.push(arr_item);
                        continue;
                    }

                    result += insert_str.as_deref().unwrap_or_default();
                    if insert_newline {
                        let comments = node_comments(arr_item);
                        if !comments.is_empty() {
                            result += &line_break;
                            result += &print_comments(
                                comments,
                                &before_asterisk_indent,
                                &after_asterisk_indent,
                            );
                        }
                        result += &line_break;
                    }

                    let parentheses_needed = in_parentheses_list(arr_item);
                    if parentheses_needed {
                        result.push('(');
                    }

                    let printed = self.print_node_format_preserving(arr_item, original_tokens)?;
                    result = append_node(result, &printed, &after_asterisk_indent);
                    if parentheses_needed {
                        result.push(')');
                    }
                }
                DiffType::Remove => {
                    let Some(&orig_array_item) = diff_elem.old else {
                        return Ok(None);
                    };
                    let item_start_pos = index_attribute(orig_array_item, Attribute::START_INDEX)?;
                    let item_end_pos = index_attribute(orig_array_item, Attribute::END_INDEX)?;
                    if i == 0 {
                        // If we're removing from the start, keep the tokens before the node and drop those after it,
                        // instead of the other way around.
                        if map_key == "PhpDocNode->children" {
                            // the line of the removed child is dropped, the next child keeps its own line
                            let tokens = original_tokens.get_tokens();
                            for token in
                                tokens.get(*token_index..item_start_pos).unwrap_or_default()
                            {
                                if token.kind == TokenKind::PhpdocEol {
                                    break;
                                }
                                result += &token.value;
                            }
                        } else {
                            result +=
                                &content_between(original_tokens, *token_index, item_start_pos)?;
                            skip_removed_node = true;
                        }
                    }

                    *token_index = item_end_pos + 1;
                }
            }
        }

        if !delayed_add.is_empty() {
            let Some((find_token, extra_left, extra_right)) = empty_list_insertion(&map_key) else {
                return Ok(None);
            };

            if let Some(find_token) = find_token {
                let tokens = original_tokens.get_tokens();
                while let Some(token) = tokens.get(*token_index) {
                    result += &token.value;
                    *token_index += 1;
                    if token.value == find_token {
                        break;
                    }
                }
            }

            result += extra_left;
            for (n, delayed_add_node) in delayed_add.into_iter().enumerate() {
                if n > 0 {
                    result += insert_str.as_deref().unwrap_or_default();
                    if insert_newline {
                        result += &line_break;
                    }
                }
                let printed =
                    self.print_node_format_preserving(delayed_add_node, original_tokens)?;
                result = append_node(result, &printed, &after_asterisk_indent);
            }
            result += extra_right;
        }

        Ok(Some(result))
    }

    /// `printNodeFormatPreserving()`.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn print_node_format_preserving(
        &self,
        node: AnyNodeRef<'_>,
        original_tokens: &TokenIterator,
    ) -> Result<String, LogicException> {
        let Some(original_node) = original_of(node) else {
            return Ok(self.print_replacement(node));
        };

        let class = node.short_class_name();
        if class != original_node.short_class_name() {
            return Err(logic_exception());
        }

        let start_pos = index_attribute(original_node, Attribute::START_INDEX)?;
        let end_pos = index_attribute(original_node, Attribute::END_INDEX)?;

        let mut result = String::new();
        let mut pos = start_pos;
        let original_props = original_node.props();
        for ((sub_node_name, sub_node), (_, orig_sub_node)) in
            node.props().into_iter().zip(original_props)
        {
            match (sub_node, orig_sub_node) {
                (Prop::Scalar(sub_node), Prop::Scalar(orig_sub_node)) => {
                    if sub_node == orig_sub_node {
                        // Unchanged, can reuse old code
                        continue;
                    }
                    if let (AnyNodeRef::PhpDocTagNode(tag), AnyNodeRef::PhpDocTagNode(original_tag)) =
                        (node, original_node)
                        && sub_node_name == "name"
                        && content_between(original_tokens, start_pos, start_pos + 1)?
                            == original_tag.name
                    {
                        // the tag name is the first token of the tag; keep the format of the value
                        result += &tag.name;
                        pos = start_pos + 1;
                        continue;
                    }
                    if let AnyNodeRef::DoctrineAnnotation(original_annotation) = original_node
                        && sub_node_name == "name"
                        && original_annotation.name
                            != content_between(original_tokens, start_pos, start_pos + 1)?
                    {
                        // the tokens of the annotation of a Doctrine tag do not contain the name, the tag prints it
                        continue;
                    }
                    return Ok(self.print_replacement(node));
                }
                (Prop::Scalars(sub_node), Prop::Scalars(orig_sub_node)) => {
                    // A changed list of scalars has no node to keep: upstream's
                    // printArrayFormatPreserving() gives up on it.
                    if sub_node != orig_sub_node {
                        return Ok(self.print_replacement(node));
                    }
                }
                (Prop::List(sub_node), Prop::List(orig_sub_node)) => {
                    if sub_node == orig_sub_node {
                        continue;
                    }
                    // Array subnode changed, we might be able to reconstruct it
                    let list_result = self.print_array_format_preserving(
                        &sub_node,
                        &orig_sub_node,
                        original_tokens,
                        &mut pos,
                        class,
                        sub_node_name,
                    )?;
                    let Some(list_result) = list_result else {
                        return Ok(self.print_replacement(node));
                    };
                    result += &list_result;
                }
                (Prop::Node(sub_node), Prop::Node(orig_sub_node)) => {
                    let Some(orig_sub_node) = orig_sub_node else {
                        if sub_node.is_none() {
                            // Both null, nothing to do
                            continue;
                        }
                        return Ok(self.print_replacement(node));
                    };

                    let sub_start_pos = int_attribute(orig_sub_node, Attribute::START_INDEX);
                    let sub_end_pos = int_attribute(orig_sub_node, Attribute::END_INDEX);
                    if sub_start_pos.is_some_and(|p| p < 0) || sub_end_pos.is_some_and(|p| p < 0) {
                        return Err(logic_exception());
                    }

                    if sub_end_pos < sub_start_pos {
                        // the original sub-node has no tokens, e.g. a Doctrine annotation without arguments
                        if let Some(sub_node) = sub_node
                            && self.print(sub_node) == self.print(orig_sub_node)
                        {
                            continue;
                        }
                        return Ok(self.print_replacement(node));
                    }

                    let Some(sub_node) = sub_node else {
                        return Ok(self.print_replacement(node));
                    };

                    let sub_start_pos = index_attribute(orig_sub_node, Attribute::START_INDEX)?;
                    let sub_end_pos = index_attribute(orig_sub_node, Attribute::END_INDEX)?;
                    result += &content_between(original_tokens, pos, sub_start_pos)?;
                    let map_key = format!("{class}->{sub_node_name}");
                    let parentheses = parentheses(&map_key);
                    let mut parentheses_needed =
                        parentheses.is_some_and(|p| p.contains(&sub_node.short_class_name()));

                    if let Some(original_sub_node) = original_of(sub_node) {
                        parentheses_needed = parentheses_needed
                            && !parentheses
                                .is_some_and(|p| p.contains(&original_sub_node.short_class_name()));
                    }

                    let add_parentheses = parentheses_needed
                        && !original_tokens.has_parentheses(sub_start_pos, sub_end_pos);
                    if add_parentheses {
                        result.push('(');
                    }

                    result += &self.print_node_format_preserving(sub_node, original_tokens)?;
                    if add_parentheses {
                        result.push(')');
                    }

                    pos = sub_end_pos + 1;
                }
                _ => return Ok(self.print_replacement(node)),
            }
        }

        Ok(result + &content_between(original_tokens, pos, end_pos + 1)?)
    }

    /// Prints a node that replaces the tokens of the original node.
    ///
    /// The tokens of a Doctrine tag value do not contain the annotation
    /// name. The parent tag prints the name from its own tokens.
    fn print_replacement(&self, node: AnyNodeRef<'_>) -> String {
        let AnyNodeRef::DoctrineTagValueNode(tag_value) = node else {
            return self.add_line_starts(&self.print(node));
        };

        let no_tokens = tag_value.annotation.arguments.is_empty()
            && original_of(node).is_some_and(|original| {
                matches!(original, AnyNodeRef::DoctrineTagValueNode(original)
                    if original.annotation.get_attribute(Attribute::END_INDEX).and_then(AttributeValue::as_int)
                        < original.annotation.get_attribute(Attribute::START_INDEX).and_then(AttributeValue::as_int))
            });
        let arguments = if no_tokens {
            String::new()
        } else {
            format!(
                "({})",
                tag_value
                    .annotation
                    .arguments
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };

        self.add_line_starts(php_trim(&format!("{arguments} {}", tag_value.description)))
    }

    /// The parser removes the asterisk at the start of each line of a text
    /// or description. This puts it back (`~\r?\n(?=(.?))~`).
    fn add_line_starts(&self, s: &str) -> String {
        let bytes = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let mut last = 0;
        let mut i = 0;
        while i < bytes.len() {
            let start = i;
            if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
                i += 2;
            } else if bytes[i] == b'\n' {
                i += 1;
            } else {
                i += 1;
                continue;
            }
            out += &s[last..start];
            out += &self.line_start;
            if !matches!(bytes.get(i), None | Some(b'\r' | b'\n')) {
                out.push(' ');
            }
            last = i;
        }
        out += &s[last..];
        out
    }
}

/// A new empty line in a docblock is " *", without the space after the
/// asterisk.
fn append_node(mut result: String, printed_node: &str, after_asterisk_indent: &str) -> String {
    let line_start = format!("*{after_asterisk_indent}");
    if !printed_node.is_empty()
        || after_asterisk_indent.is_empty()
        || !result.ends_with(&line_start)
    {
        result += printed_node;
        return result;
    }
    result.truncate(result.len() - after_asterisk_indent.len());
    result
}

fn print_comments(
    comments: &[Comment],
    before_asterisk_indent: &str,
    after_asterisk_indent: &str,
) -> String {
    let separator = format!("\n{before_asterisk_indent}*{after_asterisk_indent}");
    comments
        .iter()
        .map(|comment| comment.get_reformatted_text().replace('\n', &separator))
        .collect::<Vec<_>>()
        .join(&separator)
}

/// `isMultiline()`: whether every item starts on a new line, and the
/// indentation before and after the asterisk.
fn is_multiline(
    initial_index: usize,
    nodes: &[AnyNodeRef<'_>],
    original_tokens: &TokenIterator,
) -> Result<(bool, String, String), LogicException> {
    let mut is_multiline = nodes.len() > 1;
    let mut pos = initial_index;
    let mut all_text = String::new();
    for &node in nodes {
        let end_pos = usize::try_from(int_attribute(node, Attribute::END_INDEX).unwrap_or(0) + 1)
            .map_err(|_| logic_exception())?;
        let text = content_between(original_tokens, pos, end_pos)?;
        all_text += &text;
        if !text.contains('\n') {
            // We require that a newline is present between *every* item. If the formatting
            // is inconsistent, with only some items having newlines, we don't consider it
            // as multiline
            is_multiline = false;
        }
        pos = end_pos;
    }

    // ~\n(?<before>[\x09\x20]*)\*(?<after>\x20*)~
    let bytes = all_text.as_bytes();
    let mut before = "";
    let mut after = "";
    let mut found = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\n' {
            i += 1;
            continue;
        }
        let before_start = i + 1;
        let mut j = before_start;
        while matches!(bytes.get(j), Some(b'\t' | b' ')) {
            j += 1;
        }
        if bytes.get(j) != Some(&b'*') {
            i += 1;
            continue;
        }
        let match_before = &all_text[before_start..j];
        let after_start = j + 1;
        let mut k = after_start;
        while bytes.get(k) == Some(&b' ') {
            k += 1;
        }
        let match_after = &all_text[after_start..k];
        found = true;
        if match_before.len() > before.len() {
            before = match_before;
        }
        if match_after.len() > after.len() {
            after = match_after;
        }
        i = k;
    }
    if !found {
        return Ok((is_multiline, " ".to_owned(), "  ".to_owned()));
    }

    let before = if before.is_empty() { " " } else { before };
    let after = if after.is_empty() { "  " } else { after };
    Ok((is_multiline, before.to_owned(), after.to_owned()))
}

/// Indentation before and after the asterisk on the line where the last
/// child of a PHPDoc starts. Other lines, e.g. the next lines of a
/// multi-line description, can have a different indentation.
fn detect_last_child_indent(
    original_nodes: &[AnyNodeRef<'_>],
    original_tokens: &TokenIterator,
) -> Option<(String, String)> {
    let tokens = original_tokens.get_tokens();
    for &node in original_nodes.iter().rev() {
        let mut index = int_attribute(node, Attribute::START_INDEX).unwrap_or(0) - 1;
        let token_at = |index: i64| usize::try_from(index).ok().and_then(|i| tokens.get(i));
        let mut line_start = String::new();
        while let Some(token) = token_at(index).filter(|t| t.kind == TokenKind::HorizontalWs) {
            line_start.insert_str(0, &token.value);
            index -= 1;
        }
        let Some(token) = token_at(index).filter(|t| t.kind == TokenKind::PhpdocEol) else {
            continue;
        };
        line_start.insert_str(0, &token.value);

        // ~\n(?<before>[\x09\x20]*)\*(?<after>[\x09\x20]*)$~
        if let Some(found) = last_line_indent(&line_start) {
            return Some(found);
        }
    }
    None
}

/// `~\n(?<before>[\x09\x20]*)\*(?<after>[\x09\x20]*)$~` on `s`.
fn last_line_indent(s: &str) -> Option<(String, String)> {
    let is_ws = |c: char| c == '\t' || c == ' ';
    for (i, _) in s.match_indices('\n') {
        let rest = &s[i + 1..];
        let before_len = rest.len() - rest.trim_start_matches(is_ws).len();
        let (before, rest) = rest.split_at(before_len);
        let Some(rest) = rest.strip_prefix('*') else {
            continue;
        };
        let after_len = rest.len() - rest.trim_start_matches(is_ws).len();
        let (after, tail) = rest.split_at(after_len);
        // `$` matches at the end, or before a final newline.
        if tail.is_empty() || tail == "\n" {
            return Some((before.to_owned(), after.to_owned()));
        }
    }
    None
}

/// `detectLineStart()`: the start of the first PHPDoc line, up to its
/// asterisk.
fn detect_line_start(original_tokens: &TokenIterator) -> String {
    for token in original_tokens.get_tokens() {
        if token.kind != TokenKind::PhpdocEol {
            continue;
        }
        if let Some(asterisk_position) = token.value.find('*') {
            return token.value[..=asterisk_position].to_owned();
        }
    }
    format!("{} *", newline(original_tokens))
}
