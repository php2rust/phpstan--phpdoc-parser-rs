<?php declare(strict_types = 1);

// Records what FuzzyTest, GrammarSyncTest and
// IntegrationPrinterWithPhpParserTest need from PHP tools that are not
// ported (phplrt and nikic/php-parser):
//   composer install --ignore-platform-reqs -d upstream/phpstan/phpdoc-parser
//   composer install -d upstream/phpstan/phpdoc-parser/tools/phplrt
//   scripts/record.sh grammars
// - fuzzy: the corpus that tools/phplrt/fuzz.php writes from each grammar
//   (upstream's count, a fixed seed), with the printed form and the string
//   of the node PHP reads;
// - sync: GrammarSyncTest's own corpora with the verdicts of
//   tools/phplrt/recognize.php;
// - integration: the files of dataPrint and every doc comment that
//   nikic/php-parser finds in them.

use PhpParser\NodeTraverser as PhpTraverser;
use PhpParser\NodeVisitorAbstract;
use PhpParser\ParserFactory;
use PHPStan\PhpDocParser\Lexer\Lexer;
use PHPStan\PhpDocParser\Parser\ConstExprParser;
use PHPStan\PhpDocParser\Parser\ConstExprParserTest;
use PHPStan\PhpDocParser\Parser\GrammarSyncTest;
use PHPStan\PhpDocParser\Parser\PhpDocParser;
use PHPStan\PhpDocParser\Parser\PhpDocParserTest;
use PHPStan\PhpDocParser\Parser\TokenIterator;
use PHPStan\PhpDocParser\Parser\TypeParser;
use PHPStan\PhpDocParser\Parser\TypeParserTest;
use PHPStan\PhpDocParser\Ast\ToString\PhpDocToStringTest;
use PHPStan\PhpDocParser\ParserConfig;
use PHPStan\PhpDocParser\Printer\Printer;
use PHPStan\PhpDocParser\Printer\PrinterTest;

require __DIR__ . '/lib/bootstrap.php';
$root = realpath(__DIR__ . '/../../upstream/phpstan/phpdoc-parser');
require "$root/vendor/autoload.php";

const INPUTS = 2000;
const SEED = 20261225;

function run(string ...$command): void
{
	exec(implode(' ', array_map('escapeshellarg', [PHP_BINARY, ...$command])) . ' 2>&1', $output, $status);
	if ($status !== 0) {
		throw new RuntimeException(implode("\n", $output));
	}
}

$config = new ParserConfig([]);
$lexer = new Lexer($config);
$constExpr = new ConstExprParser($config);
$type = new TypeParser($config, $constExpr);
$grammars = [
	'type' => ['type.pp3', $type],
	'const_expr' => ['constant-expr.pp3', $constExpr],
	'php_doc' => ['phpdoc.pp3', new PhpDocParser($config, $type, $constExpr)],
];
$tmp = sys_get_temp_dir() . '/grammars';
@mkdir($tmp);
$out = [];

foreach ($grammars as $key => [$grammar, $parser]) {
	run("$root/tools/phplrt/fuzz.php", "$root/doc/grammars/$grammar", "$tmp/$key", (string) INPUTS, (string) SEED);
	foreach (glob("$tmp/$key/*.tst") as $file) {
		$input = file_get_contents($file);
		$node = $parser->parse(new TokenIterator($lexer->tokenize($input)));
		// One row on one line keeps the file readable
		$out['fuzzy'][$key][] = array_map('export_value', [$input, (new Printer())->print($node), (string) $node]);
	}
}

$corpusOf = new ReflectionMethod(GrammarSyncTest::class, 'corpusOf');
$corpora = [
	'type' => [[TypeParserTest::class], false],
	'const_expr' => [[ConstExprParserTest::class], false],
	'php_doc' => [[PhpDocParserTest::class, PrinterTest::class, PhpDocToStringTest::class], true],
];
foreach ($corpora as $key => $arguments) {
	$corpus = $corpusOf->invoke(new GrammarSyncTest(), ...$arguments);
	file_put_contents("$tmp/in.json", json_encode(array_map('base64_encode', $corpus), JSON_THROW_ON_ERROR));
	run("$root/tools/phplrt/recognize.php", "$root/doc/grammars/{$grammars[$key][0]}", "$tmp/in.json", "$tmp/out.json");
	$verdicts = json_decode(file_get_contents("$tmp/out.json"), true, 512, JSON_THROW_ON_ERROR);
	foreach ($corpus as $i => $input) {
		$out['sync'][$key][] = [export_value($input), $verdicts[$i]];
	}
}

foreach (['tabs', 'spaces'] as $name) {
	$before = file_get_contents("$root/tests/PHPStan/Printer/data/printer-1-$name-before.php");
	$visitor = new class extends NodeVisitorAbstract {

		/** @var list<array{int, string}> */
		public array $comments = [];

		public function enterNode(PhpParser\Node $node)
		{
			$doc = $node->getDocComment();
			if ($doc !== null) {
				$this->comments[] = [$doc->getStartFilePos(), $doc->getText()];
			}
			return null;
		}

	};
	(new PhpTraverser($visitor))->traverse((new ParserFactory())->createForNewestSupportedVersion()->parse($before));
	$out['integration'][] = [
		'name' => $name,
		'before' => $before,
		'after' => file_get_contents("$root/tests/PHPStan/Printer/data/printer-1-$name-after.php"),
		'doc_comments' => $visitor->comments,
	];
}

// Rows on one line each: the pretty printer would need five lines a row.
$lines = [];
foreach ($out as $section => $groups) {
	$groupLines = [];
	foreach ($groups as $key => $rows) {
		$flags = JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE;
		$body = $section === 'integration'
			? json_encode($rows, $flags)
			: json_encode($key, $flags) . ": [\n" . implode(",\n", array_map(static fn ($row) => json_encode($row, $flags), $rows)) . "\n]";
		$groupLines[] = $body;
	}
	[$open, $close] = $section === 'integration' ? ['[', ']'] : ['{', '}'];
	$lines[] = json_encode($section) . ": $open\n" . implode(",\n", $groupLines) . "\n$close";
}
echo "{\n" . implode(",\n", $lines) . "\n}\n";
