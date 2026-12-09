# phpstan-phpdoc-parser

A Rust port of [phpstan/phpdoc-parser](https://github.com/phpstan/phpdoc-parser)
2.6.1 (`parity/packages.tsv`). Library name: `phpdoc_parser`.

## Contract

What is ported and checked against PHP 8.4 (the upstream tests, and data
providers recorded with `scripts/record.sh type_parser` and
`scripts/record.sh php_doc_parser`):

| Upstream | Rust | Notes |
| --- | --- | --- |
| `Lexer\Lexer` | `lexer::{Lexer, Token, TokenKind}` | Same token patterns; a group per pattern stands in for `(*MARK)`. Input is `&str`, so a PHPDoc that is not UTF-8 cannot be lexed. |
| `ParserConfig` | `ParserConfig` | |
| `Parser\TokenIterator` | `parser::TokenIterator` | `getContentBetween()` returns `None` where PHP throws a `LogicException`. |
| `Parser\ParserException` | `parser::ParserException` | Same message. |
| `Parser\StringUnescaper`, `IntegerLiteralNormalizer` | `parser::{unescape_string, normalize_to_decimal}` | String values are bytes (`PhpString`). |
| `Parser\ConstExprParser` | `parser::ConstExprParser` | |
| `Parser\TypeParser` | `parser::TypeParser` | |
| `Ast\Node`, `NodeAttributes`, `Attribute`, `Comment` | `ast::{Node, Attributes, AttributeValue, Attribute, Comment}` | Attribute values are integers, strings or comment lists. |
| `Ast\ConstExpr\*` | `ast::const_expr` | `ConstExprNode` is an enum, one variant per class. |
| `Ast\Type\*` | `ast::types` | `TypeNode` is an enum, one variant per class; `__toString()` is `Display`. |
| `Parser\PhpDocParser` | `parser::PhpDocParser` | `parse()` returns `Err` where PHP throws a `ParserException` before the first tag. |
| `Ast\PhpDoc\*` | `ast::php_doc` | `PhpDocTagValueNode` is an enum, one variant per class; `PhpDocChildNode` is `Tag` or `Text`. `InvalidTagValueNode::exception()` stands for the magic `$exception` property. |
| `Ast\PhpDoc\Doctrine\*` | `ast::php_doc::doctrine` | Values and array keys are enums (`DoctrineValue`, `DoctrineArrayKey`). |

Not ported yet: `Printer`, `NodeTraverser` and the visitors. The reprint
through the `Printer` in `TypeParserTest::testParse` and the `Printer` tests
of `PhpDocToStringTest` come with the `Printer`.

Not applicable: the `var_export()` and `eval()` round trips of PHP objects;
`PhpDocParserTest::testDoctrine` (it checks doctrine/annotations).
