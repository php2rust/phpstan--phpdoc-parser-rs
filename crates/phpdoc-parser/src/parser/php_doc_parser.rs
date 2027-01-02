//! Port of `PHPStan\PhpDocParser\Parser\PhpDocParser`: a whole PHPDoc, its
//! text and its tags (including Doctrine annotations).
//!
//! Upstream: phpstan/phpdoc-parser src/Parser/PhpDocParser.php

use std::result;

use super::token_iterator::to_i64;
use super::{
    ConstExprParser, ParserException, TokenIterator, TypeParser, normalize_to_decimal,
    unescape_string,
};
use crate::ParserConfig;
use crate::ast::const_expr::{ConstExprIntegerNode, ConstExprNode, ConstExprStringNode, QuoteType};
use crate::ast::php_doc::doctrine::{
    DoctrineAnnotation, DoctrineArgument, DoctrineArray, DoctrineArrayItem, DoctrineArrayKey,
    DoctrineValue,
};
use crate::ast::php_doc::{
    AssertTagMethodValueNode, AssertTagPropertyValueNode, AssertTagValueNode,
    DeprecatedTagValueNode, DoctrineTagValueNode, ExtendsTagValueNode, GenericTagValueNode,
    ImplementsTagValueNode, InvalidTagValueNode, MethodTagValueNode, MethodTagValueParameterNode,
    MixinTagValueNode, ParamClosureThisTagValueNode, ParamImmediatelyInvokedCallableTagValueNode,
    ParamLaterInvokedCallableTagValueNode, ParamOutTagValueNode, ParamTagValueNode,
    PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode, PhpDocTextNode,
    PropertyTagValueNode, PureUnlessCallableIsImpureTagValueNode,
    PureUnlessParameterIsPassedTagValueNode, RequireExtendsTagValueNode,
    RequireImplementsTagValueNode, ReturnTagValueNode, SealedTagValueNode, SelfOutTagValueNode,
    ThrowsTagValueNode, TypeAliasImportTagValueNode, TypeAliasTagValueNode,
    TypelessParamTagValueNode, UsesTagValueNode, VarTagValueNode,
};
use crate::ast::types::{IdentifierTypeNode, InvalidTypeNode, TypeNode};
use crate::ast::{Attribute, Node};
use crate::lexer::TokenKind;
use crate::stack::with_room;

type Result<T> = result::Result<T, ParserException>;

/// `DISALLOWED_DESCRIPTION_START_TOKENS`
const DISALLOWED_DESCRIPTION_START_TOKENS: [TokenKind; 2] =
    [TokenKind::Union, TokenKind::Intersection];

/// The current line and token index, where a node starts.
fn start_of(tokens: &TokenIterator) -> (i64, i64) {
    (
        to_i64(tokens.current_token_line()),
        to_i64(tokens.current_token_index()),
    )
}

/// `rtrim($text, $chars)`.
fn rtrim_chars<'a>(text: &'a str, chars: &str) -> &'a str {
    text.trim_end_matches(|c| chars.contains(c))
}

/// `trim($text, " \t")`.
fn trim_space_tab(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
}

/// `PhpDocParser`: parses a whole PHPDoc comment.
#[derive(Debug, Clone)]
pub struct PhpDocParser {
    config: ParserConfig,
    type_parser: TypeParser,
    constant_expr_parser: ConstExprParser,
    doctrine_constant_expr_parser: ConstExprParser,
}

impl PhpDocParser {
    /// `new PhpDocParser($config, $typeParser, $constantExprParser)`.
    #[must_use]
    pub const fn new(
        config: ParserConfig,
        type_parser: TypeParser,
        constant_expr_parser: ConstExprParser,
    ) -> Self {
        let doctrine_constant_expr_parser = constant_expr_parser.to_doctrine();
        Self {
            config,
            type_parser,
            constant_expr_parser,
            doctrine_constant_expr_parser,
        }
    }

    /// `parse($tokens)`: the PHPDoc from `/**` to `*/`.
    pub fn parse(&self, tokens: &mut TokenIterator) -> Result<PhpDocNode> {
        tokens.consume_token_type(TokenKind::OpenPhpdoc)?;
        tokens.try_consume_token_type(TokenKind::PhpdocEol);
        let mut children: Vec<PhpDocChildNode> = Vec::new();
        if !tokens.is_current_token_type(&[TokenKind::ClosePhpdoc]) {
            let mut last_child = self.parse_child(tokens);
            loop {
                let takes_next_line = matches!(
                    &last_child,
                    PhpDocChildNode::Tag(tag) if matches!(
                        tag.value,
                        PhpDocTagValueNode::Doctrine(_) | PhpDocTagValueNode::Generic(_)
                    )
                );
                children.push(last_child);
                if tokens.is_current_token_type(&[TokenKind::ClosePhpdoc]) {
                    break;
                }
                if takes_next_line {
                    tokens.try_consume_token_type(TokenKind::PhpdocEol);
                    if tokens.is_current_token_type(&[TokenKind::ClosePhpdoc]) {
                        break;
                    }
                    last_child = self.parse_child(tokens);
                    continue;
                }
                if !tokens.try_consume_token_type(TokenKind::PhpdocEol) {
                    break;
                }
                if tokens.is_current_token_type(&[TokenKind::ClosePhpdoc]) {
                    break;
                }
                last_child = self.parse_child(tokens);
            }
        }
        if let Err(e) = tokens.consume_token_type(TokenKind::ClosePhpdoc) {
            let mut name = String::new();
            let start = start_of(tokens);
            if let Some(PhpDocChildNode::Tag(last)) = children.last() {
                name.clone_from(&last.name);
            }
            let value = self.enrich(
                tokens,
                PhpDocTagValueNode::Invalid(InvalidTagValueNode::new(
                    e.get_message().to_owned(),
                    e,
                )),
                start,
            );
            let tag = PhpDocTagNode::new(name, value);
            tokens.forward_to_the_end();
            // upstream throws a LogicException if comments were left over
            tokens.flush_comments();
            let tag = self.enrich(tokens, tag, start);
            return Ok(self.enrich(
                tokens,
                PhpDocNode::new(vec![PhpDocChildNode::Tag(tag)]),
                (1, 0),
            ));
        }
        // upstream throws a LogicException if comments were left over
        tokens.flush_comments();
        Ok(self.enrich(tokens, PhpDocNode::new(children), (1, 0)))
    }

    fn parse_child(&self, tokens: &mut TokenIterator) -> PhpDocChildNode {
        if tokens.is_current_token_type(&[TokenKind::PhpdocTag]) {
            let start = start_of(tokens);
            let tag = self.parse_tag(tokens);
            return PhpDocChildNode::Tag(self.enrich(tokens, tag, start));
        }
        if tokens.is_current_token_type(&[TokenKind::DoctrineTag]) {
            let start = start_of(tokens);
            let tag = tokens.current_token_value().to_owned();
            tokens.next();
            let tag_start = start_of(tokens);
            tokens.push_save_point();
            let tag_value = match self.parse_doctrine_tag_value(tokens, &tag) {
                Ok(value) => {
                    tokens.drop_save_point();
                    value
                }
                Err(e) => {
                    tokens.rollback();
                    PhpDocTagValueNode::Invalid(InvalidTagValueNode::new(
                        self.parse_text(tokens).text,
                        e,
                    ))
                }
            };
            let tag_value = self.enrich(tokens, tag_value, tag_start);
            return PhpDocChildNode::Tag(self.enrich(
                tokens,
                PhpDocTagNode::new(tag, tag_value),
                start,
            ));
        }
        let start = start_of(tokens);
        let text = self.parse_text(tokens);
        PhpDocChildNode::Text(self.enrich(tokens, text, start))
    }

    fn enrich<N: Node>(
        &self,
        tokens: &TokenIterator,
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
        if self.config.use_index_attributes {
            node.set_attribute(Attribute::START_INDEX, Some(start_index.into()));
            node.set_attribute(
                Attribute::END_INDEX,
                Some(to_i64(tokens.end_index_of_last_relevant_token()).into()),
            );
        }
        node
    }

    #[expect(clippy::unused_self, reason = "an instance method upstream")]
    fn parse_text(&self, tokens: &mut TokenIterator) -> PhpDocTextNode {
        let mut text = String::new();
        let mut savepoint = false;
        // if the next token is EOL, everything below is skipped and empty string is returned
        loop {
            let mut tmp_text = tokens
                .get_skipped_horizontal_white_space_if_any()
                .to_owned();
            tmp_text.push_str(&tokens.join_until(&[
                TokenKind::PhpdocEol,
                TokenKind::ClosePhpdoc,
                TokenKind::End,
            ]));
            text.push_str(&tmp_text);
            // stop if we're not at EOL - meaning it's the end of PHPDoc
            if !tokens.is_current_token_type(&[TokenKind::PhpdocEol, TokenKind::ClosePhpdoc]) {
                break;
            }
            if !savepoint {
                tokens.push_save_point();
                savepoint = true;
            } else if !tmp_text.is_empty() {
                tokens.drop_save_point();
                tokens.push_save_point();
            }
            tokens.push_save_point();
            tokens.next();
            // if we're at EOL, check what's next
            // if next is a PHPDoc tag, EOL, or end of PHPDoc, stop
            if tokens.is_current_token_type(&[
                TokenKind::PhpdocTag,
                TokenKind::DoctrineTag,
                TokenKind::ClosePhpdoc,
                TokenKind::End,
            ]) {
                tokens.rollback();
                break;
            }
            // otherwise if the next is text, continue building the description string
            tokens.drop_save_point();
            text.push_str(tokens.get_detected_newline().unwrap_or("\n"));
        }
        if savepoint {
            tokens.rollback();
            text = rtrim_chars(&text, tokens.get_detected_newline().unwrap_or("\n")).to_owned();
        }
        PhpDocTextNode::new(trim_space_tab(&text))
    }

    fn parse_optional_description_after_doctrine_tag(&self, tokens: &mut TokenIterator) -> String {
        let mut text = String::new();
        let mut savepoint = false;
        // if the next token is EOL, everything below is skipped and empty string is returned
        loop {
            let mut tmp_text = tokens
                .get_skipped_horizontal_white_space_if_any()
                .to_owned();
            tmp_text.push_str(&tokens.join_until(&[
                TokenKind::PhpdocTag,
                TokenKind::DoctrineTag,
                TokenKind::PhpdocEol,
                TokenKind::ClosePhpdoc,
                TokenKind::End,
            ]));
            text.push_str(&tmp_text);
            // stop if we're not at EOL - meaning it's the end of PHPDoc
            if !tokens.is_current_token_type(&[TokenKind::PhpdocEol, TokenKind::ClosePhpdoc]) {
                if !tokens.is_preceded_by_horizontal_whitespace() {
                    text.push_str(&self.parse_text(tokens).text);
                    return trim_space_tab(&text).to_owned();
                }
                if tokens.is_current_token_type(&[TokenKind::PhpdocTag]) {
                    tokens.push_save_point();
                    let child = self.parse_child(tokens);
                    if let PhpDocChildNode::Tag(child) = &child {
                        match child.value {
                            PhpDocTagValueNode::Generic(_) | PhpDocTagValueNode::Doctrine(_) => {
                                tokens.rollback();
                                break;
                            }
                            PhpDocTagValueNode::Invalid(_) => {
                                tokens.rollback();
                                tokens.push_save_point();
                                tokens.next();
                                if tokens.is_current_token_type(&[TokenKind::OpenParentheses]) {
                                    tokens.rollback();
                                    break;
                                }
                                tokens.rollback();
                                text.push_str(&self.parse_text(tokens).text);
                                return trim_space_tab(&text).to_owned();
                            }
                            _ => {}
                        }
                    }
                    tokens.rollback();
                    text.push_str(&self.parse_text(tokens).text);
                    return trim_space_tab(&text).to_owned();
                }
                break;
            }
            if !savepoint {
                tokens.push_save_point();
                savepoint = true;
            } else if !tmp_text.is_empty() {
                tokens.drop_save_point();
                tokens.push_save_point();
            }
            tokens.push_save_point();
            tokens.next();
            // if we're at EOL, check what's next
            // if next is a PHPDoc tag, EOL, or end of PHPDoc, stop
            if tokens.is_current_token_type(&[
                TokenKind::PhpdocTag,
                TokenKind::DoctrineTag,
                TokenKind::ClosePhpdoc,
                TokenKind::End,
            ]) {
                tokens.rollback();
                break;
            }
            // otherwise if the next is text, continue building the description string
            tokens.drop_save_point();
            text.push_str(tokens.get_detected_newline().unwrap_or("\n"));
        }
        if savepoint {
            tokens.rollback();
            text = rtrim_chars(&text, tokens.get_detected_newline().unwrap_or("\n")).to_owned();
        }
        trim_space_tab(&text).to_owned()
    }

    /// `parseTag($tokens)`: the tag at the current token and its value.
    pub fn parse_tag(&self, tokens: &mut TokenIterator) -> PhpDocTagNode {
        let tag = tokens.current_token_value().to_owned();
        tokens.next();
        let value = self.parse_tag_value(tokens, &tag);
        PhpDocTagNode::new(tag, value)
    }

    /// `parseTagValue($tokens, $tag)`: the value of the tag `tag`; an
    /// `InvalidTagValueNode` when it does not parse.
    pub fn parse_tag_value(&self, tokens: &mut TokenIterator, tag: &str) -> PhpDocTagValueNode {
        let start = start_of(tokens);
        tokens.push_save_point();
        let tag_value = match self.parse_known_tag_value(tokens, tag) {
            Ok(value) => {
                tokens.drop_save_point();
                value
            }
            Err(e) => {
                tokens.rollback();
                PhpDocTagValueNode::Invalid(InvalidTagValueNode::new(
                    self.parse_text(tokens).text,
                    e,
                ))
            }
        };
        self.enrich(tokens, tag_value, start)
    }

    /// The `switch ($tag)` of `parseTagValue()`.
    #[expect(clippy::too_many_lines, reason = "upstream's tag switch")]
    fn parse_known_tag_value(
        &self,
        tokens: &mut TokenIterator,
        tag: &str,
    ) -> Result<PhpDocTagValueNode> {
        use PhpDocTagValueNode as V;
        Ok(match tag {
            "@param" | "@phpstan-param" | "@psalm-param" | "@phan-param" => {
                self.parse_param_tag_value(tokens)?
            }
            "@param-immediately-invoked-callable"
            | "@phpstan-param-immediately-invoked-callable" => {
                let (name, description) = self.parse_parameter_and_description(tokens)?;
                V::ParamImmediatelyInvokedCallable(
                    ParamImmediatelyInvokedCallableTagValueNode::new(name, description),
                )
            }
            "@param-later-invoked-callable" | "@phpstan-param-later-invoked-callable" => {
                let (name, description) = self.parse_parameter_and_description(tokens)?;
                V::ParamLaterInvokedCallable(ParamLaterInvokedCallableTagValueNode::new(
                    name,
                    description,
                ))
            }
            "@param-closure-this" | "@phpstan-param-closure-this" => {
                let (r#type, name, description) =
                    self.parse_type_parameter_and_description(tokens)?;
                V::ParamClosureThis(ParamClosureThisTagValueNode::new(r#type, name, description))
            }
            "@pure-unless-callable-is-impure" | "@phpstan-pure-unless-callable-is-impure" => {
                let (name, description) = self.parse_parameter_and_description(tokens)?;
                V::PureUnlessCallableIsImpure(PureUnlessCallableIsImpureTagValueNode::new(
                    name,
                    description,
                ))
            }
            "@pure-unless-parameter-passed" | "@phpstan-pure-unless-parameter-passed" => {
                let (name, description) = self.parse_parameter_and_description(tokens)?;
                V::PureUnlessParameterIsPassed(PureUnlessParameterIsPassedTagValueNode::new(
                    name,
                    description,
                ))
            }
            "@var" | "@phpstan-var" | "@psalm-var" | "@phan-var" => {
                let r#type = self.type_parser.parse(tokens)?;
                let variable_name = Self::parse_optional_variable_name(tokens);
                let description =
                    self.parse_optional_description(tokens, variable_name.is_empty())?;
                V::Var(VarTagValueNode::new(r#type, variable_name, description))
            }
            "@return" | "@phpstan-return" | "@psalm-return" | "@phan-return"
            | "@phan-real-return" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::Return(ReturnTagValueNode::new(r#type, description))
            }
            "@throws" | "@phpstan-throws" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::Throws(ThrowsTagValueNode::new(r#type, description))
            }
            "@mixin" | "@phan-mixin" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::Mixin(MixinTagValueNode::new(r#type, description))
            }
            "@psalm-require-extends" | "@phpstan-require-extends" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::RequireExtends(RequireExtendsTagValueNode::new(r#type, description))
            }
            "@psalm-require-implements" | "@phpstan-require-implements" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::RequireImplements(RequireImplementsTagValueNode::new(r#type, description))
            }
            "@psalm-inheritors" | "@phpstan-sealed" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::Sealed(SealedTagValueNode::new(r#type, description))
            }
            "@deprecated" => V::Deprecated(DeprecatedTagValueNode::new(
                self.parse_optional_description(tokens, false)?,
            )),
            "@property"
            | "@property-read"
            | "@property-write"
            | "@phpstan-property"
            | "@phpstan-property-read"
            | "@phpstan-property-write"
            | "@psalm-property"
            | "@psalm-property-read"
            | "@psalm-property-write"
            | "@phan-property"
            | "@phan-property-read"
            | "@phan-property-write" => {
                let (r#type, name, description) =
                    self.parse_type_parameter_and_description(tokens)?;
                V::Property(PropertyTagValueNode::new(r#type, name, description))
            }
            "@method" | "@phpstan-method" | "@psalm-method" | "@phan-method" => {
                V::Method(self.parse_method_tag_value(tokens)?)
            }
            "@template"
            | "@phpstan-template"
            | "@psalm-template"
            | "@phan-template"
            | "@template-covariant"
            | "@phpstan-template-covariant"
            | "@psalm-template-covariant"
            | "@template-contravariant"
            | "@phpstan-template-contravariant"
            | "@psalm-template-contravariant" => {
                let mut description =
                    |tokens: &mut TokenIterator| self.parse_optional_description(tokens, true);
                V::Template(
                    self.type_parser
                        .parse_template_tag_value(tokens, Some(&mut description))?,
                )
            }
            "@extends" | "@phpstan-extends" | "@phan-extends" | "@phan-inherits"
            | "@template-extends" => self.parse_extends_tag_value("@extends", tokens)?,
            "@implements" | "@phpstan-implements" | "@template-implements" => {
                self.parse_extends_tag_value("@implements", tokens)?
            }
            "@use" | "@phpstan-use" | "@template-use" => {
                self.parse_extends_tag_value("@use", tokens)?
            }
            "@phpstan-type" | "@psalm-type" | "@phan-type" => {
                V::TypeAlias(self.parse_type_alias_tag_value(tokens)?)
            }
            "@phpstan-import-type" | "@psalm-import-type" => {
                V::TypeAliasImport(self.parse_type_alias_import_tag_value(tokens)?)
            }
            "@phpstan-assert"
            | "@phpstan-assert-if-true"
            | "@phpstan-assert-if-false"
            | "@psalm-assert"
            | "@psalm-assert-if-true"
            | "@psalm-assert-if-false"
            | "@phan-assert"
            | "@phan-assert-if-true"
            | "@phan-assert-if-false" => self.parse_assert_tag_value(tokens)?,
            "@phpstan-this-out" | "@phpstan-self-out" | "@psalm-this-out" | "@psalm-self-out" => {
                let (r#type, description) = self.parse_type_and_description(tokens)?;
                V::SelfOut(SelfOutTagValueNode::new(r#type, description))
            }
            "@param-out" | "@phpstan-param-out" | "@psalm-param-out" => {
                let (r#type, name, description) =
                    self.parse_type_parameter_and_description(tokens)?;
                V::ParamOut(ParamOutTagValueNode::new(r#type, name, description))
            }
            _ => {
                if tokens.is_current_token_type(&[TokenKind::OpenParentheses]) {
                    self.parse_doctrine_tag_value(tokens, tag)?
                } else {
                    V::Generic(GenericTagValueNode::new(
                        self.parse_optional_description_after_doctrine_tag(tokens),
                    ))
                }
            }
        })
    }

    /// A type, then a description that must not start right after it.
    fn parse_type_and_description(&self, tokens: &mut TokenIterator) -> Result<(TypeNode, String)> {
        let r#type = self.type_parser.parse(tokens)?;
        let description = self.parse_optional_description(tokens, true)?;
        Ok((r#type, description))
    }

    /// A required variable name, then a description.
    fn parse_parameter_and_description(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<(String, String)> {
        let parameter_name = Self::parse_required_variable_name(tokens)?;
        let description = self.parse_optional_description(tokens, false)?;
        Ok((parameter_name, description))
    }

    /// A type, a required variable name, then a description.
    fn parse_type_parameter_and_description(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<(TypeNode, String, String)> {
        let r#type = self.type_parser.parse(tokens)?;
        let parameter_name = Self::parse_required_variable_name(tokens)?;
        let description = self.parse_optional_description(tokens, false)?;
        Ok((r#type, parameter_name, description))
    }

    fn parse_doctrine_tag_value(
        &self,
        tokens: &mut TokenIterator,
        tag: &str,
    ) -> Result<PhpDocTagValueNode> {
        let start = start_of(tokens);
        let arguments = self.parse_doctrine_arguments(tokens, false)?;
        let annotation = self.enrich(tokens, DoctrineAnnotation::new(tag, arguments), start);
        Ok(PhpDocTagValueNode::Doctrine(DoctrineTagValueNode::new(
            annotation,
            self.parse_optional_description_after_doctrine_tag(tokens),
        )))
    }

    fn parse_doctrine_arguments(
        &self,
        tokens: &mut TokenIterator,
        deep: bool,
    ) -> Result<Vec<DoctrineArgument>> {
        if !tokens.is_current_token_type(&[TokenKind::OpenParentheses]) {
            return Ok(Vec::new());
        }
        if !deep {
            tokens.add_end_of_line_to_skipped_tokens();
        }
        let arguments = (|| -> Result<Vec<DoctrineArgument>> {
            let mut arguments = Vec::new();
            tokens.consume_token_type(TokenKind::OpenParentheses)?;
            loop {
                if tokens.is_current_token_type(&[TokenKind::CloseParentheses]) {
                    break;
                }
                arguments.push(self.parse_doctrine_argument(tokens)?);
                if !tokens.try_consume_token_type(TokenKind::Comma) {
                    break;
                }
            }
            Ok(arguments)
        })();
        // upstream's `finally`
        if !deep {
            tokens.remove_end_of_line_from_skipped_tokens();
        }
        let arguments = arguments?;
        tokens.consume_token_type(TokenKind::CloseParentheses)?;
        Ok(arguments)
    }

    fn parse_doctrine_argument(&self, tokens: &mut TokenIterator) -> Result<DoctrineArgument> {
        // a quoted key, e.g. "key"="value", is not valid Doctrine syntax, but is accepted as the key
        let start = start_of(tokens);
        if !tokens.is_current_token_type(&[
            TokenKind::Identifier,
            TokenKind::DoubleQuotedString,
            TokenKind::DoctrineAnnotationString,
        ]) {
            let value = self.parse_doctrine_argument_value(tokens)?;
            return Ok(self.enrich(tokens, DoctrineArgument::new(None, value), start));
        }
        tokens.push_save_point();
        let attempt = (|| -> Result<DoctrineArgument> {
            let is_identifier = tokens.is_current_token_type(&[TokenKind::Identifier]);
            let mut current_value = tokens.current_token_value().to_owned();
            tokens.next();
            if !is_identifier {
                current_value =
                    ConstExprParser::parse_doctrine_string(&current_value, tokens).value;
            }
            let key = self.enrich(tokens, IdentifierTypeNode::new(current_value), start);
            tokens.consume_token_type(TokenKind::Equal)?;
            let value = self.parse_doctrine_argument_value(tokens)?;
            Ok(DoctrineArgument::new(Some(key), value))
        })();
        if let Ok(argument) = attempt {
            tokens.drop_save_point();
            return Ok(self.enrich(tokens, argument, start));
        }
        tokens.rollback();
        let value = self.parse_doctrine_argument_value(tokens)?;
        Ok(self.enrich(tokens, DoctrineArgument::new(None, value), start))
    }

    fn parse_doctrine_argument_value(&self, tokens: &mut TokenIterator) -> Result<DoctrineValue> {
        with_room(|| self.parse_doctrine_value(tokens))
    }

    fn parse_doctrine_value(&self, tokens: &mut TokenIterator) -> Result<DoctrineValue> {
        let start = start_of(tokens);
        if tokens.is_current_token_type(&[TokenKind::PhpdocTag, TokenKind::DoctrineTag]) {
            let name = tokens.current_token_value().to_owned();
            tokens.next();
            let arguments = self.parse_doctrine_arguments(tokens, true)?;
            return Ok(DoctrineValue::Annotation(self.enrich(
                tokens,
                DoctrineAnnotation::new(name, arguments),
                start,
            )));
        }
        if tokens.try_consume_token_type(TokenKind::OpenCurlyBracket) {
            let mut items = Vec::new();
            loop {
                if tokens.is_current_token_type(&[TokenKind::CloseCurlyBracket]) {
                    break;
                }
                items.push(self.parse_doctrine_array_item(tokens)?);
                if !tokens.try_consume_token_type(TokenKind::Comma) {
                    break;
                }
            }
            tokens.consume_token_type(TokenKind::CloseCurlyBracket)?;
            return Ok(DoctrineValue::Array(self.enrich(
                tokens,
                DoctrineArray::new(items),
                start,
            )));
        }
        let current_token_value = tokens.current_token_value().to_owned();
        tokens.push_save_point(); // because of ConstFetchNode
        if tokens.try_consume_token_type(TokenKind::Identifier) {
            let identifier =
                self.enrich(tokens, IdentifierTypeNode::new(current_token_value), start);
            if !tokens.is_current_token_type(&[TokenKind::DoubleColon]) {
                tokens.drop_save_point();
                return Ok(DoctrineValue::Identifier(identifier));
            }
            tokens.rollback(); // because of ConstFetchNode
        } else {
            tokens.drop_save_point(); // because of ConstFetchNode
        }
        let current_token_value = tokens.current_token_value().to_owned();
        let current_token_type = tokens.current_token_type();
        let current_token_offset = tokens.current_token_offset();
        let current_token_line = tokens.current_token_line();
        let const_expr = self.doctrine_constant_expr_parser.parse(tokens)?;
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
        Ok(DoctrineValue::ConstExpr(const_expr))
    }

    fn parse_doctrine_array_item(&self, tokens: &mut TokenIterator) -> Result<DoctrineArrayItem> {
        let start = start_of(tokens);
        tokens.push_save_point();
        let attempt = (|| -> Result<DoctrineArrayItem> {
            let key = self.parse_doctrine_array_key(tokens)?;
            if !tokens.try_consume_token_type(TokenKind::Equal)
                && !tokens.try_consume_token_type(TokenKind::Colon)
            {
                tokens.consume_token_type(TokenKind::Equal)?; // will throw exception
            }
            let value = self.parse_doctrine_argument_value(tokens)?;
            Ok(DoctrineArrayItem::new(Some(key), value))
        })();
        if let Ok(item) = attempt {
            tokens.drop_save_point();
            return Ok(self.enrich(tokens, item, start));
        }
        tokens.rollback();
        let value = self.parse_doctrine_argument_value(tokens)?;
        Ok(self.enrich(tokens, DoctrineArrayItem::new(None, value), start))
    }

    fn parse_doctrine_array_key(&self, tokens: &mut TokenIterator) -> Result<DoctrineArrayKey> {
        let start = start_of(tokens);
        let key = if tokens.is_current_token_type(&[TokenKind::Integer]) {
            let key = ConstExprIntegerNode::new(normalize_to_decimal(tokens.current_token_value()));
            tokens.next();
            ConstExprNode::Integer(key)
        } else if tokens.is_current_token_type(&[TokenKind::DoctrineAnnotationString]) {
            let value = tokens.current_token_value().to_owned();
            let key = ConstExprParser::parse_doctrine_string(&value, tokens);
            tokens.next();
            ConstExprNode::DoctrineString(key)
        } else if tokens.is_current_token_type(&[TokenKind::SingleQuotedString]) {
            let key = ConstExprStringNode::new(
                unescape_string(tokens.current_token_value()),
                QuoteType::SingleQuoted,
            );
            tokens.next();
            ConstExprNode::String(key)
        } else if tokens.is_current_token_type(&[TokenKind::DoubleQuotedString]) {
            let value = tokens.current_token_value().to_owned();
            tokens.next();
            ConstExprNode::DoctrineString(ConstExprParser::parse_doctrine_string(&value, tokens))
        } else {
            let current_token_value = tokens.current_token_value().to_owned();
            tokens.push_save_point(); // because of ConstFetchNode
            if !tokens.try_consume_token_type(TokenKind::Identifier) {
                tokens.drop_save_point();
                return Err(tokens.error_without_value(TokenKind::Identifier));
            }
            if !tokens.is_current_token_type(&[TokenKind::DoubleColon]) {
                tokens.drop_save_point();
                return Ok(DoctrineArrayKey::Identifier(self.enrich(
                    tokens,
                    IdentifierTypeNode::new(current_token_value),
                    start,
                )));
            }
            tokens.rollback();
            let const_expr = self.doctrine_constant_expr_parser.parse(tokens)?;
            if !matches!(const_expr, ConstExprNode::ConstFetch(_)) {
                return Err(tokens.error_without_value(TokenKind::Identifier));
            }
            return Ok(DoctrineArrayKey::ConstExpr(const_expr));
        };
        Ok(DoctrineArrayKey::ConstExpr(self.enrich(tokens, key, start)))
    }

    fn parse_param_tag_value(&self, tokens: &mut TokenIterator) -> Result<PhpDocTagValueNode> {
        let r#type = if tokens.is_current_token_type(&[
            TokenKind::Reference,
            TokenKind::Variadic,
            TokenKind::Variable,
        ]) {
            None
        } else {
            Some(self.type_parser.parse(tokens)?)
        };
        let is_reference = tokens.try_consume_token_type(TokenKind::Reference);
        let is_variadic = tokens.try_consume_token_type(TokenKind::Variadic);
        let parameter_name = Self::parse_required_variable_name(tokens)?;
        let description = self.parse_optional_description(tokens, false)?;
        Ok(match r#type {
            Some(r#type) => PhpDocTagValueNode::Param(ParamTagValueNode::new(
                r#type,
                is_variadic,
                parameter_name,
                description,
                is_reference,
            )),
            None => PhpDocTagValueNode::TypelessParam(TypelessParamTagValueNode::new(
                is_variadic,
                parameter_name,
                description,
                is_reference,
            )),
        })
    }

    fn parse_method_tag_value(&self, tokens: &mut TokenIterator) -> Result<MethodTagValueNode> {
        let static_keyword_or_return_type_or_method_name = self.type_parser.parse(tokens)?;
        let mut is_static = matches!(
            &static_keyword_or_return_type_or_method_name,
            TypeNode::Identifier(identifier) if identifier.name == "static"
        );
        let return_type_or_method_name = if is_static {
            self.type_parser.parse(tokens)?
        } else {
            static_keyword_or_return_type_or_method_name.clone()
        };
        let return_type;
        let method_name;
        if tokens.is_current_token_type(&[TokenKind::Identifier]) {
            return_type = Some(return_type_or_method_name);
            method_name = tokens.current_token_value().to_owned();
            tokens.next();
        } else if let TypeNode::Identifier(identifier) = &return_type_or_method_name {
            return_type = is_static.then_some(static_keyword_or_return_type_or_method_name);
            method_name = identifier.name.clone();
            is_static = false;
        } else {
            return Err(tokens.error_without_value(TokenKind::Identifier)); // will throw exception
        }

        let mut template_types = Vec::new();
        if tokens.try_consume_token_type(TokenKind::OpenAngleBracket) {
            loop {
                let start = start_of(tokens);
                let template = self.type_parser.parse_template_tag_value(tokens, None)?;
                template_types.push(self.enrich(tokens, template, start));
                if !tokens.try_consume_token_type(TokenKind::Comma) {
                    break;
                }
            }
            tokens.consume_token_type(TokenKind::CloseAngleBracket)?;
        }

        let mut parameters = Vec::new();
        tokens.consume_token_type(TokenKind::OpenParentheses)?;
        if !tokens.is_current_token_type(&[TokenKind::CloseParentheses]) {
            parameters.push(self.parse_method_tag_value_parameter(tokens)?);
            while tokens.try_consume_token_type(TokenKind::Comma) {
                parameters.push(self.parse_method_tag_value_parameter(tokens)?);
            }
        }
        tokens.consume_token_type(TokenKind::CloseParentheses)?;

        let description = self.parse_optional_description(tokens, false)?;
        Ok(MethodTagValueNode::new(
            is_static,
            return_type,
            method_name,
            parameters,
            description,
            template_types,
        ))
    }

    fn parse_method_tag_value_parameter(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<MethodTagValueParameterNode> {
        let start = start_of(tokens);
        let parameter_type = match tokens.current_token_type() {
            TokenKind::Identifier | TokenKind::OpenParentheses | TokenKind::Nullable => {
                Some(self.type_parser.parse(tokens)?)
            }
            _ => None,
        };
        let is_reference = tokens.try_consume_token_type(TokenKind::Reference);
        let is_variadic = tokens.try_consume_token_type(TokenKind::Variadic);
        let parameter_name = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Variable)?;
        let default_value = if tokens.try_consume_token_type(TokenKind::Equal) {
            Some(self.constant_expr_parser.parse(tokens)?)
        } else {
            None
        };
        Ok(self.enrich(
            tokens,
            MethodTagValueParameterNode::new(
                parameter_type,
                is_reference,
                is_variadic,
                parameter_name,
                default_value,
            ),
            start,
        ))
    }

    fn parse_extends_tag_value(
        &self,
        tag_name: &str,
        tokens: &mut TokenIterator,
    ) -> Result<PhpDocTagValueNode> {
        let start = start_of(tokens);
        let base_type = IdentifierTypeNode::new(tokens.current_token_value());
        tokens.consume_token_type(TokenKind::Identifier)?;
        let base_type =
            self.type_parser
                .enrich_with_attributes(tokens, TypeNode::Identifier(base_type), start);
        let r#type = self.type_parser.parse_generic(tokens, base_type)?;
        let description = self.parse_optional_description(tokens, true)?;
        Ok(match tag_name {
            "@extends" => {
                PhpDocTagValueNode::Extends(ExtendsTagValueNode::new(r#type, description))
            }
            "@implements" => {
                PhpDocTagValueNode::Implements(ImplementsTagValueNode::new(r#type, description))
            }
            // "@use"; upstream throws ShouldNotHappenException for any other
            _ => PhpDocTagValueNode::Uses(UsesTagValueNode::new(r#type, description)),
        })
    }

    fn parse_type_alias_tag_value(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<TypeAliasTagValueNode> {
        let alias = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Identifier)?;
        let template_types = if tokens.is_current_token_type(&[TokenKind::OpenAngleBracket]) {
            self.type_parser.parse_template_types(tokens)?
        } else {
            Vec::new()
        };
        // support phan-type/psalm-type syntax
        tokens.try_consume_token_type(TokenKind::Equal);
        let start = start_of(tokens);
        let attempt = (|| -> Result<TypeNode> {
            let r#type = self.type_parser.parse(tokens)?;
            if !tokens.is_current_token_type(&[TokenKind::ClosePhpdoc])
                && !tokens.is_current_token_type(&[TokenKind::PhpdocEol])
            {
                return Err(tokens.error_without_value(TokenKind::PhpdocEol));
            }
            Ok(r#type)
        })();
        match attempt {
            Ok(r#type) => Ok(TypeAliasTagValueNode::new(alias, r#type, template_types)),
            Err(e) => {
                let _ = self.parse_text(tokens);
                let invalid =
                    self.enrich(tokens, TypeNode::Invalid(InvalidTypeNode::new(e)), start);
                Ok(TypeAliasTagValueNode::new(alias, invalid, template_types))
            }
        }
    }

    fn parse_type_alias_import_tag_value(
        &self,
        tokens: &mut TokenIterator,
    ) -> Result<TypeAliasImportTagValueNode> {
        let imported_alias = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Identifier)?;
        tokens.consume_token_value(TokenKind::Identifier, "from")?;
        let identifier_start = start_of(tokens);
        let imported_from = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Identifier)?;
        let imported_from_type = self.enrich(
            tokens,
            TypeNode::identifier(imported_from),
            identifier_start,
        );
        let mut imported_as = None;
        if tokens.try_consume_token_value("as") {
            imported_as = Some(tokens.current_token_value().to_owned());
            tokens.consume_token_type(TokenKind::Identifier)?;
        }
        Ok(TypeAliasImportTagValueNode::new(
            imported_alias,
            imported_from_type,
            imported_as,
        ))
    }

    fn parse_assert_tag_value(&self, tokens: &mut TokenIterator) -> Result<PhpDocTagValueNode> {
        let is_negated = tokens.try_consume_token_type(TokenKind::Negated);
        let is_equality = tokens.try_consume_token_type(TokenKind::Equal);
        let r#type = self.type_parser.parse(tokens)?;
        let (parameter, member) = Self::parse_assert_parameter(tokens)?;
        let description = self.parse_optional_description(tokens, false)?;
        Ok(match member {
            Some(AssertMember::Method(method)) => {
                PhpDocTagValueNode::AssertMethod(AssertTagMethodValueNode::new(
                    r#type,
                    parameter,
                    method,
                    is_negated,
                    description,
                    is_equality,
                ))
            }
            Some(AssertMember::Property(property)) => {
                PhpDocTagValueNode::AssertProperty(AssertTagPropertyValueNode::new(
                    r#type,
                    parameter,
                    property,
                    is_negated,
                    description,
                    is_equality,
                ))
            }
            None => PhpDocTagValueNode::Assert(AssertTagValueNode::new(
                r#type,
                parameter,
                is_negated,
                description,
                is_equality,
            )),
        })
    }

    fn parse_assert_parameter(
        tokens: &mut TokenIterator,
    ) -> Result<(String, Option<AssertMember>)> {
        let parameter;
        if tokens.is_current_token_type(&[TokenKind::ThisVariable]) {
            parameter = "$this".to_owned();
            tokens.next();
        } else {
            parameter = tokens.current_token_value().to_owned();
            tokens.consume_token_type(TokenKind::Variable)?;
        }
        if tokens.is_current_token_type(&[TokenKind::Arrow]) {
            tokens.consume_token_type(TokenKind::Arrow)?;
            let property_or_method = tokens.current_token_value().to_owned();
            tokens.consume_token_type(TokenKind::Identifier)?;
            if tokens.try_consume_token_type(TokenKind::OpenParentheses) {
                tokens.consume_token_type(TokenKind::CloseParentheses)?;
                return Ok((parameter, Some(AssertMember::Method(property_or_method))));
            }
            return Ok((parameter, Some(AssertMember::Property(property_or_method))));
        }
        Ok((parameter, None))
    }

    fn parse_optional_variable_name(tokens: &mut TokenIterator) -> String {
        if tokens.is_current_token_type(&[TokenKind::Variable]) {
            let name = tokens.current_token_value().to_owned();
            tokens.next();
            name
        } else if tokens.is_current_token_type(&[TokenKind::ThisVariable]) {
            tokens.next();
            "$this".to_owned()
        } else {
            String::new()
        }
    }

    fn parse_required_variable_name(tokens: &mut TokenIterator) -> Result<String> {
        let parameter_name = tokens.current_token_value().to_owned();
        tokens.consume_token_type(TokenKind::Variable)?;
        Ok(parameter_name)
    }

    /// `parseOptionalDescription()`: `limit_start_token` is true when the
    /// description follows a parsed type right away.
    fn parse_optional_description(
        &self,
        tokens: &mut TokenIterator,
        limit_start_token: bool,
    ) -> Result<String> {
        if limit_start_token {
            for disallowed_start_token in DISALLOWED_DESCRIPTION_START_TOKENS {
                if !tokens.is_current_token_type(&[disallowed_start_token]) {
                    continue;
                }
                tokens.consume_token_type(TokenKind::Other)?; // will throw exception
            }
            if !tokens.is_current_token_type(&[
                TokenKind::PhpdocEol,
                TokenKind::ClosePhpdoc,
                TokenKind::End,
            ]) && !tokens.is_preceded_by_horizontal_whitespace()
            {
                tokens.consume_token_type(TokenKind::HorizontalWs)?; // will throw exception
            }
        }
        Ok(self.parse_text(tokens).text)
    }
}

/// What `parseAssertParameter()` read after the parameter.
enum AssertMember {
    Method(String),
    Property(String),
}
