//! Port of `FuzzyTest`. Upstream writes its corpus on every run with
//! `tools/phplrt/fuzz.php`; here it is recorded from that tool with a fixed
//! seed (`tests/data/grammars.json`, section `fuzzy`), with what PHP prints
//! for each input, which the tests also compare.
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Parser/FuzzyTest.php

use std::fmt::Display;

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::AnyNodeRef;
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TokenKind};
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, ParserException, PhpDocParser, TokenIterator, TypeParser,
};
use php2rs_phpstan_phpdoc_parser::printer::Printer;
use serde_json::Value;

use crate::common::GRAMMARS;

/// `FuzzyTest::INPUTS`.
const INPUTS: usize = 2000;

fn const_expr_parser() -> ConstExprParser {
    ConstExprParser::new(ParserConfig::default())
}

fn type_parser() -> TypeParser {
    TypeParser::new(ParserConfig::default(), const_expr_parser())
}

/// `FuzzyTest::assertReadInFull()` over a whole corpus.
fn assert_read_in_full<N: Display>(
    corpus: &str,
    parse: impl Fn(&mut TokenIterator) -> Result<N, ParserException>,
    round_trips: bool,
) where
    for<'a> &'a N: Into<AnyNodeRef<'a>>,
{
    let lexer = Lexer::new(ParserConfig::default());
    let read = |input: &str| {
        let mut tokens = TokenIterator::new(lexer.tokenize(input), 0);
        let node = parse(&mut tokens).map_err(|e| format!("failed to parse {input:?}: {e}"))?;
        if tokens.current_token_type() == TokenKind::End {
            Ok(node)
        } else {
            Err(format!("did not read all of {input:?}"))
        }
    };
    let check = |row: &Value| -> Result<(), String> {
        let text = |i: usize| row[i].as_str().expect("a UTF-8 string");
        let input = text(0);
        let node = read(input)?;
        let printed = Printer::new().print(&node);
        if printed != text(1) {
            return Err(format!(
                "{input:?} printed as {printed:?}, in PHP as {:?}",
                text(1)
            ));
        }
        let string = node.to_string();
        if string != text(2) {
            return Err(format!(
                "{input:?} is the string {string:?}, in PHP {:?}",
                text(2)
            ));
        }
        if round_trips && read(&printed)?.to_string() != string {
            return Err(format!(
                "printing and reading back changed the input {input:?}"
            ));
        }
        Ok(())
    };
    let rows = GRAMMARS["fuzzy"][corpus].as_array().expect("a corpus");
    assert_eq!(INPUTS, rows.len());
    let failures: Vec<String> = rows.iter().filter_map(|row| check(row).err()).collect();
    assert!(
        failures.is_empty(),
        "{} failures\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn testTypeParser() {
    let parser = type_parser();
    assert_read_in_full("type", |tokens| parser.parse(tokens), true);
}

#[test]
fn testConstExprParser() {
    let parser = const_expr_parser();
    assert_read_in_full("const_expr", |tokens| parser.parse(tokens), true);
}

#[test]
fn testPhpDocParser() {
    let parser = PhpDocParser::new(ParserConfig::default(), type_parser(), const_expr_parser());
    // As upstream: a whole PHPDoc is not asked to survive being printed.
    assert_read_in_full("php_doc", |tokens| parser.parse(tokens), false);
}
