<?php

/**
 * PhunGD IDE / Static Analysis Stubs (Godot 4)
 *
 * This file is only used by IDEs (Intelephense) and static analyzers (PHPStan).
 * It is never executed at runtime; PhunGD transpiles directly to native GDScript.
 */

// ============================================================================
// Godot Variant Type Constants & Global Built-in Functions
// ============================================================================

const TYPE_NIL = 0;
const TYPE_BOOL = 1;
const TYPE_INT = 2;
const TYPE_FLOAT = 3;
const TYPE_STRING = 4;
const TYPE_VECTOR2 = 5;
const TYPE_VECTOR2I = 6;
const TYPE_RECT2 = 7;
const TYPE_RECT2I = 8;
const TYPE_VECTOR3 = 9;
const TYPE_VECTOR3I = 10;
const TYPE_TRANSFORM2D = 11;
const TYPE_VECTOR4 = 12;
const TYPE_VECTOR4I = 13;
const TYPE_PLANE = 14;
const TYPE_QUATERNION = 15;
const TYPE_AABB = 16;
const TYPE_BASIS = 17;
const TYPE_TRANSFORM3D = 18;
const TYPE_PROJECTION = 19;
const TYPE_COLOR = 20;
const TYPE_STRING_NAME = 21;
const TYPE_NODE_PATH = 22;
const TYPE_RID = 23;
const TYPE_OBJECT = 24;
const TYPE_CALLABLE = 25;
const TYPE_SIGNAL = 26;
const TYPE_DICTIONARY = 27;
const TYPE_ARRAY = 28;
const TYPE_PACKED_BYTE_ARRAY = 29;
const TYPE_PACKED_INT32_ARRAY = 30;
const TYPE_PACKED_INT64_ARRAY = 31;
const TYPE_PACKED_FLOAT32_ARRAY = 32;
const TYPE_PACKED_FLOAT64_ARRAY = 33;
const TYPE_PACKED_STRING_ARRAY = 34;
const TYPE_PACKED_VECTOR2_ARRAY = 35;
const TYPE_PACKED_VECTOR3_ARRAY = 36;
const TYPE_PACKED_COLOR_ARRAY = 37;
const TYPE_PACKED_VECTOR4_ARRAY = 38;

/**
 * Returns the internal Godot type ID of the given value.
 */
function typeof(mixed $variable): int
{
    return TYPE_NIL;
}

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

/**
 * Godot PackedStringArray stub.
 *
 * @extends GDArray<string>
 */
class PackedStringArray extends GDArray
{
}

// ============================================================================
// Godot 4 Core Engine Classes (Minimal Stubs)
// ============================================================================

/**
 * Godot `Object` base class stub (named GDObject because `Object` is reserved in PHP 7.2+).
 */
class GDObject
{
}

class RefCounted extends GDObject
{
}

class Resource extends RefCounted
{
}

class PackedScene extends Resource
{
    public function instantiate(): Node
    {
        return new Node();
    }
}

class Node extends GDObject
{
    public function _ready(): void
    {
    }

    public function _process(float $delta): void
    {
    }

    public function _physics_process(float $delta): void
    {
    }

    public function queue_free(): void
    {
    }

    public function add_child(Node $node): void
    {
    }

    public function get_node(string $path): Node
    {
        return new Node();
    }
}

class CanvasItem extends Node
{
}

class Control extends CanvasItem
{
}

class Label extends Control
{
    public string $text = '';
}

class FileAccess extends RefCounted
{
    public const int READ = 1;
    public const int WRITE = 2;
    public const int READ_WRITE = 3;
    public const int WRITE_READ = 7;

    public static function file_exists(string $path): bool
    {
        return false;
    }

    public static function open(string $path, int $flags): ?FileAccess
    {
        return null;
    }

    public function get_as_text(bool $skip_cr = false): string
    {
        return '';
    }

    public function store_string(string $string): bool
    {
        return true;
    }

    public function close(): void
    {
    }
}

class JSON extends Resource
{
    public static function parse_string(string $json_string): mixed
    {
        return null;
    }

    public static function stringify(
        mixed $data,
        string $indent = '',
        bool $sort_keys = true,
        bool $full_precision = false,
    ): string {
        return '';
    }
}

class Time extends GDObject
{
    /**
     * @return GDDictionary<string, int>
     */
    public static function get_date_dict_from_system(bool $utc = false): GDDictionary
    {
        return new GDDictionary();
    }

    /**
     * @param GDDictionary<string, int>|array<string, int> $datetime
     */
    public static function get_unix_time_from_datetime_dict(GDDictionary|array $datetime): int
    {
        return 0;
    }

    /**
     * @return GDDictionary<string, int>
     */
    public static function get_datetime_dict_from_unix_time(int $unix_time_val): GDDictionary
    {
        return new GDDictionary();
    }
}
