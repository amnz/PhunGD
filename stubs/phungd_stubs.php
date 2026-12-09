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

#[Attribute(Attribute::TARGET_METHOD | Attribute::TARGET_PROPERTY)]
final class Signal
{
    /**
     * As a Godot runtime constructor: `new Signal($object, 'signal_name')`.
     * As a property attribute: `#[Signal]`, `#[Signal('arg: type', ...)]`, or `#[Signal(['arg' => 'type'])]`.
     */
    public function __construct(mixed ...$args)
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

/**
 * Provides the GDScript initializer expression for a class constant or property when PHP forbids
 * `new` expressions directly in constant/property initializers (PHP `P1089`).
 */
#[Attribute(Attribute::TARGET_CLASS_CONSTANT | Attribute::TARGET_PROPERTY)]
final class Init
{
    public function __construct(public mixed $value)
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
 * Returns `mixed` so it can be assigned to any Resource subclass (Texture2D, PackedScene, etc.) without IDE type errors.
 */
function preload(string $path): mixed
{
    return null;
}

// ============================================================================
// @GDScript Built-in Constants & Functions (not exported in extension_api.json)
// ============================================================================

const PI = 3.141592653589793;
const TAU = 6.283185307179586;

/**
 * Loads a resource from the filesystem located at `$path` (GDScript `@GDScript.load`).
 * Returns `mixed` so it can be assigned to any Resource subclass (Texture2D, PackedScene, AudioStream, etc.) without IDE type errors.
 */
function load(string $path): mixed
{
    return null;
}

function len(mixed $var): int
{
    return 0;
}

function char(int $char): string
{
    return '';
}

function is_instance_of(mixed $value, mixed $type): bool
{
    return false;
}

function type_exists(string|StringName $type): bool
{
    return false;
}

function Color8(int $r8, int $g8, int $b8, int $a8 = 255): Color
{
    return new Color();
}

/**
 * @return GDArray<GDDictionary<string, mixed>>
 */
function get_stack(): GDArray
{
    return new GDArray();
}

function print_stack(): void
{
}

function print_debug(mixed ...$args): void
{
}

function dict_to_inst(GDDictionary|array $dictionary): ?GDObject
{
    return null;
}

/**
 * @return GDDictionary<string, mixed>
 */
function inst_to_dict(GDObject $instance): GDDictionary
{
    return new GDDictionary();
}

function convert(mixed $what, int $type): mixed
{
    return $what;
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
    public function __construct(string $from = '')
    {
    }

    public function casecmp_to(string $to): int
    {
        return 0;
    }

    public function nocasecmp_to(string $to): int
    {
        return 0;
    }

    public function naturalcasecmp_to(string $to): int
    {
        return 0;
    }

    public function naturalnocasecmp_to(string $to): int
    {
        return 0;
    }

    public function filecasecmp_to(string $to): int
    {
        return 0;
    }

    public function filenocasecmp_to(string $to): int
    {
        return 0;
    }

    public function begins_with(string $text): bool
    {
        return false;
    }

    public function ends_with(string $text): bool
    {
        return false;
    }

    public function is_subsequence_of(string $text): bool
    {
        return false;
    }

    public function is_subsequence_ofn(string $text): bool
    {
        return false;
    }

    public function bigrams(): PackedStringArray
    {
        return new PackedStringArray();
    }

    public function similarity(string $text): float
    {
        return 0.0;
    }

    public function format(mixed $values, string $placeholder = '{_}'): GDString
    {
        return new GDString();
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

    public function get_slice(string $delimiter, int $slice): GDString
    {
        return new GDString();
    }

    public function get_slicec(int $delimiter, int $slice): GDString
    {
        return new GDString();
    }

    public function get_slice_count(string $delimiter): int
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

    public function split_floats(string $delimiter, bool $allow_empty = true): PackedFloat64Array
    {
        return new PackedFloat64Array();
    }

    public function strip_edges(bool $left = true, bool $right = true): GDString
    {
        return new GDString();
    }

    public function strip_escapes(): GDString
    {
        return new GDString();
    }

    public function lstrip(string $chars): GDString
    {
        return new GDString();
    }

    public function rstrip(string $chars): GDString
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

    public function capitalize(): GDString
    {
        return new GDString();
    }

    public function to_camel_case(): GDString
    {
        return new GDString();
    }

    public function to_pascal_case(): GDString
    {
        return new GDString();
    }

    public function to_snake_case(): GDString
    {
        return new GDString();
    }

    public function to_kebab_case(): GDString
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

    public function hex_to_int(): int
    {
        return 0;
    }

    public function bin_to_int(): int
    {
        return 0;
    }

    public function replace(string $what, string $forwhat): GDString
    {
        return new GDString();
    }

    public function replacen(string $what, string $forwhat): GDString
    {
        return new GDString();
    }

    public function replace_char(int $key, int $with): GDString
    {
        return new GDString();
    }

    public function replace_chars(string $keys, int $with): GDString
    {
        return new GDString();
    }

    public function remove_char(int $what): GDString
    {
        return new GDString();
    }

    public function remove_chars(string $chars): GDString
    {
        return new GDString();
    }

    public function reverse(): GDString
    {
        return new GDString();
    }

    public function insert(int $position, string $what): GDString
    {
        return new GDString();
    }

    public function erase(int $position, int $chars = 1): GDString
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

    public function findn(string $what, int $from = 0): int
    {
        return -1;
    }

    public function count(string $what, int $from = 0, int $to = 0): int
    {
        return 0;
    }

    public function countn(string $what, int $from = 0, int $to = 0): int
    {
        return 0;
    }

    public function rfind(string $what, int $from = -1): int
    {
        return -1;
    }

    public function rfindn(string $what, int $from = -1): int
    {
        return -1;
    }

    public function match(string $expr): bool
    {
        return false;
    }

    public function matchn(string $expr): bool
    {
        return false;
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

    public function get_extension(): GDString
    {
        return new GDString();
    }

    public function get_basename(): GDString
    {
        return new GDString();
    }

    public function path_join(string $path): GDString
    {
        return new GDString();
    }

    public function is_absolute_path(): bool
    {
        return false;
    }

    public function is_relative_path(): bool
    {
        return false;
    }

    public function simplify_path(): GDString
    {
        return new GDString();
    }

    public function get_base_dir(): GDString
    {
        return new GDString();
    }

    public function get_file(): GDString
    {
        return new GDString();
    }

    public function unicode_at(int $at): int
    {
        return 0;
    }

    public function indent(string $prefix): GDString
    {
        return new GDString();
    }

    public function dedent(): GDString
    {
        return new GDString();
    }

    public function hash(): int
    {
        return 0;
    }

    public function md5_text(): GDString
    {
        return new GDString();
    }

    public function sha1_text(): GDString
    {
        return new GDString();
    }

    public function sha256_text(): GDString
    {
        return new GDString();
    }

    public function md5_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function sha1_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function sha256_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function xml_escape(bool $escape_quotes = false): GDString
    {
        return new GDString();
    }

    public function xml_unescape(): GDString
    {
        return new GDString();
    }

    public function uri_encode(): GDString
    {
        return new GDString();
    }

    public function uri_decode(): GDString
    {
        return new GDString();
    }

    public function uri_file_decode(): GDString
    {
        return new GDString();
    }

    public function c_escape(): GDString
    {
        return new GDString();
    }

    public function c_unescape(): GDString
    {
        return new GDString();
    }

    public function json_escape(): GDString
    {
        return new GDString();
    }

    public function validate_node_name(): GDString
    {
        return new GDString();
    }

    public function validate_filename(): GDString
    {
        return new GDString();
    }

    public function is_valid_ascii_identifier(): bool
    {
        return false;
    }

    public function is_valid_unicode_identifier(): bool
    {
        return false;
    }

    public function is_valid_identifier(): bool
    {
        return false;
    }

    public function is_valid_int(): bool
    {
        return false;
    }

    public function is_valid_float(): bool
    {
        return false;
    }

    public function is_valid_hex_number(bool $with_prefix = false): bool
    {
        return false;
    }

    public function is_valid_html_color(): bool
    {
        return false;
    }

    public function is_valid_ip_address(): bool
    {
        return false;
    }

    public function is_valid_filename(): bool
    {
        return false;
    }

    public function to_ascii_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function to_utf8_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function to_utf16_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function to_utf32_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function to_wchar_buffer(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function to_multibyte_char_buffer(string $encoding = ''): PackedByteArray
    {
        return new PackedByteArray();
    }

    public function hex_decode(): PackedByteArray
    {
        return new PackedByteArray();
    }

    public static function num_scientific(float|int $number): GDString
    {
        return new GDString();
    }

    public static function num(float|int $number, int $decimals = -1): GDString
    {
        return new GDString();
    }

    public static function num_int64(int $number, int $base = 10, bool $capitalize_hex = false): GDString
    {
        return new GDString();
    }

    public static function num_uint64(int $number, int $base = 10, bool $capitalize_hex = false): GDString
    {
        return new GDString();
    }

    public static function chr(int $code): GDString
    {
        return new GDString();
    }

    public static function humanize_size(int $size): GDString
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
    public function __construct(GDArray|array|null $from = null)
    {
    }

    public function is_empty(): bool
    {
        return true;
    }

    public function size(): int
    {
        return 0;
    }

    public function clear(): void
    {
    }

    public function hash(): int
    {
        return 0;
    }

    /**
     * @param GDArray<T>|array<int, T> $array
     */
    public function assign(GDArray|array $array): void
    {
    }

    /**
     * @return T
     */
    public function get(int $index): mixed
    {
        return null;
    }

    /**
     * @param T $value
     */
    public function set(int $index, mixed $value): void
    {
    }

    /**
     * @param T $value
     */
    public function push_back(mixed $value): void
    {
    }

    /**
     * @param T $value
     */
    public function push_front(mixed $value): void
    {
    }

    /**
     * @param T $value
     */
    public function append(mixed $value): void
    {
    }

    /**
     * @param GDArray<T>|array<int, T> $array
     */
    public function append_array(GDArray|array $array): void
    {
    }

    public function resize(int $size): int
    {
        return 0;
    }

    /**
     * @param T $value
     */
    public function insert(int $position, mixed $value): int
    {
        return 0;
    }

    public function remove_at(int $position): void
    {
    }

    /**
     * @param T $value
     */
    public function fill(mixed $value): void
    {
    }

    /**
     * @param T $value
     */
    public function erase(mixed $value): void
    {
    }

    /**
     * @return T|null
     */
    public function front(): mixed
    {
        return null;
    }

    /**
     * @return T|null
     */
    public function back(): mixed
    {
        return null;
    }

    /**
     * @return T|null
     */
    public function pick_random(): mixed
    {
        return null;
    }

    /**
     * @param T $what
     */
    public function find(mixed $what, int $from = 0): int
    {
        return -1;
    }

    /**
     * @param callable(T): bool $method
     */
    public function find_custom(callable $method, int $from = 0): int
    {
        return -1;
    }

    /**
     * @param T $what
     */
    public function rfind(mixed $what, int $from = -1): int
    {
        return -1;
    }

    /**
     * @param callable(T): bool $method
     */
    public function rfind_custom(callable $method, int $from = -1): int
    {
        return -1;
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
     * @return T|null
     */
    public function pop_at(int $position): mixed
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

    public function sort(): void
    {
    }

    /**
     * @param callable(T, T): bool $func
     */
    public function sort_custom(callable $func): void
    {
    }

    public function shuffle(): void
    {
    }

    /**
     * @param T $value
     */
    public function bsearch(mixed $value, bool $before = true): int
    {
        return 0;
    }

    /**
     * @param T $value
     * @param callable(T, T): bool $func
     */
    public function bsearch_custom(mixed $value, callable $func, bool $before = true): int
    {
        return 0;
    }

    public function reverse(): void
    {
    }

    /**
     * @return static
     */
    public function duplicate(bool $deep = false): static
    {
        return $this;
    }

    /**
     * @return static
     */
    public function duplicate_deep(int $deep_subresources_mode = 1): static
    {
        return $this;
    }

    /**
     * @return static
     */
    public function slice(int $begin, int $end = 2147483647, int $step = 1, bool $deep = false): static
    {
        return $this;
    }

    /**
     * @param callable(T): bool $fn
     * @return static
     */
    public function filter(callable $fn): static
    {
        return $this;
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

    /**
     * @return T|null
     */
    public function max(): mixed
    {
        return null;
    }

    /**
     * @return T|null
     */
    public function min(): mixed
    {
        return null;
    }

    public function is_typed(): bool
    {
        return false;
    }

    public function is_same_typed(GDArray|array $array): bool
    {
        return false;
    }

    public function get_typed_builtin(): int
    {
        return 0;
    }

    public function get_typed_class_name(): string
    {
        return '';
    }

    public function get_typed_script(): mixed
    {
        return null;
    }

    public function make_read_only(): void
    {
    }

    public function is_read_only(): bool
    {
        return false;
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
    public function __construct(GDDictionary|array|null $from = null)
    {
    }

    public function is_empty(): bool
    {
        return true;
    }

    public function size(): int
    {
        return 0;
    }

    public function clear(): void
    {
    }

    /**
     * @param GDDictionary<K, V>|array<K, V> $dictionary
     */
    public function assign(GDDictionary|array $dictionary): void
    {
    }

    public function sort(): void
    {
    }

    /**
     * @param GDDictionary<K, V>|array<K, V> $dictionary
     */
    public function merge(GDDictionary|array $dictionary, bool $overwrite = false): void
    {
    }

    /**
     * @param GDDictionary<K, V>|array<K, V> $dictionary
     * @return static
     */
    public function merged(GDDictionary|array $dictionary, bool $overwrite = false): static
    {
        return $this;
    }

    /**
     * @param K $key
     */
    public function has(mixed $key): bool
    {
        return false;
    }

    /**
     * @param GDArray<K>|array<int, K> $keys
     */
    public function has_all(GDArray|array $keys): bool
    {
        return false;
    }

    /**
     * @param V $value
     * @return K|null
     */
    public function find_key(mixed $value): mixed
    {
        return null;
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
     * @param K $key
     * @param V $default
     * @return V
     */
    public function get_or_add(mixed $key, mixed $default = null): mixed
    {
        return $default;
    }

    /**
     * @param K $key
     * @param V $value
     */
    public function set(mixed $key, mixed $value): bool
    {
        return true;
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

    public function hash(): int
    {
        return 0;
    }

    /**
     * @return static
     */
    public function duplicate(bool $deep = false): static
    {
        return $this;
    }

    /**
     * @return static
     */
    public function duplicate_deep(int $deep_subresources_mode = 1): static
    {
        return $this;
    }

    public function is_typed(): bool
    {
        return false;
    }

    public function is_typed_key(): bool
    {
        return false;
    }

    public function is_typed_value(): bool
    {
        return false;
    }

    public function is_same_typed(GDDictionary|array $dictionary): bool
    {
        return false;
    }

    public function is_same_typed_key(GDDictionary|array $dictionary): bool
    {
        return false;
    }

    public function is_same_typed_value(GDDictionary|array $dictionary): bool
    {
        return false;
    }

    public function get_typed_key_builtin(): int
    {
        return 0;
    }

    public function get_typed_value_builtin(): int
    {
        return 0;
    }

    public function get_typed_key_class_name(): string
    {
        return '';
    }

    public function get_typed_value_class_name(): string
    {
        return '';
    }

    public function get_typed_key_script(): mixed
    {
        return null;
    }

    public function get_typed_value_script(): mixed
    {
        return null;
    }

    public function make_read_only(): void
    {
    }

    public function is_read_only(): bool
    {
        return false;
    }

    public function recursive_equal(GDDictionary|array $dictionary, int $recursion_count): bool
    {
        return false;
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
