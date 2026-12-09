<?php declare(strict_types = 1);

// Records the data providers of PhpDocParserTest, TokenIteratorTest and
// PhpDocToStringTest:
//   scripts/record.sh php_doc_parser
// Each node is exported with export_value(). testDeepNodesLinesAndIndexes
// rows give the property path of each node that NodeTraverser visits, in
// its order, on the real parse.

use PHPStan\PhpDocParser\Ast\NodeTraverser;
use PHPStan\PhpDocParser\Lexer\Lexer;
use PHPStan\PhpDocParser\Parser\ConstExprParser;
use PHPStan\PhpDocParser\Parser\NodeCollectingVisitor;
use PHPStan\PhpDocParser\Parser\PhpDocParser;
use PHPStan\PhpDocParser\Parser\PhpDocParserTest;
use PHPStan\PhpDocParser\Parser\TokenIterator;
use PHPStan\PhpDocParser\Parser\TokenIteratorTest;
use PHPStan\PhpDocParser\Parser\TypeParser;
use PHPStan\PhpDocParser\ParserConfig;
use PHPStan\PhpDocParser\Ast\ToString\PhpDocToStringTest;

require __DIR__ . '/lib/bootstrap.php';

$out = [];

$parseProviders = [
	'provideTagsWithNumbers', 'provideSpecializedTags', 'provideParamTagsData',
	'provideParamImmediatelyInvokedCallableTagsData', 'provideParamLaterInvokedCallableTagsData',
	'provideTypelessParamTagsData', 'provideParamClosureThisTagsData',
	'providePureUnlessCallableIsImpureTagsData', 'providePureUnlessParameterIsPassedTagsData',
	'provideVarTagsData', 'provideReturnTagsData', 'provideThrowsTagsData', 'provideMixinTagsData',
	'provideRequireExtendsTagsData', 'provideRequireImplementsTagsData', 'provideSealedTagsData',
	'provideDeprecatedTagsData', 'providePropertyTagsData', 'provideMethodTagsData',
	'provideSingleLinePhpDocData', 'provideMultiLinePhpDocData', 'provideTemplateTagsData',
	'provideExtendsTagsData', 'provideTypeAliasTagsData', 'provideTypeAliasImportTagsData',
	'provideAssertTagsData', 'provideRealWorldExampleData', 'provideDescriptionWithOrWithoutHtml',
	'provideTagsWithBackslash', 'provideSelfOutTagsData', 'provideParamOutTagsData',
	'provideDoctrineData', 'provideDoctrineWithoutDoctrineCheckData',
	'provideCommentLikeDescriptions', 'provideInlineTags',
];
foreach ($parseProviders as $provider) {
	foreach (provider_rows(PhpDocParserTest::class, $provider) as [$name, $row]) {
		$out['parse'][] = [
			'provider' => $provider,
			'name' => "$provider $name",
			'label' => $row[0],
			'input' => $row[1],
			'expected' => export_value($row[2]),
			'expected_string' => (string) $row[2],
		];
	}
}

foreach (provider_rows(PhpDocParserTest::class, 'dataParseTagValue') as [$name, $row]) {
	$out['parse_tag_value'][] = [
		'name' => $name,
		'tag' => $row[0],
		'input' => $row[1],
		'expected' => export_value($row[2]),
		'expected_string' => (string) $row[2],
	];
}

foreach (provider_rows(PhpDocParserTest::class, 'dataLinesAndIndexes') as [$name, $row]) {
	$out['lines_and_indexes'][] = ['name' => $name, 'input' => $row[0], 'children_lines' => $row[1]];
}

$config = new ParserConfig(['lines' => true, 'indexes' => true]);
$lexer = new Lexer($config);
$constExprParser = new ConstExprParser($config);
$phpDocParser = new PhpDocParser($config, new TypeParser($config, $constExprParser), $constExprParser);
foreach (provider_rows(PhpDocParserTest::class, 'dataDeepNodesLinesAndIndexes') as [$name, $row]) {
	$phpDocNode = $phpDocParser->parse(new TokenIterator($lexer->tokenize($row[0])));
	$visitor = new NodeCollectingVisitor();
	(new NodeTraverser([$visitor]))->traverse([$phpDocNode]);
	$paths = [];
	foreach ($visitor->nodes as $node) {
		$paths[] = find_path($phpDocNode, $node);
	}
	$out['deep_nodes_lines_and_indexes'][] = [
		'name' => $name,
		'input' => $row[0],
		'paths' => $paths,
		'node_attributes' => $row[1],
	];
}

foreach (provider_rows(PhpDocParserTest::class, 'dataReturnTypeLinesAndIndexes') as [$name, $row]) {
	$out['return_type_lines_and_indexes'][] = ['name' => $name, 'input' => $row[0], 'lines' => $row[1]];
}

foreach (provider_rows(PhpDocParserTest::class, 'dataTextBetweenTagsBelongsToDescription') as [$name, $row]) {
	$out['text_between_tags'][] = [
		'name' => $name,
		'input' => $row[0],
		'expected' => export_value($row[1]),
		'expected_string' => (string) $row[1],
	];
}

foreach (provider_rows(PhpDocParserTest::class, 'dataCommentInsideGenericType') as [$name, $row]) {
	$out['comment_inside_generic_type'][] = ['name' => $name, 'input' => $row[0]];
}

foreach (provider_rows(TokenIteratorTest::class, 'dataGetDetectedNewline') as [$name, $row]) {
	$out['detected_newline'][] = ['name' => $name, 'input' => $row[0], 'expected' => $row[1]];
}

$toString = [
	'full_php_doc_to_string' => ['provideFullPhpDocCases'],
	'tag_value_node_to_string' => [
		'provideOtherCases', 'provideMethodCases', 'provideClassCases',
		'provideAssertionCases', 'provideDoctrineCases',
	],
];
foreach ($toString as $key => $providers) {
	foreach ($providers as $provider) {
		foreach (provider_rows(PhpDocToStringTest::class, $provider) as [$name, $row]) {
			$out[$key][] = ['name' => "$provider $name", 'expected' => $row[0], 'node' => export_value($row[1])];
		}
	}
}

emit($out);
