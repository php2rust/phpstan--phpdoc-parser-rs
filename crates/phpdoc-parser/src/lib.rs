//! Port of phpstan/phpdoc-parser: a lexer and parsers for PHPDoc comments
//! and the PHPDoc type grammar, and the AST they build.
//!
//! The PHP namespaces map to modules: `PHPStan\PhpDocParser\Lexer` is
//! [`lexer`], `...\Parser` is [`parser`], `...\Printer` is [`printer`],
//! `...\Ast` is [`ast`] and
//! `...\ParserConfig` is [`ParserConfig`].
//!
//! Upstream: none

pub mod ast;
pub mod lexer;
pub mod parser;
mod parser_config;
pub mod printer;
mod stack;

pub use parser_config::ParserConfig;
