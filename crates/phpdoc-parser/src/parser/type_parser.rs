//! Port of `PHPStan\PhpDocParser\Parser\TypeParser`: the PHPDoc type
//! grammar (unions, intersections, generics, shapes, callables,
//! conditional types, offset access and constant types).
//!
//! Upstream methods that catch a `ParserException` to try another reading
//! take a save point and roll back on `Err` here, in the same places.
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/TypeParser.php

use std::result;

use super::token_iterator::to_i64;
use super::{
    ConstExprParser, ParserException, TokenIterator, normalize_to_decimal, unescape_string,
};
use crate::ParserConfig;
use crate::ast::const_expr::{
    ConstExprIntegerNode, ConstExprNode, ConstExprStringNode, ConstFetchNode, QuoteType,
};
use crate::ast::php_doc::TemplateTagValueNode;
use crate::ast::types::{
    ArrayShapeItemKey, ArrayShapeItemNode, ArrayShapeKind, ArrayShapeNode,
    ArrayShapeUnsealedTypeNode, ArrayTypeNode, CallableTypeNode, CallableTypeParameterNode,
    ConditionalTypeForParameterNode, ConditionalTypeNode, ConstTypeNode, GenericTypeNode,
    IdentifierTypeNode, IntersectionTypeNode, NullableTypeNode, ObjectShapeItemKey,
    ObjectShapeItemNode, ObjectShapeNode, OffsetAccessTypeNode, TemplateDeclarationTypeNode,
    ThisTypeNode, TypeNode, UnionTypeNode, Variance,
};
use crate::ast::{Attribute, AttributeValue, Node};
use crate::lexer::TokenKind;
use crate::stack::with_room;

type Result<T> = result::Result<T, ParserException>;

/// Reads a template tag's description from the tokens.
pub type DescriptionParser<'a> = &'a mut dyn FnMut(&mut TokenIterator) -> Result<String>;

/// `TypeParser`: parses a PHPDoc type, such as `array<int, string>|null`.
#[derive(Debug, Clone, Default)]
pub struct TypeParser {
    config: ParserConfig,
    const_expr_parser: ConstExprParser,
}

/// The current line and token index, where a node starts.
fn start_of(tokens: &TokenIterator) -> (i64, i64) {
    (
        to_i64(tokens.current_token_line()),
        to_i64(tokens.current_token_index()),
    )
}

/// The `startLine` and `startIndex` attributes of a node, when both are set.
fn start_attributes<N: Node>(node: &N) -> Option<(i64, i64)> {
    let line = node
        .get_attribute(Attribute::START_LINE)
        .and_then(AttributeValue::as_int)?;
    let index = node
        .get_attribute(Attribute::START_INDEX)
        .and_then(AttributeValue::as_int)?;
    Some((line, index))
}

/// The shapes an identifier can start.
#[derive(Clone, Copy)]
enum ShapeKind {
    /// `object{...}`
    Object,
    /// `array{...}`, `list{...}` and their non-empty kinds.
    Array(ArrayShapeKind),
}

/// Whether an identifier can start a shape: `array`, `list`,
/// `non-empty-array`, `non-empty-list` or `object`.
fn shape_kind(name: &str) -> Option<ShapeKind> {
    if name == "object" {
        return Some(ShapeKind::Object);
    }
    ArrayShapeKind::from_name(name).map(ShapeKind::Array)
}

impl TypeParser {
    /// `new TypeParser($config, $constExprParser)`.
    #[must_use]
    pub const fn new(config: ParserConfig, const_expr_parser: ConstExprParser) -> Self {
        Self {
            config,
            const_expr_parser,
        }
    }

    /// `parse($tokens)`: one type. The tokens after it stay in `tokens`.
    pub fn parse(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        let start = start_of(tokens);
        let mut r#type;
        if tokens.is_current_token_type(&[TokenKind::Nullable]) {
            r#type = self.parse_nullable(tokens)?;
        } else {
            r#type = self.parse_atomic(tokens)?;
            tokens.push_save_point();
            tokens.skip_new_line_tokens_and_consume_comments();
            if let Ok(Some(enriched)) = self.enrich_type_on_union_or_intersection(tokens, &r#type) {
                r#type = enriched;
                tokens.drop_save_point();
            } else {
                tokens.rollback();
                if let Some(enriched) =
                    self.enrich_type_on_union_or_intersection(tokens, &r#type)?
                {
                    r#type = enriched;
                }
            }
        }
        Ok(self.enrich_with_attributes(tokens, r#type, start))
    }

    fn enrich_type_on_union_or_intersection(
        &self,
        tokens: &mut TokenIterator,
        r#type: &TypeNode,
    ) -> Result<Option<TypeNode>> {
        if tokens.is_current_token_type(&[TokenKind::Union]) {
            return self.parse_union(tokens, r#type.clone()).map(Some);
        }
        if tokens.is_current_token_type(&[TokenKind::Intersection]) {
            return self.parse_intersection(tokens, r#type.clone()).map(Some);
        }
        Ok(None)
    }

    /// `enrichWithAttributes($tokens, $type, $startLine, $startIndex)`
    /// (internal upstream): sets the attributes the config asks for, and
    /// gives the node the comments read since the last node.
    pub fn enrich_with_attributes<N: Node>(
        &self,
        tokens: &mut TokenIterator,
        mut node: N,
        (start_line, start_index): (i64, i64),
    ) -> N {
        if self.config.use_lines_attributes {
            node.set_attribute(Attribute::START_LINE, Some(start_line.into()));
            node.set_attribute(
                Attribute::END_LINE,
                Some(to_i64(tokens.current_token_line()).into()),
            );
        }
        let comments = tokens.flush_comments();
        if self.config.use_comments_attributes {
            node.set_attribute(Attribute::COMMENTS, Some(comments.into()));
        }
        if self.config.use_index_attributes {
            node.set_attribute(Attribute::START_INDEX, Some(start_index.into()));
            node.set_attribute(
                Attribute::END_INDEX,
                Some(to_i64(tokens.end_index_of_last_relevant_token()).into()),
            );
        }
        node
    }

    fn sub_parse(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        let start = start_of(tokens);
        let r#type = if tokens.is_current_token_type(&[TokenKind::Nullable]) {
            self.parse_nullable(tokens)?
        } else if tokens.is_current_token_type(&[TokenKind::Variable]) {
            let name = tokens.current_token_value().to_owned();
            self.parse_conditional_for_parameter(tokens, name)?
        } else {
            let r#type = self.parse_atomic(tokens)?;
            if tokens.is_current_token_value("is") {
                self.parse_conditional(tokens, r#type)?
            } else {
                tokens.skip_new_line_tokens_and_consume_comments();
                if tokens.is_current_token_type(&[TokenKind::Union]) {
                    self.sub_parse_union(tokens, r#type)?
                } else if tokens.is_current_token_type(&[TokenKind::Intersection]) {
                    self.sub_parse_intersection(tokens, r#type)?
                } else {
                    r#type
                }
            }
        };
        Ok(self.enrich_with_attributes(tokens, r#type, start))
    }

    fn parse_atomic(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        with_room(|| self.parse_atomic_type(tokens))
    }

    fn parse_atomic_type(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        let start = start_of(tokens);
        if tokens.try_consume_token_type(TokenKind::OpenParentheses) {
            tokens.skip_new_line_tokens_and_consume_comments();
            let mut r#type = self.sub_parse(tokens)?;
            tokens.skip_new_line_tokens_and_consume_comments();
            tokens.consume_token_type(TokenKind::CloseParentheses)?;
            if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                r#type = self.try_parse_array_or_offset_access(tokens, r#type);
            }
            return Ok(self.enrich_with_attributes(tokens, r#type, start));
        }
        if tokens.try_consume_token_type(TokenKind::ThisVariable) {
            let mut r#type =
                self.enrich_with_attributes(tokens, TypeNode::This(ThisTypeNode::new()), start);
            if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                r#type = self.try_parse_array_or_offset_access(tokens, r#type);
            }
            return Ok(self.enrich_with_attributes(tokens, r#type, start));
        }
        let current_token_value = tokens.current_token_value().to_owned();
        tokens.push_save_point(); // because of ConstFetchNode
        if tokens.try_consume_token_type(TokenKind::Identifier) {
            let identifier = self.enrich_with_attributes(
                tokens,
                IdentifierTypeNode::new(current_token_value),
                start,
            );
            if tokens.is_current_token_type(&[TokenKind::DoubleColon]) {
                tokens.rollback(); // because of ConstFetchNode
            } else {
                tokens.drop_save_point(); // because of ConstFetchNode
                let name = identifier.name.clone();
                let mut r#type = TypeNode::Identifier(identifier);
                if tokens.is_current_token_type(&[TokenKind::OpenAngleBracket]) {
                    tokens.push_save_point();
                    let is_html = self.is_html(tokens);
                    tokens.rollback();
                    if is_html {
                        return Ok(r#type);
                    }
                    let (callable, parsed) = self.try_parse_callable(tokens, r#type, true);
                    r#type = callable;
                    if !parsed {
                        r#type = TypeNode::Generic(self.parse_generic(tokens, r#type)?);
                        if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                            r#type = self.try_parse_array_or_offset_access(tokens, r#type);
                        }
                    }
                } else if tokens.is_current_token_type(&[TokenKind::OpenParentheses]) {
                    r#type = self.try_parse_callable(tokens, r#type, false).0;
                } else if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                    r#type = self.try_parse_array_or_offset_access(tokens, r#type);
                } else if let Some(kind) = shape_kind(&name)
                    && tokens.is_current_token_type(&[TokenKind::OpenCurlyBracket])
                    && !tokens.is_preceded_by_horizontal_whitespace()
                {
                    r#type = match kind {
                        ShapeKind::Object => {
                            TypeNode::ObjectShape(self.parse_object_shape(tokens)?)
                        }
                        ShapeKind::Array(kind) => {
                            TypeNode::ArrayShape(self.parse_array_shape(tokens, kind)?)
                        }
                    };
                    if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                        let enriched = self.enrich_with_attributes(tokens, r#type, start);
                        r#type = self.try_parse_array_or_offset_access(tokens, enriched);
                    }
                }
                return Ok(self.enrich_with_attributes(tokens, r#type, start));
            }
        } else {
            tokens.drop_save_point(); // because of ConstFetchNode
        }
        self.parse_const_type(tokens, start)
    }

    /// The constant expression that ends `parseAtomic()` and
    /// `parseCallableReturnType()`.
    fn parse_const_type(&self, tokens: &mut TokenIterator, start: (i64, i64)) -> Result<TypeNode> {
        let current_token_value = tokens.current_token_value().to_owned();
        let current_token_type = tokens.current_token_type();
        let current_token_offset = tokens.current_token_offset();
        let current_token_line = tokens.current_token_line();
        let const_expr = self.const_expr_parser.parse(tokens)?;
        if let ConstExprNode::Array(_) = const_expr {
            return Err(ParserException::new(
                &current_token_value,
                current_token_type,
                current_token_offset,
                TokenKind::Identifier,
                None,
                Some(current_token_line),
            ));
        }
        let mut r#type = self.enrich_with_attributes(
            tokens,
            TypeNode::Const(ConstTypeNode::new(const_expr)),
            start,
        );
        if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
            r#type = self.try_parse_array_or_offset_access(tokens, r#type);
        }
        Ok(r#type)
    }

    fn parse_union(&self, tokens: &mut TokenIterator, r#type: TypeNode) -> Result<TypeNode> {
        let mut types = vec![r#type];
        while tokens.try_consume_token_type(TokenKind::Union) {
            types.push(self.parse_atomic(tokens)?);
            tokens.push_save_point();
            tokens.skip_new_line_tokens_and_consume_comments();
            if !tokens.is_current_token_type(&[TokenKind::Union]) {
                tokens.rollback();
                break;
            }
            tokens.drop_save_point();
        }
        Ok(TypeNode::Union(UnionTypeNode::new(types)))
    }

    fn sub_parse_union(&self, tokens: &mut TokenIterator, r#type: TypeNode) -> Result<TypeNode> {
        let mut types = vec![r#type];
        while tokens.try_consume_token_type(TokenKind::Union) {
            tokens.skip_new_line_tokens_and_consume_comments();
            types.push(self.parse_atomic(tokens)?);
            tokens.skip_new_line_tokens_and_consume_comments();
        }
        Ok(TypeNode::Union(UnionTypeNode::new(types)))
    }

    fn parse_intersection(&self, tokens: &mut TokenIterator, r#type: TypeNode) -> Result<TypeNode> {
        let mut types = vec![r#type];
        while tokens.try_consume_token_type(TokenKind::Intersection) {
            types.push(self.parse_atomic(tokens)?);
            tokens.push_save_point();
            tokens.skip_new_line_tokens_and_consume_comments();
            if !tokens.is_current_token_type(&[TokenKind::Intersection]) {
                tokens.rollback();
                break;
            }
            tokens.drop_save_point();
        }
        Ok(TypeNode::Intersection(IntersectionTypeNode::new(types)))
    }

    fn sub_parse_intersection(
        &self,
        tokens: &mut TokenIterator,
        r#type: TypeNode,
    ) -> Result<TypeNode> {
        let mut types = vec![r#type];
        while tokens.try_consume_token_type(TokenKind::Intersection) {
            tokens.skip_new_line_tokens_and_consume_comments();
            types.push(self.parse_atomic(tokens)?);
            tokens.skip_new_line_tokens_and_consume_comments();
        }
        Ok(TypeNode::Intersection(IntersectionTypeNode::new(types)))
    }

    /// The part after `is` shared by both conditional forms.
    fn parse_conditional_rest(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<(bool, TypeNode, TypeNode, TypeNode)> {
        let mut negated = false;
        if tokens.is_current_token_value("not") {
            negated = true;
            tokens.consume_token_type(TokenKind::Identifier)?;
        }
        let target_type = self.parse(tokens)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.consume_token_type(TokenKind::Nullable)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        let if_type = self.parse(tokens)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.consume_token_type(TokenKind::Colon)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        let else_type = self.sub_parse(tokens)?;
        Ok((negated, target_type, if_type, else_type))
    }

    fn parse_conditional(
        &self,
        tokens: &mut TokenIterator,
        subject_type: TypeNode,
    ) -> Result<TypeNode> {
        tokens.consume_token_type(TokenKind::Identifier)?;
        let (negated, target_type, if_type, else_type) = self.parse_conditional_rest(tokens)?;
        Ok(TypeNode::Conditional(ConditionalTypeNode::new(
            subject_type,
            target_type,
            if_type,
            else_type,
            negated,
        )))
    }

    fn parse_conditional_for_parameter(
        &self,
        tokens: &mut TokenIterator,
        parameter_name: String,
    ) -> Result<TypeNode> {
        tokens.consume_token_type(TokenKind::Variable)?;
        tokens.consume_token_value(TokenKind::Identifier, "is")?;
        let (negated, target_type, if_type, else_type) = self.parse_conditional_rest(tokens)?;
        Ok(TypeNode::ConditionalForParameter(
            ConditionalTypeForParameterNode::new(
                parameter_name,
                target_type,
                if_type,
                else_type,
                negated,
            ),
        ))
    }

    fn parse_nullable(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        tokens.consume_token_type(TokenKind::Nullable)?;
        let r#type = self.parse_atomic(tokens)?;
        Ok(TypeNode::Nullable(NullableTypeNode::new(r#type)))
    }

    /// `isHtml($tokens)`: whether the `<` at the current token opens an
    /// HTML tag that is closed further on.
    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    pub fn is_html(&self, tokens: &mut TokenIterator) -> bool {
        if tokens
            .consume_token_type(TokenKind::OpenAngleBracket)
            .is_err()
        {
            return false;
        }
        if !tokens.is_current_token_type(&[TokenKind::Identifier]) {
            return false;
        }
        let html_tag_name = tokens.current_token_value().to_owned();
        tokens.next();
        if !tokens.try_consume_token_type(TokenKind::CloseAngleBracket) {
            return false;
        }
        // every end tag the walk below looks for contains this
        if !tokens.has_end_tag_candidate_ahead(&html_tag_name) {
            return false;
        }
        let end_tag = format!("</{html_tag_name}>");
        let inner = format!("/{html_tag_name}>");
        while !tokens.is_current_token_type(&[TokenKind::End]) {
            if (tokens.try_consume_token_type(TokenKind::OpenAngleBracket)
                && tokens.current_token_value().contains(&inner))
                || tokens.current_token_value().ends_with(&end_tag)
            {
                return true;
            }
            tokens.next();
        }
        false
    }

    /// `parseGeneric($tokens, $baseType)`: `<...>` after `base_type`.
    pub fn parse_generic(
        &self,
        tokens: &mut TokenIterator,
        base_type: TypeNode,
    ) -> Result<GenericTypeNode> {
        tokens.consume_token_type(TokenKind::OpenAngleBracket)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        let start = start_attributes(&base_type);
        let mut generic_types = Vec::new();
        let mut variances = Vec::new();
        let mut is_first = true;
        while is_first || tokens.try_consume_token_type(TokenKind::Comma) {
            tokens.skip_new_line_tokens_and_consume_comments();
            // trailing comma case
            if !is_first && tokens.is_current_token_type(&[TokenKind::CloseAngleBracket]) {
                break;
            }
            is_first = false;
            let (r#type, variance) = self.parse_generic_type_argument(tokens)?;
            generic_types.push(r#type);
            variances.push(variance);
            tokens.skip_new_line_tokens_and_consume_comments();
        }
        let mut r#type = GenericTypeNode::new(base_type, generic_types, variances);
        if let Some(start) = start {
            r#type = self.enrich_with_attributes(tokens, r#type, start);
        } else {
            // The comments read between the arguments have to be given away
            // even where the node is not placed, or they would still be waiting
            // for a node once the whole PHPDoc has been read
            tokens.flush_comments();
        }
        tokens.consume_token_type(TokenKind::CloseAngleBracket)?;
        Ok(r#type)
    }

    /// `parseGenericTypeArgument($tokens)`: one argument and its variance.
    pub fn parse_generic_type_argument(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<(TypeNode, Variance)> {
        let start = start_of(tokens);
        if tokens.try_consume_token_type(TokenKind::Wildcard) {
            return Ok((
                self.enrich_with_attributes(tokens, TypeNode::identifier("mixed"), start),
                Variance::Bivariant,
            ));
        }
        let variance = if tokens.try_consume_token_value("contravariant") {
            Variance::Contravariant
        } else if tokens.try_consume_token_value("covariant") {
            Variance::Covariant
        } else {
            if let Some(template) = self.try_parse_template_declaration(tokens)? {
                return Ok((template, Variance::Invariant));
            }
            Variance::Invariant
        };
        let r#type = self.parse(tokens)?;
        Ok((r#type, variance))
    }

    /// `tryParseTemplateDeclaration()`: a template declared in a generic
    /// argument, like `T of Foo`; `None`, with the tokens untouched, when
    /// the argument is not one.
    fn try_parse_template_declaration(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<Option<TypeNode>> {
        if !tokens.is_current_token_type(&[TokenKind::Identifier]) {
            return Ok(None);
        }
        let start = start_of(tokens);
        let name = tokens.current_token_value().to_owned();
        tokens.push_save_point();
        tokens.next();
        if !tokens.try_consume_token_value("of") && !tokens.try_consume_token_value("as") {
            tokens.rollback();
            return Ok(None);
        }
        tokens.drop_save_point();
        // The comments written before the template belong to it, not to its bound
        let comments = tokens.flush_comments();
        let bound = self.parse(tokens)?;
        let mut template = self.enrich_with_attributes(
            tokens,
            TypeNode::TemplateDeclaration(TemplateDeclarationTypeNode::new(name, bound)),
            start,
        );
        if self.config.use_comments_attributes {
            template.set_attribute(Attribute::COMMENTS, Some(comments.into()));
        }
        Ok(Some(template))
    }

    /// `parseTemplateTagValue($tokens, $parseDescription)`:
    /// `T of Upper super Lower = Default description`.
    pub fn parse_template_tag_value(
        &self,
        tokens: &mut TokenIterator,
        parse_description: Option<DescriptionParser<'_>>,
    ) -> Result<TemplateTagValueNode> {
        let name = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Identifier)?;
        let mut upper_bound = None;
        let mut lower_bound = None;
        if tokens.try_consume_token_value("of") || tokens.try_consume_token_value("as") {
            upper_bound = Some(self.parse(tokens)?);
        }
        if tokens.try_consume_token_value("super") {
            lower_bound = Some(self.parse(tokens)?);
        }
        let default = if tokens.try_consume_token_value("=") {
            Some(self.parse(tokens)?)
        } else {
            None
        };
        let description = match parse_description {
            Some(parse_description) => parse_description(tokens)?,
            None => String::new(),
        };
        // Upstream throws a LogicException for an empty name, which an
        // identifier token never is.
        Ok(TemplateTagValueNode::new(
            name,
            upper_bound,
            description,
            default,
            lower_bound,
        ))
    }

    fn parse_callable(
        &self,
        tokens: &mut TokenIterator,
        identifier: TypeNode,
        has_template: bool,
    ) -> Result<TypeNode> {
        let templates = if has_template {
            self.parse_template_types(tokens)?
        } else {
            Vec::new()
        };
        tokens.consume_token_type(TokenKind::OpenParentheses)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        let mut parameters = Vec::new();
        if !tokens.is_current_token_type(&[TokenKind::CloseParentheses]) {
            parameters.push(self.parse_callable_parameter(tokens)?);
            tokens.skip_new_line_tokens_and_consume_comments();
            while tokens.try_consume_token_type(TokenKind::Comma) {
                tokens.skip_new_line_tokens_and_consume_comments();
                if tokens.is_current_token_type(&[TokenKind::CloseParentheses]) {
                    break;
                }
                parameters.push(self.parse_callable_parameter(tokens)?);
                tokens.skip_new_line_tokens_and_consume_comments();
            }
        }
        tokens.consume_token_type(TokenKind::CloseParentheses)?;
        tokens.consume_token_type(TokenKind::Colon)?;
        let start = start_of(tokens);
        let return_type = self.parse_callable_return_type(tokens)?;
        let return_type = self.enrich_with_attributes(tokens, return_type, start);
        Ok(TypeNode::Callable(CallableTypeNode::new(
            identifier,
            parameters,
            return_type,
            templates,
        )))
    }

    /// `parseTemplateTypes($tokens)`: the `<T, U of Foo>` of a callable
    /// type or of a type alias.
    pub fn parse_template_types(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<Vec<TemplateTagValueNode>> {
        tokens.consume_token_type(TokenKind::OpenAngleBracket)?;
        let mut templates = Vec::new();
        let mut is_first = true;
        while is_first || tokens.try_consume_token_type(TokenKind::Comma) {
            tokens.skip_new_line_tokens_and_consume_comments();
            // trailing comma case
            if !is_first && tokens.is_current_token_type(&[TokenKind::CloseAngleBracket]) {
                break;
            }
            is_first = false;
            let start = start_of(tokens);
            let template = self.parse_template_tag_value(tokens, None)?;
            templates.push(self.enrich_with_attributes(tokens, template, start));
            tokens.skip_new_line_tokens_and_consume_comments();
        }
        tokens.consume_token_type(TokenKind::CloseAngleBracket)?;
        Ok(templates)
    }

    fn parse_callable_parameter(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<CallableTypeParameterNode> {
        let start = start_of(tokens);
        let r#type = self.parse(tokens)?;
        let is_reference = tokens.try_consume_token_type(TokenKind::Reference);
        let is_variadic = tokens.try_consume_token_type(TokenKind::Variadic);
        let parameter_name = if tokens.is_current_token_type(&[TokenKind::Variable]) {
            let name = tokens.current_token_value().to_owned();
            tokens.consume_token_type(TokenKind::Variable)?;
            name
        } else {
            String::new()
        };
        let is_optional = tokens.try_consume_token_type(TokenKind::Equal);
        Ok(self.enrich_with_attributes(
            tokens,
            CallableTypeParameterNode::new(
                r#type,
                is_reference,
                is_variadic,
                parameter_name,
                is_optional,
            ),
            start,
        ))
    }

    fn parse_callable_return_type(&self, tokens: &mut TokenIterator) -> Result<TypeNode> {
        let start = start_of(tokens);
        if tokens.is_current_token_type(&[TokenKind::Nullable]) {
            return self.parse_nullable(tokens);
        }
        if tokens.try_consume_token_type(TokenKind::OpenParentheses) {
            let mut r#type = self.sub_parse(tokens)?;
            tokens.consume_token_type(TokenKind::CloseParentheses)?;
            if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                r#type = self.try_parse_array_or_offset_access(tokens, r#type);
            }
            return Ok(r#type);
        }
        if tokens.try_consume_token_type(TokenKind::ThisVariable) {
            let mut r#type = TypeNode::This(ThisTypeNode::new());
            if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                let enriched = self.enrich_with_attributes(tokens, r#type, start);
                r#type = self.try_parse_array_or_offset_access(tokens, enriched);
            }
            return Ok(r#type);
        }
        let current_token_value = tokens.current_token_value().to_owned();
        tokens.push_save_point(); // because of ConstFetchNode
        if tokens.try_consume_token_type(TokenKind::Identifier) {
            if tokens.is_current_token_type(&[TokenKind::DoubleColon]) {
                tokens.rollback(); // because of ConstFetchNode
            } else {
                // PHP leaves this save point on the stack.
                let name = current_token_value.clone();
                let mut r#type = TypeNode::identifier(current_token_value);
                if tokens.is_current_token_type(&[TokenKind::OpenAngleBracket]) {
                    let enriched = self.enrich_with_attributes(tokens, r#type, start);
                    r#type = TypeNode::Generic(self.parse_generic(tokens, enriched)?);
                    if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                        let enriched = self.enrich_with_attributes(tokens, r#type, start);
                        r#type = self.try_parse_array_or_offset_access(tokens, enriched);
                    }
                } else if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                    let enriched = self.enrich_with_attributes(tokens, r#type, start);
                    r#type = self.try_parse_array_or_offset_access(tokens, enriched);
                } else if let Some(kind) = shape_kind(&name)
                    && tokens.is_current_token_type(&[TokenKind::OpenCurlyBracket])
                    && !tokens.is_preceded_by_horizontal_whitespace()
                {
                    r#type = match kind {
                        ShapeKind::Object => {
                            TypeNode::ObjectShape(self.parse_object_shape(tokens)?)
                        }
                        ShapeKind::Array(kind) => {
                            // upstream enriches the identifier it passes,
                            // which parseArrayShape() does not keep
                            let _ = self.enrich_with_attributes(tokens, r#type, start);
                            TypeNode::ArrayShape(self.parse_array_shape(tokens, kind)?)
                        }
                    };
                    if tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
                        let enriched = self.enrich_with_attributes(tokens, r#type, start);
                        r#type = self.try_parse_array_or_offset_access(tokens, enriched);
                    }
                }
                return Ok(r#type);
            }
        } else {
            tokens.drop_save_point(); // because of ConstFetchNode
        }
        self.parse_const_type(tokens, start)
    }

    /// `tryParseCallable()`: the callable, and `true`; or, when it does
    /// not parse, `identifier` back with the tokens rolled back, and
    /// `false`.
    fn try_parse_callable(
        &self,
        tokens: &mut TokenIterator,
        identifier: TypeNode,
        has_template: bool,
    ) -> (TypeNode, bool) {
        tokens.push_save_point();
        if let Ok(r#type) = self.parse_callable(tokens, identifier.clone(), has_template) {
            tokens.drop_save_point();
            (r#type, true)
        } else {
            tokens.rollback();
            (identifier, false)
        }
    }

    fn try_parse_array_or_offset_access(
        &self,
        tokens: &mut TokenIterator,
        mut r#type: TypeNode,
    ) -> TypeNode {
        let start = start_attributes(&r#type);
        while tokens.is_current_token_type(&[TokenKind::OpenSquareBracket]) {
            tokens.push_save_point();
            let can_be_offset_access_type = !tokens.is_preceded_by_horizontal_whitespace();
            let step = (|| -> Result<Option<TypeNode>> {
                tokens.consume_token_type(TokenKind::OpenSquareBracket)?;
                if can_be_offset_access_type
                    && !tokens.is_current_token_type(&[TokenKind::CloseSquareBracket])
                {
                    let offset = self.parse(tokens)?;
                    tokens.consume_token_type(TokenKind::CloseSquareBracket)?;
                    Ok(Some(offset))
                } else {
                    tokens.consume_token_type(TokenKind::CloseSquareBracket)?;
                    Ok(None)
                }
            })();
            let Ok(offset) = step else {
                tokens.rollback();
                break;
            };
            tokens.drop_save_point();
            r#type = match offset {
                Some(offset) => TypeNode::OffsetAccess(OffsetAccessTypeNode::new(r#type, offset)),
                None => TypeNode::Array(ArrayTypeNode::new(r#type)),
            };
            if let Some(start) = start {
                r#type = self.enrich_with_attributes(tokens, r#type, start);
            }
        }
        r#type
    }

    fn parse_array_shape(
        &self,
        tokens: &mut TokenIterator,
        kind: ArrayShapeKind,
    ) -> Result<ArrayShapeNode> {
        tokens.consume_token_type(TokenKind::OpenCurlyBracket)?;
        let mut items = Vec::new();
        let mut sealed = true;
        let mut unsealed_type = None;
        loop {
            tokens.skip_new_line_tokens_and_consume_comments();
            if tokens.try_consume_token_type(TokenKind::CloseCurlyBracket) {
                return Ok(ArrayShapeNode::create_sealed(items, kind));
            }
            if tokens.try_consume_token_type(TokenKind::Variadic) {
                sealed = false;
                tokens.skip_new_line_tokens_and_consume_comments();
                if tokens.is_current_token_type(&[TokenKind::OpenAngleBracket]) {
                    unsealed_type = Some(if kind == ArrayShapeKind::Array {
                        self.parse_array_shape_unsealed_type(tokens)?
                    } else {
                        self.parse_list_shape_unsealed_type(tokens)?
                    });
                    tokens.skip_new_line_tokens_and_consume_comments();
                }
                tokens.try_consume_token_type(TokenKind::Comma);
                break;
            }
            items.push(self.parse_array_shape_item(tokens)?);
            tokens.skip_new_line_tokens_and_consume_comments();
            let done = !tokens.try_consume_token_type(TokenKind::Comma);
            if tokens.current_token_type() == TokenKind::Comment {
                tokens.next();
            }
            if done {
                break;
            }
        }
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.consume_token_type(TokenKind::CloseCurlyBracket)?;
        if sealed {
            return Ok(ArrayShapeNode::create_sealed(items, kind));
        }
        Ok(ArrayShapeNode::create_unsealed(items, unsealed_type, kind))
    }

    fn parse_array_shape_item(&self, tokens: &mut TokenIterator) -> Result<ArrayShapeItemNode> {
        let start = start_of(tokens);
        // parse any comments above the item
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.push_save_point();
        let attempt = (|| -> Result<(ArrayShapeItemKey, bool, TypeNode)> {
            let key = self.parse_array_shape_key(tokens)?;
            let optional = tokens.try_consume_token_type(TokenKind::Nullable);
            tokens.consume_token_type(TokenKind::Colon)?;
            let value = self.parse(tokens)?;
            Ok((key, optional, value))
        })();
        if let Ok((key, optional, value)) = attempt {
            tokens.drop_save_point();
            return Ok(self.enrich_with_attributes(
                tokens,
                ArrayShapeItemNode::new(Some(key), optional, value),
                start,
            ));
        }
        tokens.rollback();
        let value = self.parse(tokens)?;
        Ok(self.enrich_with_attributes(tokens, ArrayShapeItemNode::new(None, false, value), start))
    }

    fn parse_array_shape_key(&self, tokens: &mut TokenIterator) -> Result<ArrayShapeItemKey> {
        let start = start_of(tokens);
        let key = if tokens.is_current_token_type(&[TokenKind::Integer]) {
            let key = ArrayShapeItemKey::Integer(ConstExprIntegerNode::new(normalize_to_decimal(
                tokens.current_token_value(),
            )));
            tokens.next();
            key
        } else if let Some(string) = Self::string_key(tokens) {
            ArrayShapeItemKey::String(string)
        } else {
            let identifier = tokens.current_token_value().to_owned();
            tokens.consume_token_type(TokenKind::Identifier)?;
            if tokens.try_consume_token_type(TokenKind::DoubleColon) {
                let class_constant_name = tokens.current_token_value().to_owned();
                tokens.consume_token_type(TokenKind::Identifier)?;
                ArrayShapeItemKey::ConstFetch(ConstFetchNode::new(identifier, class_constant_name))
            } else {
                ArrayShapeItemKey::Identifier(IdentifierTypeNode::new(identifier))
            }
        };
        Ok(self.enrich_with_attributes(tokens, key, start))
    }

    /// A single- or double-quoted string key, read and passed.
    fn string_key(tokens: &mut TokenIterator) -> Option<ConstExprStringNode> {
        let quote_type = match tokens.current_token_type() {
            TokenKind::SingleQuotedString => QuoteType::SingleQuoted,
            TokenKind::DoubleQuotedString => QuoteType::DoubleQuoted,
            _ => return None,
        };
        let key =
            ConstExprStringNode::new(unescape_string(tokens.current_token_value()), quote_type);
        tokens.next();
        Some(key)
    }

    fn parse_array_shape_unsealed_type(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<ArrayShapeUnsealedTypeNode> {
        let start = start_of(tokens);
        tokens.consume_token_type(TokenKind::OpenAngleBracket)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        // a template may be declared by the key, as in ...<K of key-of<Config>, Config[K]>,
        // so a declaration has to be followed by the value type
        let template_declaration = self.try_parse_template_declaration(tokens)?;
        let is_declaration = template_declaration.is_some();
        let mut value_type = match template_declaration {
            Some(declaration) => declaration,
            None => self.parse(tokens)?,
        };
        tokens.skip_new_line_tokens_and_consume_comments();
        let mut key_type = None;
        if is_declaration {
            tokens.consume_token_type(TokenKind::Comma)?;
        }
        if is_declaration || tokens.try_consume_token_type(TokenKind::Comma) {
            tokens.skip_new_line_tokens_and_consume_comments();
            key_type = Some(value_type);
            value_type = self.parse(tokens)?;
            tokens.skip_new_line_tokens_and_consume_comments();
        }
        tokens.consume_token_type(TokenKind::CloseAngleBracket)?;
        Ok(self.enrich_with_attributes(
            tokens,
            ArrayShapeUnsealedTypeNode::new(value_type, key_type),
            start,
        ))
    }

    fn parse_list_shape_unsealed_type(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<ArrayShapeUnsealedTypeNode> {
        let start = start_of(tokens);
        tokens.consume_token_type(TokenKind::OpenAngleBracket)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        let value_type = self.parse(tokens)?;
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.consume_token_type(TokenKind::CloseAngleBracket)?;
        Ok(self.enrich_with_attributes(
            tokens,
            ArrayShapeUnsealedTypeNode::new(value_type, None),
            start,
        ))
    }

    fn parse_object_shape(&self, tokens: &mut TokenIterator) -> Result<ObjectShapeNode> {
        tokens.consume_token_type(TokenKind::OpenCurlyBracket)?;
        let mut items = Vec::new();
        loop {
            tokens.skip_new_line_tokens_and_consume_comments();
            if tokens.try_consume_token_type(TokenKind::CloseCurlyBracket) {
                return Ok(ObjectShapeNode::new(items));
            }
            items.push(self.parse_object_shape_item(tokens)?);
            tokens.skip_new_line_tokens_and_consume_comments();
            if !tokens.try_consume_token_type(TokenKind::Comma) {
                break;
            }
        }
        tokens.skip_new_line_tokens_and_consume_comments();
        tokens.consume_token_type(TokenKind::CloseCurlyBracket)?;
        Ok(ObjectShapeNode::new(items))
    }

    fn parse_object_shape_item(&self, tokens: &mut TokenIterator) -> Result<ObjectShapeItemNode> {
        let start = start_of(tokens);
        tokens.skip_new_line_tokens_and_consume_comments();
        let key = self.parse_object_shape_key(tokens)?;
        let optional = tokens.try_consume_token_type(TokenKind::Nullable);
        tokens.consume_token_type(TokenKind::Colon)?;
        let value = self.parse(tokens)?;
        Ok(self.enrich_with_attributes(
            tokens,
            ObjectShapeItemNode::new(key, optional, value),
            start,
        ))
    }

    fn parse_object_shape_key(&self, tokens: &mut TokenIterator) -> Result<ObjectShapeItemKey> {
        let start = start_of(tokens);
        let key = if let Some(string) = Self::string_key(tokens) {
            ObjectShapeItemKey::String(string)
        } else {
            let key = IdentifierTypeNode::new(tokens.current_token_value());
            tokens.consume_token_type(TokenKind::Identifier)?;
            ObjectShapeItemKey::Identifier(key)
        };
        Ok(self.enrich_with_attributes(tokens, key, start))
    }
}
