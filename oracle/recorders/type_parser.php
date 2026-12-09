<?php declare(strict_types = 1);

// Records the data providers of ConstExprParserTest, TypeParserTest and the
// ToString tests of types and constant expressions:
//   scripts/record.sh type_parser
// Each node is exported with export_value(); a row whose expected result is
// an exception gives its class and message. testLinesAndIndexes rows give
// the property path of each node its assertions read.

use PHPStan\PhpDocParser\Lexer\Lexer;
use PHPStan\PhpDocParser\Parser\ConstExprParser;
use PHPStan\PhpDocParser\Parser\TokenIterator;
use PHPStan\PhpDocParser\Parser\TypeParser;
use PHPStan\PhpDocParser\ParserConfig;

require __DIR__ . '/lib/bootstrap.php';

$out = [];

$constExprProviders = [
	'provideTrueNodeParseData', 'provideFalseNodeParseData', 'provideNullNodeParseData',
	'provideIntegerNodeParseData', 'provideFloatNodeParseData', 'provideStringNodeParseData',
	'provideArrayNodeParseData', 'provideFetchNodeParseData',
];
foreach ($constExprProviders as $provider) {
	foreach (provider_rows(\PHPStan\PhpDocParser\Parser\ConstExprParserTest::class, $provider) as [$name, $row]) {
		$out['const_expr_parse'][] = [
			'name' => "$provider $name",
			'input' => $row[0],
			'expected' => export_value($row[1]),
			'expected_string' => (string) $row[1],
			'next_token_type' => $row[2] ?? Lexer::TOKEN_END,
		];
	}
}

foreach (provider_rows(\PHPStan\PhpDocParser\Parser\TypeParserTest::class, 'provideParseData') as [$name, $row]) {
	$expected = $row[1];
	$out['type_parse'][] = [
		'name' => $name,
		'input' => $row[0],
		'expected' => export_value($expected),
		'expected_string' => $expected instanceof Throwable ? null : (string) $expected,
		'next_token_type' => $row[2] ?? Lexer::TOKEN_END,
	];
}

$config = new ParserConfig(['lines' => true, 'indexes' => true]);
$lexer = new Lexer($config);
$typeParser = new TypeParser($config, new ConstExprParser($config));
foreach (provider_rows(\PHPStan\PhpDocParser\Parser\TypeParserTest::class, 'dataLinesAndIndexes') as [$name, $row]) {
	$typeNode = $typeParser->parse(new TokenIterator($lexer->tokenize($row[0])));
	$assertions = [];
	foreach ($row[1] as [$callable, $content, $startLine, $endLine, $startIndex, $endIndex]) {
		$assertions[] = [
			'path' => find_path($typeNode, $callable($typeNode)),
			'content' => $content,
			'start_line' => $startLine,
			'end_line' => $endLine,
			'start_index' => $startIndex,
			'end_index' => $endIndex,
		];
	}
	$out['type_lines_and_indexes'][] = ['name' => $name, 'input' => $row[0], 'assertions' => $assertions];
}

$toString = [
	\PHPStan\PhpDocParser\Ast\ToString\TypeToStringTest::class => [
		'provideSimpleCases', 'provideArrayCases', 'provideCallableCases',
		'provideGenericCases', 'provideConditionalCases', 'provideCombinedCases',
	],
	\PHPStan\PhpDocParser\Ast\ToString\ConstExprToStringTest::class => ['provideConstExprCases'],
];
foreach ($toString as $class => $providers) {
	$key = $class === \PHPStan\PhpDocParser\Ast\ToString\TypeToStringTest::class ? 'type_to_string' : 'const_expr_to_string';
	foreach ($providers as $provider) {
		foreach (provider_rows($class, $provider) as [$name, $row]) {
			$out[$key][] = ['name' => "$provider $name", 'expected' => $row[0], 'node' => export_value($row[1])];
		}
	}
}

emit($out);
