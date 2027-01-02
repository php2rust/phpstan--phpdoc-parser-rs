//! An unofficial Rust port of
//! [phpstan/phpdoc-parser](https://github.com/phpstan/phpdoc-parser) 2.6.1: a
//! lexer and parsers for PHPDoc comments and PHPDoc types, their syntax tree and
//! a printer.
//!
//! ```
//! use php2rs_phpstan_phpdoc_parser::ParserConfig;
//! use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
//! use php2rs_phpstan_phpdoc_parser::parser::{
//!     ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
//! };
//!
//! let config = ParserConfig::default();
//! let constants = ConstExprParser::new(config);
//! let types = TypeParser::new(config, constants.clone());
//! let parser = PhpDocParser::new(config, types, constants);
//!
//! let tokens = Lexer::new(config).tokenize("/** @param array<int, string> $names */");
//! let comment = parser.parse(&mut TokenIterator::new(tokens, 0))?;
//!
//! let parameters = comment.get_param_tag_values("@param");
//! assert_eq!(parameters[0].parameter_name, "$names");
//! assert_eq!(parameters[0].r#type.to_string(), "array<int, string>");
//! # Ok::<(), php2rs_phpstan_phpdoc_parser::parser::ParserException>(())
//! ```
//!
//! The [list of differences from PHP][differences] is in the repository.
//!
//! [differences]: https://github.com/php2rust/phpstan--phpdoc-parser-rs/blob/main/docs/differences.md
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
