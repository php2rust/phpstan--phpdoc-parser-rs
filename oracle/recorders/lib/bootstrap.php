<?php declare(strict_types = 1);

// Loads phpstan/phpdoc-parser and its tests from upstream/ without
// Composer, and exports nodes as JSON-ready arrays.

namespace PHPUnit\Framework {
	// The data providers run without PHPUnit: the test classes only need
	// a parent class to load.
	abstract class TestCase
	{
	}
}

namespace {

	$package = __DIR__ . '/../../../upstream/phpstan/phpdoc-parser';

	spl_autoload_register(static function (string $class) use ($package): void {
		$prefix = 'PHPStan\\PhpDocParser\\';
		if (strpos($class, $prefix) !== 0) {
			return;
		}
		$relative = str_replace('\\', '/', substr($class, strlen($prefix))) . '.php';
		foreach (["$package/src/$relative", "$package/tests/PHPStan/$relative"] as $file) {
			if (is_file($file)) {
				require $file;
				return;
			}
		}
	});

	/**
	 * A node (or any value) as JSON data: an object is its short class
	 * name under "class", its properties in declaration order and its
	 * attributes; a string that is not UTF-8 is {"bytes": hex}.
	 *
	 * @param mixed $value
	 * @return mixed
	 */
	function export_value($value)
	{
		if (is_string($value)) {
			return mb_check_encoding($value, 'UTF-8') ? $value : ['bytes' => bin2hex($value)];
		}
		if (is_array($value)) {
			$out = [];
			foreach ($value as $k => $v) {
				$out[$k] = export_value($v);
			}
			return $out;
		}
		if (!is_object($value)) {
			return $value;
		}
		$reflection = new ReflectionObject($value);
		$out = ['class' => $reflection->getShortName()];
		if ($value instanceof \PHPStan\PhpDocParser\Ast\Type\InvalidTypeNode) {
			$out['exception'] = $value->getException()->getMessage();
		} elseif ($value instanceof \PHPStan\PhpDocParser\Ast\PhpDoc\InvalidTagValueNode) {
			$out['exception'] = $value->exception->getMessage();
		} elseif ($value instanceof \Throwable) {
			$out['message'] = $value->getMessage();
			return $out;
		}
		foreach ($reflection->getProperties() as $property) {
			if ($property->isStatic() || !$property->isPublic()) {
				continue;
			}
			$out[$property->getName()] = export_value($property->getValue($value));
		}
		if ($reflection->hasProperty('attributes')) {
			$property = $reflection->getProperty('attributes');
			$property->setAccessible(true);
			$attributes = $property->getValue($value);
			$out['attributes'] = export_value($attributes);
		}
		return $out;
	}

	/**
	 * The property path from $root to $target (the same object), as a
	 * list of property names and list indexes; null when not found.
	 *
	 * @param mixed $root
	 * @return list<string|int>|null
	 */
	function find_path($root, object $target): ?array
	{
		if ($root === $target) {
			return [];
		}
		if (is_array($root)) {
			foreach ($root as $k => $v) {
				$path = find_path($v, $target);
				if ($path !== null) {
					return array_merge([$k], $path);
				}
			}
			return null;
		}
		if (!is_object($root)) {
			return null;
		}
		foreach ((new ReflectionObject($root))->getProperties() as $property) {
			if ($property->isStatic() || !$property->isPublic()) {
				continue;
			}
			$path = find_path($property->getValue($root), $target);
			if ($path !== null) {
				return array_merge([$property->getName()], $path);
			}
		}
		return null;
	}

	/**
	 * Calls a data provider of a test class and lists its rows.
	 *
	 * @return list<array{string, array<mixed>}>
	 */
	function provider_rows(string $class, string $method): array
	{
		$reflection = new ReflectionMethod($class, $method);
		$instance = $reflection->isStatic() ? null : (new ReflectionClass($class))->newInstanceWithoutConstructor();
		$rows = [];
		foreach ($reflection->invoke($instance) as $name => $row) {
			$rows[] = [(string) $name, $row];
		}
		return $rows;
	}

	function emit(array $data): void
	{
		echo json_encode(export_value($data), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
	}
}
