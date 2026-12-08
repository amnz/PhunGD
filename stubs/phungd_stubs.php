<?php

/**
 * Godot 4 engine classes, global constants, and utility functions are auto-generated
 * in `stubs/godot_stubs_builtins.php` and `stubs/godot_stubs_classes_*.php` via
 * `phungd gen-stubs --from-godot`.
 *
 * This file is only used by IDEs (Intelephense) and static analyzers (PHPStan).
 * It is never executed at runtime; PhunGD transpiles directly to native GDScript.
 */

// ============================================================================
// PhunGD Attributes (Godot Annotations & Special Declarations)
// ============================================================================

#[Attribute(Attribute::TARGET_CLASS)]
final class Tool
{
}

#[Attribute(Attribute::TARGET_CLASS)]
final class Icon
{
    public function __construct(public string $path)
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class Export
{
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportRange
{
    public function __construct(
        public int|float $min,
        public int|float $max,
        public int|float $step = 1,
        string ...$hints,
    ) {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportGroup
{
    public function __construct(public string $name, public string $prefix = '')
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportSubgroup
{
    public function __construct(public string $name, public string $prefix = '')
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportCategory
{
    public function __construct(public string $name)
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportFlags
{
    public function __construct(string ...$names)
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportFile
{
    public function __construct(public string $filter = '')
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportDir
{
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportMultiline
{
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportColorNoAlpha
{
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class ExportNodePath
{
    public function __construct(string ...$types)
    {
    }
}

#[Attribute(Attribute::TARGET_PROPERTY)]
final class OnReady
{
    public function __construct(public string $path = '')
    {
    }
}

#[Attribute(Attribute::TARGET_METHOD)]
final class Signal
{
    public function __construct(?GDObject $object = null, string|StringName $signal = '')
    {
    }

    public function is_null(): bool
    {
        return false;
    }

    public function get_object(): ?GDObject
    {
        return null;
    }

    public function get_object_id(): int
    {
        return 0;
    }

    public function get_name(): string
    {
        return '';
    }

    public function connect(callable $callable, int $flags = 0): int
    {
        return 0;
    }

    public function disconnect(callable $callable): void
    {
    }

    public function is_connected(callable $callable): bool
    {
        return false;
    }

    public function get_connections(): GDArray
    {
        return new GDArray();
    }

    public function has_connections(): bool
    {
        return false;
    }

    public function emit(mixed ...$varargs): void
    {
    }
}

#[Attribute(Attribute::TARGET_METHOD)]
final class Rpc
{
    public function __construct(string ...$modes)
    {
    }
}

#[Attribute(Attribute::TARGET_CLASS_CONSTANT)]
final class Preload
{
    public function __construct(public string $path)
    {
    }
}

// ============================================================================
// PhunGD Helper Functions (Zero-Cost Compile-Time Macros)
// ============================================================================

/**
 * Transpiles to GDScript `await expr`.
 *
 * @template T
 * @param T $expr
 * @return mixed
 */
function await(mixed $expr): mixed
{
    return null;
}

/**
 * Transpiles to GDScript `$Path`.
 */
function node(string $path): Node
{
    return new Node();
}

/**
 * Transpiles to GDScript `%UniqueName`.
 */
function unique_node(string $name): Node
{
    return new Node();
}

/**
 * Transpiles to GDScript `&"name"` (StringName literal).
 */
function sname(string $name): string
{
    return $name;
}

/**
 * Transpiles to GDScript `^"path"` (NodePath literal).
 */
function npath(string $path): string
{
    return $path;
}

/**
 * Transpiles to GDScript `preload("res://...")`.
 */
function preload(string $path): Resource
{
    return new Resource();
}

/**
 * Zero-cost helper to start a collection method chain from an array literal.
 *
 * @template T
 * @param array<int, T>|GDArray<T> $items
 * @return GDArray<T>
 */
function collect(array|GDArray $items = []): GDArray
{
    return new GDArray();
}

/**
 * Zero-cost helper to construct a Godot Dictionary from a PHP associative array.
 *
 * @template K of array-key
 * @template V
 * @param array<K, V>|GDDictionary<K, V> $entries
 * @return GDDictionary<K, V>
 */
function dict(array|GDDictionary $entries = []): GDDictionary
{
    return new GDDictionary();
}

/**
 * Zero-cost helper to call Godot String methods in snake_case (and cast non-strings via `str()`).
 */
function str(mixed $value): GDString
{
    return new GDString();
}

// ============================================================================
// Godot String Stub: GDString
// ============================================================================

/**
 * Godot String wrapper stub for static analysis and zero-cost method chaining.
 * Transpiles directly to native Godot `String` methods (omitting `str()` when already `string`).
 */
class GDString
{
    public function begins_with(string $text): bool
    {
        return false;
    }

    public function ends_with(string $text): bool
    {
        return false;
    }

    public function contains(string $what): bool
    {
        return false;
    }

    public function containsn(string $what): bool
    {
        return false;
    }

    public function is_empty(): bool
    {
        return true;
    }

    public function length(): int
    {
        return 0;
    }

    public function split(string $delimiter = '', bool $allow_empty = true, int $maxsplit = 0): PackedStringArray
    {
        return new PackedStringArray();
    }

    public function rsplit(string $delimiter = '', bool $allow_empty = true, int $maxsplit = 0): PackedStringArray
    {
        return new PackedStringArray();
    }

    public function strip_edges(bool $left = true, bool $right = true): GDString
    {
        return new GDString();
    }

    public function strip_escapes(): GDString
    {
        return new GDString();
    }

    public function trim_prefix(string $prefix): GDString
    {
        return new GDString();
    }

    public function trim_suffix(string $suffix): GDString
    {
        return new GDString();
    }

    public function to_lower(): GDString
    {
        return new GDString();
    }

    public function to_upper(): GDString
    {
        return new GDString();
    }

    public function to_int(): int
    {
        return 0;
    }

    public function to_float(): float
    {
        return 0.0;
    }

    public function replace(string $what, string $forwhat): GDString
    {
        return new GDString();
    }

    public function replacen(string $what, string $forwhat): GDString
    {
        return new GDString();
    }

    public function substr(int $from, int $len = -1): GDString
    {
        return new GDString();
    }

    public function left(int $length): GDString
    {
        return new GDString();
    }

    public function right(int $length): GDString
    {
        return new GDString();
    }

    public function find(string $what, int $from = 0): int
    {
        return -1;
    }

    public function rfind(string $what, int $from = -1): int
    {
        return -1;
    }

    public function pad_zeros(int $digits): GDString
    {
        return new GDString();
    }

    public function pad_decimals(int $digits): GDString
    {
        return new GDString();
    }

    public function lpad(int $min_length, string $character = ' '): GDString
    {
        return new GDString();
    }

    public function rpad(int $min_length, string $character = ' '): GDString
    {
        return new GDString();
    }

    /**
     * @param GDArray<string>|PackedStringArray|array<int, string> $parts
     */
    public function join(GDArray|PackedStringArray|array $parts): GDString
    {
        return new GDString();
    }

    public function repeat(int $count): GDString
    {
        return new GDString();
    }

    public function __toString(): string
    {
        return '';
    }
}

// ============================================================================
// Godot Collections: GDArray & GDDictionary
// ============================================================================

/**
 * Godot Array wrapper stub for static analysis and zero-cost collection methods.
 *
 * @template T
 * @implements ArrayAccess<int, T>
 * @implements IteratorAggregate<int, T>
 */
class GDArray implements ArrayAccess, IteratorAggregate
{
    public function is_empty(): bool
    {
        return true;
    }

    public function size(): int
    {
        return 0;
    }

    /**
     * @param T $value
     */
    public function append(mixed $value): void
    {
    }

    /**
     * @return T|null
     */
    public function pop_front(): mixed
    {
        return null;
    }

    /**
     * @return T|null
     */
    public function pop_back(): mixed
    {
        return null;
    }

    /**
     * @param T $value
     */
    public function has(mixed $value): bool
    {
        return false;
    }

    /**
     * @param callable(T): bool $fn
     * @return GDArray<T>
     */
    public function filter(callable $fn): GDArray
    {
        return new GDArray();
    }

    /**
     * @template U
     * @param callable(T): U $fn
     * @return GDArray<U>
     */
    public function map(callable $fn): GDArray
    {
        return new GDArray();
    }

    /**
     * @param callable(T): bool $fn
     */
    public function any(callable $fn): bool
    {
        return false;
    }

    /**
     * @param callable(T): bool $fn
     */
    public function all(callable $fn): bool
    {
        return false;
    }

    /**
     * @template U
     * @param callable(U, T): U $fn
     * @param U $accum
     * @return U
     */
    public function reduce(callable $fn, mixed $accum = null): mixed
    {
        return $accum;
    }

    public function sum(): float
    {
        return 0.0;
    }

    public function avg(): float
    {
        return -1.0;
    }

    /**
     * @param (callable(T): bool)|null $fn
     */
    public function count(?callable $fn = null): int
    {
        return 0;
    }

    /**
     * @param callable(T): void $fn
     */
    public function each(callable $fn): void
    {
    }

    /**
     * @return GDArray<mixed>
     */
    public function pluck(string $key): GDArray
    {
        return new GDArray();
    }

    /**
     * @param callable(T): bool $fn
     * @param T|null $default
     * @return T|null
     */
    public function first(callable $fn, mixed $default = null): mixed
    {
        return $default;
    }

    public function offsetExists(mixed $offset): bool
    {
        return false;
    }

    /**
     * @return T
     */
    public function offsetGet(mixed $offset): mixed
    {
        return null;
    }

    /**
     * @param int|null $offset
     * @param T $value
     */
    public function offsetSet(mixed $offset, mixed $value): void
    {
    }

    public function offsetUnset(mixed $offset): void
    {
    }

    /**
     * @return Traversable<int, T>
     */
    public function getIterator(): Traversable
    {
        return new EmptyIterator();
    }
}

/**
 * Godot Dictionary wrapper stub for static analysis.
 *
 * @template K of array-key
 * @template V
 * @implements ArrayAccess<K, V>
 * @implements IteratorAggregate<K, V>
 */
class GDDictionary implements ArrayAccess, IteratorAggregate
{
    public function is_empty(): bool
    {
        return true;
    }

    public function size(): int
    {
        return 0;
    }

    /**
     * @param K $key
     */
    public function has(mixed $key): bool
    {
        return false;
    }

    /**
     * @param K $key
     * @param V $default
     * @return V
     */
    public function get(mixed $key, mixed $default = null): mixed
    {
        return $default;
    }

    /**
     * @return GDArray<K>
     */
    public function keys(): GDArray
    {
        return new GDArray();
    }

    /**
     * @return GDArray<V>
     */
    public function values(): GDArray
    {
        return new GDArray();
    }

    public function erase(mixed $key): bool
    {
        return false;
    }

    public function clear(): void
    {
    }

    public function offsetExists(mixed $offset): bool
    {
        return false;
    }

    /**
     * @return V
     */
    public function offsetGet(mixed $offset): mixed
    {
        return null;
    }

    /**
     * @param K $offset
     * @param V $value
     */
    public function offsetSet(mixed $offset, mixed $value): void
    {
    }

    public function offsetUnset(mixed $offset): void
    {
    }

    /**
     * @return Traversable<K, V>
     */
    public function getIterator(): Traversable
    {
        return new EmptyIterator();
    }
}
