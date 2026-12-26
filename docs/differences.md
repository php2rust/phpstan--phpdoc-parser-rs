# Differences from PHP

This is the complete list of the known differences between
`php2rs-phpstan-phpdoc-parser` and `phpstan/phpdoc-parser` 2.6.1. Each one has its
reason, and the test that fixes the behaviour of the port. "Types" in the last column
means that the compiler enforces it.

Review: tests and source compared with the PHP source on 2026-12-26
(`parity/ported-test-audit.tsv`). Approved by the owner on 2026-12-26.

| No. | In PHP | In this port | Reason | Test |
|---|---|---|---|---|
| 1 | The lexer accepts any bytes. | It accepts `&str`: a PHPDoc that is not UTF-8 must be converted first. | Token values are Rust strings. | Types; `type_parser_test.rs` (row 125 of the provider is skipped), `grammar_sync_test.rs` |
| 2 | A node is an object. Two variables can share one node, and `===` compares the identity. | A node is a value. A copy is independent, and equality compares the content. | Rust ownership. | `cloning_visitor_test.rs::testVisitor` |
| 3 | A program can write its own node classes and put them in the tree. | `TypeNode`, `ConstExprNode`, `PhpDocTagValueNode` and the other node types are enums with one variant for each class of the package. | Rust has no open class hierarchy. | Types |
| 4 | An attribute has any value. | An attribute is an integer, a string, a list of comments or a node. | The parsers and the printer use only these. | `attributes_test.rs::testSetAttribute` |
| 5 | `NodeTraverser` throws a `LogicException` for a nested array of nodes. | A nested array cannot be written. | `Vec<AnyNode>` holds only nodes. | Types |
| 6 | `NodeTraverser`, `Printer::printFormatPreserving()` and the parsers throw exceptions. | They return `Err` with the same message. | Rust has no exceptions. | `node_traverser_test.rs::testInvalidReturn`, `type_parser_test.rs::testParse` |
| 7 | `TokenIterator::getContentBetween()` throws a `LogicException` for a wrong range. | `get_content_between()` returns `None`. | The only cause is a wrong argument, and the exception has no other information. | `token_iterator_test.rs::testCurrentTokenOffset` |
| 8 | `var_export()` writes a node as PHP code, and `__set_state()` reads it. | There is no such function. | It is a feature of PHP code. | None |
| 9 | PHP reads types that are nested as deeply as `memory_limit` permits. | The parser, the traverser and the printer do the same. But Rust frees, clones and compares a nested type with recursion on the stack of the thread, so a type of some thousand levels can stop the process there. | Rust's generated code for these operations is recursive. | `deep_nesting.rs` (20,000 parentheses, and 1,000 nested types) |
