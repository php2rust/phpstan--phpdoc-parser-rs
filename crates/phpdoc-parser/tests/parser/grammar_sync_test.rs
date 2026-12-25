//! Port of `GrammarSyncTest`. The corpora and the grammars' verdicts are
//! recorded from upstream's `corpusOf()` and `tools/phplrt/recognize.php`
//! (`tests/data/grammars.json`, section `sync`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/GrammarSyncTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::{AnyNode, NodeTraverser, NodeVisitor, Visit};
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TokenKind};
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, ParserException, PhpDocParser, TokenIterator, TypeParser,
};

use crate::common::GRAMMARS;

/// `GrammarSyncTest::KNOWN_DISAGREEMENTS['phpdoc.pp3']`.
const KNOWN_PHP_DOC_DISAGREEMENTS: &[&str] =
    &["/**\n * @return Foo <strong>Important description\n */"];

fn const_expr_parser() -> ConstExprParser {
    ConstExprParser::new(ParserConfig::default())
}

fn type_parser() -> TypeParser {
    TypeParser::new(ParserConfig::default(), const_expr_parser())
}

/// The anonymous visitor of `isReadInFull()`.
#[derive(Default)]
struct FindInvalid {
    invalid: bool,
}

impl NodeVisitor for FindInvalid {
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        if matches!(
            node,
            AnyNode::InvalidTagValueNode(_) | AnyNode::InvalidTypeNode(_)
        ) {
            self.invalid = true;
        }
        Visit::Keep
    }
}

/// `GrammarSyncTest::isReadInFull()`.
fn is_read_in_full<N: Into<AnyNode>>(
    input: &str,
    parse: impl Fn(&mut TokenIterator) -> Result<N, ParserException>,
) -> bool {
    let lexer = Lexer::new(ParserConfig::default());
    let mut tokens = TokenIterator::new(lexer.tokenize(input), 0);
    let Ok(node) = parse(&mut tokens) else {
        return false;
    };
    if tokens.current_token_type() != TokenKind::End {
        return false;
    }
    let mut visitor = FindInvalid::default();
    NodeTraverser::new(vec![&mut visitor])
        .traverse(vec![node.into()])
        .expect("a traversal");
    !visitor.invalid
}

/// `GrammarSyncTest::assertGrammarAgrees()`. Returns how many inputs are not
/// UTF-8, which the lexer cannot be given.
fn assert_grammar_agrees<N: Into<AnyNode>>(
    corpus: &str,
    known: &[&str],
    parse: impl Fn(&mut TokenIterator) -> Result<N, ParserException>,
) -> usize {
    let mut not_utf8 = 0;
    let mut disagreements = Vec::new();
    for row in GRAMMARS["sync"][corpus].as_array().expect("a corpus") {
        let Some(input) = row[0].as_str() else {
            not_utf8 += 1;
            continue;
        };
        let verdict = row[1].as_bool().expect("a verdict");
        if is_read_in_full(input, &parse) != verdict {
            disagreements.push(input);
        }
    }
    // Exactly the known ones: an input that agrees again is a failure too.
    assert_eq!(known, disagreements);
    not_utf8
}

#[test]
fn testTypeGrammarReadsWhatTypeParserReads() {
    let parser = type_parser();
    let not_utf8 = assert_grammar_agrees("type", &[], |tokens| parser.parse(tokens));
    assert_eq!(1, not_utf8);
}

#[test]
fn testConstantExprGrammarReadsWhatConstExprParserReads() {
    let parser = const_expr_parser();
    let not_utf8 = assert_grammar_agrees("const_expr", &[], |tokens| parser.parse(tokens));
    assert_eq!(0, not_utf8);
}

#[test]
fn testPhpDocGrammarReadsWhatPhpDocParserReads() {
    let parser = PhpDocParser::new(ParserConfig::default(), type_parser(), const_expr_parser());
    let not_utf8 = assert_grammar_agrees("php_doc", KNOWN_PHP_DOC_DISAGREEMENTS, |tokens| {
        parser.parse(tokens)
    });
    assert_eq!(0, not_utf8);
}
