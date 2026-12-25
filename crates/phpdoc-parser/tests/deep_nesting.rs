//! PHP reads types nested as deeply as its memory permits: the oracle
//! (8.4.27, `memory_limit=-1`) reads 100,000 parentheses. The port must not
//! overflow the stack of a thread, which stops the process.
//!
//! Upstream: none

use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::ast::types::TypeNode;
use php2rs_phpstan_phpdoc_parser::lexer::{Lexer, TokenKind};
use php2rs_phpstan_phpdoc_parser::parser::{ConstExprParser, TokenIterator, TypeParser};
use php2rs_phpstan_phpdoc_parser::printer::Printer;

fn parse(input: &str) -> TypeNode {
    let config = ParserConfig::default();
    let mut tokens = TokenIterator::new(Lexer::new(config).tokenize(input), 0);
    let node = TypeParser::new(config, ConstExprParser::new(config))
        .parse(&mut tokens)
        .unwrap();
    assert_eq!(TokenKind::End, tokens.current_token_type());
    node
}

#[test]
fn parentheses_are_read_at_any_depth() {
    let depth = 20_000;
    let input = format!("{}int{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!("int", parse(&input).to_string());
}

#[test]
fn nested_types_are_read_and_printed() {
    let depth = 1_000;
    let input = format!("{}int{}", "list<".repeat(depth), ">".repeat(depth));
    let node = parse(&input);
    assert_eq!(input, node.to_string());
    assert_eq!(input, Printer::new().print(&node));
}
