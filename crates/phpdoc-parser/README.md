<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# php2rs-phpstan-phpdoc-parser

An unofficial Rust port of
[phpstan/phpdoc-parser](https://github.com/phpstan/phpdoc-parser) 2.6.1: a
lexer and parsers for PHPDoc comments and PHPDoc types, their syntax tree and
a printer.

[Documentation](https://docs.rs/php2rs-phpstan-phpdoc-parser) ·
[Source](https://github.com/php2rust/phpstan--phpdoc-parser-rs/tree/main/crates/phpdoc-parser) ·
[Original PHP package](https://github.com/phpstan/phpdoc-parser)

```toml
[dependencies]
php2rs-phpstan-phpdoc-parser = "0.1.0"
```

```rust
use php2rs_phpstan_phpdoc_parser::ParserConfig;
use php2rs_phpstan_phpdoc_parser::lexer::Lexer;
use php2rs_phpstan_phpdoc_parser::parser::{
    ConstExprParser, PhpDocParser, TokenIterator, TypeParser,
};

let config = ParserConfig::default();
let constants = ConstExprParser::new(config);
let types = TypeParser::new(config, constants.clone());
let parser = PhpDocParser::new(config, types, constants);

let tokens = Lexer::new(config).tokenize("/** @param array<int, string> $names */");
let comment = parser.parse(&mut TokenIterator::new(tokens, 0))?;

let parameters = comment.get_param_tag_values("@param");
assert_eq!(parameters[0].parameter_name, "$names");
assert_eq!(parameters[0].r#type.to_string(), "array<int, string>");
```

Not affiliated with or endorsed by the PHPStan project. MIT, as the original:
see LICENSE and LICENSE-UPSTREAM for the licenses and copyright notices.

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
| `Ast\NodeTraverser`, `NodeVisitor`, `AbstractNodeVisitor` | `ast::{NodeTraverser, NodeVisitor, Visit}` | The traverser walks `AnyNode`, an owned node of any class; `AnyNodeRef` borrows one, and `Properties` lists a class's public properties in declaration order. A visitor returns a `Visit` (keep, replace, a list, or one of the `NodeVisitor` constants). PHP's `LogicException`s are `Err(LogicException)` with the same messages; a nested array of nodes cannot be built, so `testInvalidDeepArray` is not applicable. |
| `Ast\NodeVisitor\CloningVisitor` | `ast::node_visitor::CloningVisitor` | Nodes are values: the `originalNode` attribute holds a copy, and identity (`===`) is equality. |
| `Printer\Printer`, `Differ`, `DiffElem` | `printer::{Printer, Differ, DiffElem, DiffType}` | `print()` takes any node; `printFormatPreserving()` returns `Err(LogicException)` where PHP throws. The differ is a port of upstream's Myers variant, so ties break the same way. |

`FuzzyTest`, `GrammarSyncTest` and `IntegrationPrinterWithPhpParserTest` use
phplrt and nikic/php-parser, which are not ported. What these tools give the
tests is recorded from PHP with `scripts/record.sh grammars`: 6,000 inputs
that upstream's fuzzer writes, the grammars' verdicts on 801 inputs, and the
places of the doc comments.

Not applicable: the `var_export()` and `eval()` round trips of PHP objects;
`PhpDocParserTest::testDoctrine` (it checks doctrine/annotations).

The differences from PHP, with their reasons and tests, are in
[differences.md](https://github.com/php2rust/phpstan--phpdoc-parser-rs/blob/main/docs/differences.md).
