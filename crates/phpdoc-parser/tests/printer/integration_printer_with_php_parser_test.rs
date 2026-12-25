//! Port of `IntegrationPrinterWithPhpParserTest`. nikic/php-parser is not
//! ported: the doc comments it finds in each file, with their offsets, are
//! recorded (`tests/data/grammars.json`, section `integration`), and
//! [`reindent`] stands for its printer, which writes a changed comment at
//! the indentation of its node and leaves the other code as it is.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Printer/IntegrationPrinterWithPhpParserTest.php

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::node_visitor::CloningVisitor;
use php2rs_phpstan_phpdoc_parser::ast::php_doc::{
    ParamTagValueNode, PhpDocChildNode, PhpDocNode, PhpDocTagNode, PhpDocTagValueNode,
};
use php2rs_phpstan_phpdoc_parser::ast::types::TypeNode;
use php2rs_phpstan_phpdoc_parser::ast::{AnyNode, NodeTraverser, NodeVisitor, Visit};
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};
use php2rs_phpstan_phpdoc_parser::printer::Printer;

use crate::common::{GRAMMARS, rows};

/// The visitor of `dataPrint()`.
struct InsertParameter;

impl NodeVisitor for InsertParameter {
    fn enter_node(&mut self, node: &mut AnyNode) -> Visit {
        if let AnyNode::PhpDocNode(node) = node {
            node.children.push(PhpDocChildNode::Tag(PhpDocTagNode::new(
                "@param",
                PhpDocTagValueNode::Param(ParamTagValueNode::new(
                    TypeNode::identifier("Bar"),
                    false,
                    "$b".to_owned(),
                    String::new(),
                    false,
                )),
            )));
        }
        Visit::Keep
    }
}

/// The `enterNode()` of the php-parser visitor in `testPrint()`.
fn change(php_doc: &str) -> String {
    let config = ParserConfig::new(true, true, false);
    let const_expr_parser = ConstExprParser::new(config);
    let parser = PhpDocParser::new(
        config,
        TypeParser::new(config, const_expr_parser.clone()),
        const_expr_parser,
    );
    let mut tokens = TokenIterator::new(Lexer::new(config).tokenize(php_doc), 0);
    let node = parser.parse(&mut tokens).expect("a PHPDoc");
    let cloned = NodeTraverser::new(vec![&mut CloningVisitor])
        .traverse(vec![node.clone().into()])
        .expect("a clone");
    let changed = NodeTraverser::new(vec![&mut InsertParameter])
        .traverse(cloned)
        .expect("a changed clone")
        .remove(0);
    let changed = PhpDocNode::try_from(changed).expect("a PhpDocNode");
    Printer::new()
        .print_format_preserving(&changed, &node, &tokens)
        .expect("a printed PHPDoc")
}

/// `Comment::getReformattedText()` of a doc comment, printed at `indent`.
fn reindent(comment: &str, indent: &str) -> String {
    comment
        .lines()
        .enumerate()
        .map(|(i, line)| match i {
            0 => line.to_owned(),
            _ => format!("\n{indent} {}", line.trim_start()),
        })
        .collect()
}

#[test]
fn testPrint() {
    let files = rows(&GRAMMARS, "integration");
    assert_eq!(2, files.len());
    for file in files {
        let before = file["before"].as_str().expect("a file");
        let mut actual = String::new();
        let mut copied = 0;
        for comment in rows(file, "doc_comments") {
            let start = usize::try_from(comment[0].as_u64().expect("an offset")).expect("usize");
            let text = comment[1].as_str().expect("a comment");
            let line_start = before[..start].rfind('\n').map_or(0, |i| i + 1);
            actual.push_str(&before[copied..start]);
            actual.push_str(&reindent(&change(text), &before[line_start..start]));
            copied = start + text.len();
        }
        actual.push_str(&before[copied..]);
        assert_eq!(file["after"], actual.as_str(), "{}", file["name"]);
    }
}
