//! Port of the `PHPStan\PhpDocParser\Parser` namespace.
//!
//! Upstream: none

mod const_expr_parser;
mod integer_literal_normalizer;
mod parser_exception;
mod php_doc_parser;
mod string_unescaper;
mod token_iterator;
mod type_parser;

pub use const_expr_parser::ConstExprParser;
pub use integer_literal_normalizer::normalize_to_decimal;
pub use parser_exception::ParserException;
pub use php_doc_parser::PhpDocParser;
pub use string_unescaper::unescape_string;
pub use token_iterator::TokenIterator;
pub use type_parser::TypeParser;
