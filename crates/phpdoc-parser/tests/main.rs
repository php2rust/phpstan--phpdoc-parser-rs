//! The ported PHPUnit tests of phpstan/phpdoc-parser, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod ast;
mod common;
mod deep_nesting;
mod lexer;
mod parser;
mod printer;
