<?php declare(strict_types = 1);

// Records the data providers of PrinterTest and DifferTest:
//   scripts/record.sh printer
// Each dataPrintFormatPreserving row is checked here (the printed PHPDoc
// must be the expected one) and recorded with a label for its visitor:
// the variable it is assigned to, or "line N" (where its class starts)
// for one written inline, and what a visitor factory was given. The Rust
// test builds the same visitor for each label.

use PHPStan\PhpDocParser\Ast\NodeTraverser;
use PHPStan\PhpDocParser\Ast\NodeVisitor\CloningVisitor;
use PHPStan\PhpDocParser\Lexer\Lexer;
use PHPStan\PhpDocParser\Parser\ConstExprParser;
use PHPStan\PhpDocParser\Parser\PhpDocParser;
use PHPStan\PhpDocParser\Parser\TokenIterator;
use PHPStan\PhpDocParser\Parser\TypeParser;
use PHPStan\PhpDocParser\ParserConfig;
use PHPStan\PhpDocParser\Printer\DifferTest;
use PHPStan\PhpDocParser\Printer\Printer;
use PHPStan\PhpDocParser\Printer\PrinterTest;

require __DIR__ . '/lib/bootstrap.php';

$source = file(__DIR__ . '/../../upstream/phpstan/phpdoc-parser/tests/PHPStan/Printer/PrinterTest.php');

/**
 * The label of a visitor: its variable, or the line its class starts on,
 * and what its constructor was given.
 *
 * @return array{string, list<string>}
 */
function visitor_label(object $visitor, array $source): array
{
	$class = new ReflectionClass($visitor);
	$line = $class->getStartLine();
	$label = preg_match('~\$(\w+)\s*=~', $source[$line - 1], $m) === 1 ? $m[1] : "line $line";
	$args = [];
	foreach ($class->getProperties() as $property) {
		if ($property->getDeclaringClass()->getName() !== $class->getName()) {
			continue;
		}
		$property->setAccessible(true);
		$value = $property->getValue($visitor);
		if ($value instanceof Closure) {
			$args[] = 'closure at line ' . (new ReflectionFunction($value))->getStartLine();
		} elseif ($value instanceof \PHPStan\PhpDocParser\Ast\Node) {
			$args[] = (string) $value;
		}
	}
	return [$label, $args];
}

$config = new ParserConfig(['lines' => true, 'indexes' => true, 'comments' => true]);
$lexer = new Lexer($config);
$constExprParser = new ConstExprParser($config);
$phpDocParser = new PhpDocParser($config, new TypeParser($config, $constExprParser), $constExprParser);

$out = [];
foreach (provider_rows(PrinterTest::class, 'dataPrintFormatPreserving') as [$name, [$phpDoc, $expected, $visitor]]) {
	[$label, $args] = visitor_label($visitor, $source);

	$tokens = new TokenIterator($lexer->tokenize($phpDoc));
	$phpDocNode = $phpDocParser->parse($tokens);
	[$newNode] = (new NodeTraverser([new CloningVisitor()]))->traverse([$phpDocNode]);
	[$newNode] = (new NodeTraverser([$visitor]))->traverse([$newNode]);
	$actual = (new Printer())->printFormatPreserving($newNode, $phpDocNode, $tokens);
	if ($actual !== $expected) {
		fwrite(STDERR, "row $name ($label): printed\n$actual\nexpected\n$expected\n");
		exit(1);
	}

	$out['print_format_preserving'][] = [
		'name' => $name,
		'visitor' => $label,
		'args' => $args,
		'input' => $phpDoc,
		'expected' => $expected,
	];
}

foreach (provider_rows(PrinterTest::class, 'dataPrintType') as [$name, $row]) {
	$out['print_type'][] = ['name' => $name, 'node' => export_value($row[0]), 'expected' => $row[1]];
}

foreach (provider_rows(PrinterTest::class, 'dataPrintNameNodes') as [$name, $row]) {
	$out['print_name_nodes'][] = [
		'name' => $name,
		'node' => export_value($row[0]),
		'expected' => $row[1],
		'expected_to_string' => $row[2] ?? $row[1],
	];
}

foreach (provider_rows(PrinterTest::class, 'dataPrintPhpDocNode') as [$name, $row]) {
	$out['print_php_doc_node'][] = ['name' => $name, 'node' => export_value($row[0]), 'expected' => $row[1]];
}

foreach (['provideTestDiff' => 'diff', 'provideTestDiffWithReplacements' => 'diff_with_replacements'] as $provider => $key) {
	foreach (provider_rows(DifferTest::class, $provider) as [$name, $row]) {
		$out[$key][] = ['name' => $name, 'old' => $row[0], 'new' => $row[1], 'expected' => $row[2]];
	}
}

emit($out);
