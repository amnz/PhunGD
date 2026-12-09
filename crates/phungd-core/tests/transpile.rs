use phungd_core::{
    GodotApi, GodotTypeIndex, SymbolTable, transpile, transpile_with_symbols, write_split_php_stubs,
};

#[test]
fn transpiles_stats_manager_phun() {
    let source = include_str!("../../../scripts/stats_manager.phun");
    let gd = transpile(source).expect("stats_manager.phun should transpile cleanly");

    assert!(gd.starts_with("class_name StatsManager\nextends RefCounted\n"));
    assert!(gd.contains("const SAVE_PATH: String = \"user://mogudoku_stats.json\""));
    assert!(gd.contains("const TOTAL_STAGES: int = 30"));
    assert!(gd.contains("const DAILY_RADIUS: int = 4"));
    assert!(gd.contains("\"hex_sizes\": {}"));
    assert!(gd.contains("\"hex_stages\": {}"));
    assert!(gd.contains("\"hex_daily\": {}"));
    assert!(gd.contains("func get_setting(key: String, default_val):"));
    assert!(gd.contains("return self.data[\"settings\"].get(key, default_val)"));
    assert!(gd.contains("static func get_stage_radius(stage_id: int) -> int:"));
    assert!(gd.contains("if stage_id <= 3:"));
    assert!(gd.contains("elif stage_id <= 12:"));
    assert!(gd.contains("static func get_days_in_month(year: int, month: int) -> int:"));
    assert!(gd.contains("match month:"));
    assert!(gd.contains("4, 6, 9, 11:"));
    assert!(gd.contains("for day_back in range(start_offset, 3650):"));
    assert!(gd.contains("\"%04d-%02d-%02d\" % [year, month, day]"));
    assert!(gd.contains("date_key.split(\"-\")"));
    assert!(gd.contains("var file: FileAccess = FileAccess.open(SAVE_PATH, FileAccess.READ)"));
    assert!(gd.contains("var text: String = file.get_as_text()"));
    assert!(gd.contains("var parsed = JSON.parse_string(text)"));
    assert!(gd.contains("var st: Dictionary = self.get_hex_stats(radius)"));
    assert!(gd.contains("var prev_best: float = float(st.get(\"best_time\", -1.0))"));
    assert!(gd.contains("var is_new_best: bool = prev_best < 0.0 or elapsed < prev_best"));
    assert!(gd.contains("var diff: float = elapsed - prev_best if prev_best >= 0.0 else 0.0"));
    assert!(gd.contains("var parts: PackedStringArray = date_key.split(\"-\")"));
    assert!(gd.contains("var prefix: String = \"%04d-%02d-\" % [year, month]"));
    assert!(gd.contains("var mins: int = int(sec) / 60"));
    assert!(gd.contains("var rem: float = sec - float(mins * 60)"));
    assert!(gd.contains("for section_key: String in [\"hex_sizes\", \"hex_stages\", \"hex_daily\", \"sizes\", \"stages\", \"daily\"]:"));
    assert!(gd.contains("str(k).begins_with(prefix)"));
    assert!(gd.contains("int(sec) / 60"));
}

#[test]
fn transpiles_attributes_and_property_hooks() {
    let src = r#"<?php
#[Tool]
class Player extends Node
{
    #[Preload('res://scenes/cell.tscn')]
    private const PackedScene CELL_SCENE;

    #[Export]
    #[ExportRange(0, 100)]
    public private(set) int $hp = 100 {
        get => $this->hp;
        set => $this->hp = $value;
    }

    #[OnReady('%ScoreLabel')]
    private Label $scoreLabel;

    /** @var GDArray<int> */
    public GDArray $scores;

    /** @var GDDictionary<string, int> */
    public GDDictionary $map;

    #[Signal]
    public function cleared(int $stageId): void {}

    public function _ready(): void
    {
        parent::_ready();
    }
}
"#;
    let gd = transpile(src).expect("should transpile attributes and hooks");
    assert!(gd.starts_with("@tool\nclass_name Player\nextends Node\n"));
    assert!(gd.contains("const CELL_SCENE: PackedScene = preload(\"res://scenes/cell.tscn\")"));
    assert!(gd.contains("@export\n@export_range(0, 100)\nvar hp: int = 100:\n\tget:\n\t\treturn self.hp\n\tset(value):\n\t\tself.hp = value\n"));
    assert!(gd.contains("@onready var scoreLabel: Label = %ScoreLabel"));
    assert!(gd.contains("var scores: Array[int]"));
    assert!(gd.contains("var map: Dictionary[String, int]"));
    assert!(gd.contains("signal cleared(stageId: int)"));
    assert!(gd.contains("super._ready()"));
}

#[test]
fn transpiles_functional_features_and_helpers() {
    let src = r#"<?php
class Demo extends Node
{
    public function run(): void
    {
        $cb = $this->onHit(...);
        $partial = $this->add(10, ?);
        $piped = 5 |> $this->add(?, 2) |> $this->mul(?, 3);
        $s = node('Sprite2D');
        $u = unique_node('ScoreLabel');
        $sn = sname('ui_accept');
        $np = npath('Player/Sprite');
        $sum = collect([1, 2, 3])->sum();
        $names = $items->pluck('name');
        $items->each(fn($x) => $this->handle($x));
        await($this->ready);
    }
}
"#;
    let gd = transpile(src).expect("should transpile functional syntax and helpers");
    assert!(gd.contains("var cb: Callable = self.onHit"));
    assert!(gd.contains("var partial: Callable = (func(__p0): return self.add(10, __p0))"));
    assert!(gd.contains("var piped = self.mul(self.add(5, 2), 3)"));
    assert!(gd.contains("var s = $Sprite2D"));
    assert!(gd.contains("var u = %ScoreLabel"));
    assert!(gd.contains("var sn: StringName = &\"ui_accept\""));
    assert!(gd.contains("var np: NodePath = ^\"Player/Sprite\""));
    assert!(gd.contains("var sum: float = float([1, 2, 3].reduce(func(__acc, __x): return __acc + float(__x), 0.0))"));
    assert!(gd.contains("var names: Array = items.map(func(__x): return __x.get(\"name\"))"));
    assert!(gd.contains("for __item in items:\n\t\t(func(x): return self.handle(x)).call(__item)"));
    assert!(gd.contains("await self.ready"));
}

#[test]
fn local_var_type_inference_and_explicit_var_doc() {
    let src = r#"<?php
class TypingDemo extends RefCounted
{
    public function helper(): int
    {
        return 42;
    }

    public function test(float $sec): void
    {
        $a = 10;
        $b = $this->helper();
        $c = $a + $b;
        /** @var mixed $dyn */
        $dyn = 10;
        /** @var ?FileAccess $f */
        $f = FileAccess::open('user://a.txt', FileAccess::READ);
        $unknown = JSON::parse_string('{}');
    }
}
"#;
    let gd = transpile(src).expect("should transpile typing demo");
    assert!(gd.contains("var a: int = 10"));
    assert!(gd.contains("var b: int = self.helper()"));
    assert!(gd.contains("var c: int = a + b"));
    assert!(gd.contains("var dyn = 10"));
    assert!(gd.contains("var f: FileAccess = FileAccess.open(\"user://a.txt\", FileAccess.READ)"));
    assert!(gd.contains("var unknown = JSON.parse_string(\"{}\")"));
}

#[test]
fn rejects_forbidden_php_features() {
    let loose_eq = "<?php class A { public function f(int $a): bool { return $a == 1; } }";
    assert!(transpile(loose_eq).is_err());

    let try_catch = "<?php class A { public function f(): void { try {} catch (E $e) {} } }";
    assert!(transpile(try_catch).is_err());

    let by_ref = "<?php class A { public function f(int &$a): void {} }";
    assert!(transpile(by_ref).is_err());

    let ns = "<?php namespace Foo; class A {}";
    assert!(transpile(ns).is_err());

    let str_fn = "<?php class A { public function f(string $s): bool { return str_starts_with($s, 'a'); } }";
    assert!(transpile(str_fn).is_err());

    let explode_fn = "<?php class A { public function f(string $s): GDArray { return explode('-', $s); } }";
    assert!(transpile(explode_fn).is_err());

    let strlen_fn = "<?php class A { public function f(string $s): int { return strlen($s); } }";
    assert!(transpile(strlen_fn).is_err());

    let array_fn = "<?php class A { public function f(GDArray $a): GDArray { return array_map(fn($x) => $x, $a); } }";
    assert!(transpile(array_fn).is_err());

    let count_fn = "<?php class A { public function f(GDArray $a): int { return count($a); } }";
    assert!(transpile(count_fn).is_err());
}

#[test]
fn transpiles_str_helper_zero_cost_and_cast() {
    let src = r#"<?php
class StrDemo extends RefCounted
{
    public function run(string $s, mixed $v): void
    {
        $parts = str($s)->split('-');
        $clean = str($s)->strip_edges()->to_lower();
        $ok = str($v)->begins_with('pre_');
        $len = str('hello')->length();
        $fmt = sprintf('%s:%d', $s, $len);
        $q = intdiv($len, 2);
    }
}
"#;
    let gd = transpile(src).expect("should transpile str() helper");
    assert!(gd.contains("var parts: PackedStringArray = s.split(\"-\")"));
    assert!(gd.contains("var clean: String = s.strip_edges().to_lower()"));
    assert!(gd.contains("var ok: bool = str(v).begins_with(\"pre_\")"));
    assert!(gd.contains("var len: int = \"hello\".length()"));
    assert!(gd.contains("var fmt: String = \"%s:%d\" % [s, len]"));
    assert!(gd.contains("var q: int = int(len) / 2"));
}

#[test]
fn transpiles_interfaces_with_type_erasure_and_static_checks() {
    let elem_src = include_str!("../../../scripts/damage_element.phun");
    let iface_src = include_str!("../../../scripts/damageable.phun");
    let trait_src = include_str!("../../../scripts/has_health.phun");
    let dummy_src = include_str!("../../../scripts/training_dummy.phun");
    let combat_src = include_str!("../../../scripts/combat_resolver.phun");

    let mut symbols = SymbolTable::new();
    symbols.register_source(elem_src).unwrap();
    symbols.register_source(iface_src).unwrap();
    symbols.register_source(trait_src).unwrap();
    symbols.register_source(dummy_src).unwrap();
    symbols.register_source(combat_src).unwrap();

    // Interface and Trait themselves are erased to empty output (zero runtime cost)
    let iface_gd = transpile_with_symbols(iface_src, &symbols).expect("interface should transpile");
    assert!(iface_gd.is_empty());
    let trait_gd = transpile_with_symbols(trait_src, &symbols).expect("trait should transpile");
    assert!(trait_gd.is_empty());

    // Implementing class inlines `HasHealth` trait, satisfies `Damageable`, and strips `implements`
    let dummy_gd = transpile_with_symbols(dummy_src, &symbols).expect("dummy should transpile");
    assert!(dummy_gd.starts_with("class_name TrainingDummy\nextends RefCounted\n"));
    assert!(!dummy_gd.contains("implements"));
    assert!(dummy_gd.contains("@export\nvar max_hp: float = 100.0"));
    assert!(dummy_gd.contains("var hp: float = 100.0"));
    assert!(dummy_gd.contains("signal hp_changed(current: float, max: float)"));
    assert!(dummy_gd.contains("func heal(amount: float) -> void:"));
    assert!(dummy_gd.contains("func is_alive() -> bool:"));

    // Consumer erases `Damageable` param to `Object`, infers return type, and expands `instanceof`
    let combat_gd = transpile_with_symbols(combat_src, &symbols).expect("combat should transpile");
    assert!(combat_gd.contains("func strike(target: Object, raw_damage: float, elem: DamageElement.Type) -> float:"));
    assert!(combat_gd.contains("var dealt: float = target.take_damage(raw_damage, elem)"));
    assert!(combat_gd.contains("if (candidate != null and candidate.has_method(\"take_damage\") and candidate.has_method(\"is_alive\") and candidate.has_method(\"get_display_name\")):"));

    // Missing required method fails at transpile time
    let broken_class = r#"<?php
class BrokenDummy extends RefCounted implements Damageable
{
    public function is_alive(): bool { return false; }
}
"#;
    let err = transpile_with_symbols(broken_class, &symbols).unwrap_err();
    assert!(err.message.contains("take_damage"));

    // Extended interface chain verification + class `instanceof` -> `is`
    let parent_iface = "<?php interface Identifiable { public function get_id(): int; }";
    let child_iface = "<?php interface NamedEntity extends Identifiable { public function get_name(): string; }";
    let mut s2 = SymbolTable::new();
    s2.register_source(parent_iface).unwrap();
    s2.register_source(child_iface).unwrap();

    let missing_parent_method = "<?php class Bad implements NamedEntity { public function get_name(): string { return ''; } }";
    let err2 = transpile_with_symbols(missing_parent_method, &s2).unwrap_err();
    assert!(err2.message.contains("get_id"));

    let class_is = "<?php class Check { public function is_node(mixed $x): bool { return $x instanceof Node; } }";
    let class_is_gd = transpile_with_symbols(class_is, &s2).unwrap();
    assert!(class_is_gd.contains("return x is Node"));
}

#[test]
fn transpiles_string_interpolation() {
    let src = r#"<?php
class InterpDemo extends RefCounted
{
    public int $hp = 80;
    public int $max_hp = 100;

    public function status(string $name, GDArray $tags): string
    {
        $simple = "Name: $name";
        $complex = "HP: {$this->hp}/{$this->max_hp} (100% ready!)";
        $indexed = "Tag0: {$tags[0]}";
        $escaped = "Price: \$50";
        $single = 'Literal $name';
        $chained = str("hi $name")->to_upper();
        return "$simple | $complex | $indexed | $escaped | $single | $chained";
    }
}
"#;
    let gd = transpile(src).expect("should transpile interpolated strings");
    assert!(gd.contains("var simple: String = \"Name: %s\" % [name]"));
    assert!(gd.contains("var complex: String = \"HP: %s/%s (100%% ready!)\" % [self.hp, self.max_hp]"));
    assert!(gd.contains("var indexed: String = \"Tag0: %s\" % [tags[0]]"));
    assert!(gd.contains("var escaped: String = \"Price: $50\""));
    assert!(gd.contains("var single: String = \"Literal $name\""));
    assert!(gd.contains("var chained: String = (\"hi %s\" % [name]).to_upper()"));
}

#[test]
fn transpiles_multiline_closure_and_sugar_syntax() {
    let src = r#"<?php
#[Icon('res://icon.svg')]
class Unit extends Node
{
    #[ExportGroup('Stats')]
    #[ExportFlags('Fire', 'Ice')]
    public int $flags = 0;

    #[ExportSubgroup('Assets')]
    #[ExportFile('*.tscn')]
    public string $scene_path = '';

    #[ExportDir]
    public string $save_dir = '';

    #[ExportMultiline]
    public string $bio = '';

    #[ExportColorNoAlpha]
    public Color $tint;

    #[ExportNodePath('Node2D')]
    public NodePath $target_path;

    public function __construct(
        #[Export]
        public private(set) int $hp = 100,
        private string $label = 'Unit',
    ) {
    }

    #[Rpc('any_peer', 'call_local')]
    public function sync_hp(int $new_hp): void
    {
        $this->hp = $new_hp;
    }

    public function run(int $bonus): GDArray
    {
        $out = collect();
        $calc = function (int $x) use ($bonus): int {
            $tmp = $x + $bonus;
            return $tmp * 2;
        };
        for ($i = 0; $i < 3; ++$i) {
            $out[] = $calc($i);
        }
        ++$this->hp;
        return $out;
    }
}
"#;
    let gd = transpile(src).expect("should transpile multiline closure and sugar");
    assert!(gd.starts_with("@icon(\"res://icon.svg\")\nclass_name Unit\nextends Node\n"));
    assert!(gd.contains("@export_group(\"Stats\")\n@export_flags(\"Fire\", \"Ice\")\nvar flags: int = 0"));
    assert!(gd.contains("@export_subgroup(\"Assets\")\n@export_file(\"*.tscn\")\nvar scene_path: String = \"\""));
    assert!(gd.contains("@export_dir\nvar save_dir: String = \"\""));
    assert!(gd.contains("@export_multiline\nvar bio: String = \"\""));
    assert!(gd.contains("@export_color_no_alpha\nvar tint: Color"));
    assert!(gd.contains("@export_node_path(\"Node2D\")\nvar target_path: NodePath"));
    // Constructor property promotion
    assert!(gd.contains("@export\nvar hp: int = 100"));
    assert!(gd.contains("var label: String = \"Unit\""));
    assert!(gd.contains("func _init(hp: int = 100, label: String = \"Unit\"):\n\tself.hp = hp\n\tself.label = label\n"));
    assert!(gd.contains("@rpc(\"any_peer\", \"call_local\")\nfunc sync_hp(new_hp: int) -> void:"));
    // Multiline closure, prefix ++, $out[] = ...
    assert!(gd.contains("var calc: Callable = func(x: int) -> int:\n\t\tvar tmp: int = x + bonus\n\t\treturn tmp * 2"));
    assert!(gd.contains("for i in range(0, 3):\n\t\tout.append(calc.call(i))"));
    assert!(gd.contains("self.hp += 1"));

    // Reference capture in `use (&$x)` is forbidden
    let bad_use = "<?php class A { public function f(int $x): void { $c = function () use (&$x): void {}; } }";
    assert!(transpile(bad_use).is_err());
}

#[test]
fn rejects_gdscript_reserved_variable_names() {
    let reserved_local = "<?php class A { public function f(): void { $match = 1; } }";
    let err = transpile(reserved_local).unwrap_err();
    assert!(err.message.contains("match"));

    let reserved_param = "<?php class A { public function f(int $pass): void {} }";
    assert!(transpile(reserved_param).is_err());

    let reserved_prop = "<?php class A { public int $signal = 0; }";
    assert!(transpile(reserved_prop).is_err());
}

#[test]
fn enforces_cross_class_visibility_checks() {
    let base_src = r#"<?php
class Account extends RefCounted
{
    public private(set) int $balance = 100;
    public readonly string $id;
    protected int $internal_code = 7;
    private string $secret = 'xyz';

    private function audit(): void {}
    protected function reset_code(): void {}
}
"#;
    let sub_src = r#"<?php
class SavingsAccount extends Account
{
    public function inspect(Account $other): int
    {
        $other->reset_code();
        return $other->internal_code + $other->balance;
    }
}
"#;
    let outsider_read_private = r#"<?php
class Outsider extends RefCounted
{
    public function leak(Account $acc): string
    {
        return $acc->secret;
    }
}
"#;
    let outsider_write_private_set = r#"<?php
class Outsider extends RefCounted
{
    public function hack(Account $acc): void
    {
        $acc->balance = 999999;
    }
}
"#;
    let outsider_call_private = r#"<?php
class Outsider extends RefCounted
{
    public function hack(Account $acc): void
    {
        $acc->audit();
    }
}
"#;
    let outsider_read_protected = r#"<?php
class Outsider extends RefCounted
{
    public function peek(Account $acc): int
    {
        return $acc->internal_code;
    }
}
"#;
    let outsider_write_readonly = r#"<?php
class Outsider extends RefCounted
{
    public function mutate(Account $acc): void
    {
        $acc->id = 'abc';
    }
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.register_source(base_src).unwrap();
    symbols.register_source(sub_src).unwrap();

    // Subclass accessing protected & reading public private(set) is allowed
    assert!(transpile_with_symbols(sub_src, &symbols).is_ok());

    // Outsider violations must fail
    assert!(transpile_with_symbols(outsider_read_private, &symbols).is_err());
    assert!(transpile_with_symbols(outsider_write_private_set, &symbols).is_err());
    assert!(transpile_with_symbols(outsider_call_private, &symbols).is_err());
    assert!(transpile_with_symbols(outsider_read_protected, &symbols).is_err());
    assert!(transpile_with_symbols(outsider_write_readonly, &symbols).is_err());
}

#[test]
fn transpiles_traits_nested_override_and_conflict_detection() {
    let base_trait = r#"<?php
trait Timestamped
{
    public int $created_at = 0;
    public function touch(int $now): void { $this->created_at = $now; }
}
"#;
    let composed_trait = r#"<?php
trait Auditable
{
    use Timestamped;
    public function describe(): string { return "auditable"; }
}
"#;
    let conflicting_trait = r#"<?php
trait Printable
{
    public function describe(): string { return "printable"; }
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.register_source(base_trait).unwrap();
    symbols.register_source(composed_trait).unwrap();
    symbols.register_source(conflicting_trait).unwrap();

    // Nested trait + class overriding a method resolves cleanly
    let ok_class = r#"<?php
class Record extends RefCounted
{
    use Auditable, Printable;

    public function describe(): string
    {
        return "custom";
    }
}
"#;
    let gd = transpile_with_symbols(ok_class, &symbols).expect("class override resolves collision");
    assert!(gd.contains("var created_at: int = 0"));
    assert!(gd.contains("func touch(now: int) -> void:"));
    assert!(gd.contains("return \"custom\""));
    assert!(!gd.contains("return \"auditable\""));
    assert!(!gd.contains("return \"printable\""));

    // Unresolved collision between two traits must error
    let conflict_class = r#"<?php
class BadRecord extends RefCounted
{
    use Auditable, Printable;
}
"#;
    let err = transpile_with_symbols(conflict_class, &symbols).unwrap_err();
    assert!(err.message.contains("describe"));

    // Missing trait must error
    let missing_class = "<?php class X extends RefCounted { use NonExistentTrait; }";
    let err2 = transpile_with_symbols(missing_class, &symbols).unwrap_err();
    assert!(err2.message.contains("NonExistentTrait"));
}

#[test]
fn infers_external_godot_api_types_without_var_annotations() {
    let index_json = r#"{
        "godot_version": "Godot Engine v4.7.stable",
        "parents": { "FileAccess": "RefCounted", "Time": "GDObject", "JSON": "Resource" },
        "utilities": { "lerpf": "float", "typeof": "int" },
        "props": { "Vector2": { "x": "float", "y": "float" } },
        "methods": {
            "FileAccess": { "open": "FileAccess", "get_as_text": "string" },
            "Time": {
                "get_date_dict_from_system": "GDDictionary",
                "get_unix_time_from_datetime_dict": "int"
            }
        }
    }"#;
    let index = GodotTypeIndex::from_json(index_json).expect("should parse godot_api_types.json");

    let mut symbols = SymbolTable::new();
    symbols.load_godot_type_index(&index);

    // No @var annotations on any local variable — types come straight from GodotTypeIndex!
    let src = r#"<?php
class ApiInferenceDemo extends RefCounted
{
    public function demo(Vector2 $pos): void
    {
        $file = FileAccess::open('user://save.json', FileAccess::READ);
        if ($file === null) {
            return;
        }
        $text = $file->get_as_text();
        $parsed = JSON::parse_string($text);
        $d = Time::get_date_dict_from_system();
        $unix = Time::get_unix_time_from_datetime_dict($d);
        $smooth = lerpf(0.0, 10.0, 0.5);
        $px = $pos->x;
    }
}
"#;
    let gd = transpile_with_symbols(src, &symbols).expect("should transpile with GodotTypeIndex");
    assert!(gd.contains("var file: FileAccess = FileAccess.open(\"user://save.json\", FileAccess.READ)"));
    assert!(gd.contains("var text: String = file.get_as_text()"));
    // JSON.parse_string returns Variant -> intentionally untyped!
    assert!(gd.contains("var parsed = JSON.parse_string(text)"));
    assert!(gd.contains("var d: Dictionary = Time.get_date_dict_from_system()"));
    assert!(gd.contains("var unix: int = Time.get_unix_time_from_datetime_dict(d)"));
    assert!(gd.contains("var smooth: float = lerpf(0.0, 10.0, 0.5)"));
    assert!(gd.contains("var px: float = pos.x"));
}

#[test]
fn parses_mini_extension_api_and_generates_php_stubs() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "global_constants": [ { "name": "MY_CONST", "value": 42 } ],
        "global_enums": [ { "name": "Error", "values": [ { "name": "OK", "value": 0 } ] } ],
        "utility_functions": [
            { "name": "lerpf", "return_type": "float", "is_vararg": false, "arguments": [
                { "name": "from", "type": "float" },
                { "name": "to", "type": "float" },
                { "name": "weight", "type": "float" }
            ]},
            { "name": "print", "is_vararg": true, "arguments": [] }
        ],
        "builtin_classes": [
            { "name": "Vector2", "members": [{ "name": "x", "type": "float" }], "methods": [
                { "name": "length", "return_type": "float", "is_static": false, "is_vararg": false }
            ]}
        ],
        "singletons": [ { "name": "Time", "type": "Time" } ],
        "classes": [
            { "name": "Object", "methods": [] },
            { "name": "Time", "inherits": "Object", "methods": [
                { "name": "get_ticks_msec", "is_static": false, "is_vararg": false, "return_value": { "type": "int" } }
            ]}
        ]
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("mini extension_api should parse");
    let stubs = api.generate_php_stubs();
    assert!(stubs.contains("const MY_CONST = 42;"));
    assert!(stubs.contains("const OK = 0;"));
    assert!(stubs.contains("function lerpf(float|int $from, float|int $to, float|int $weight): float {}"));
    // PHP keyword `print` must be skipped in PHP stubs
    assert!(!stubs.contains("function print("));
    // `Object` mapped to `GDObject`, singleton `Time` method becomes `static`
    assert!(stubs.contains("class GDObject {"));
    assert!(stubs.contains("class Time extends GDObject {"));
    assert!(stubs.contains("public static function get_ticks_msec(): int {}"));

    // Round-trip compact type index
    let idx = api.to_type_index();
    let roundtrip = GodotTypeIndex::from_json(&idx.to_json()).unwrap();
    assert_eq!(roundtrip.utilities.get("lerpf").map(String::as_str), Some("float"));
    assert_eq!(
        roundtrip.methods.get("Time").and_then(|m| m.get("get_ticks_msec")).map(String::as_str),
        Some("int")
    );
}

#[test]
fn transpiles_enum_and_cross_file_references_with_pipes_and_closure_pfa() {
    let elem_src = include_str!("../../../scripts/damage_element.phun");
    let calc_src = include_str!("../../../scripts/damage_calculator.phun");

    let mut symbols = SymbolTable::new();
    symbols.register_source(elem_src).expect("should register enum");
    symbols.register_source(calc_src).expect("should register calculator");

    let elem_gd = transpile_with_symbols(elem_src, &symbols).expect("enum should transpile");
    assert!(elem_gd.contains("class_name DamageElement\nextends RefCounted\n"));
    assert!(elem_gd.contains("enum Type {\n\tPhysical = 0,\n\tFire = 1,\n\tIce = 2,\n\tLightning = 3,\n\tPoison = 4,\n}"));
    assert!(elem_gd.contains("const Fire := Type.Fire"));

    let calc_gd = transpile_with_symbols(calc_src, &symbols).expect("calculator should transpile");
    assert!(calc_gd.contains("var default_element: DamageElement.Type = DamageElement.Physical"));
    assert!(calc_gd.contains("func get_element_label(elem: DamageElement.Type) -> String:"));
    assert!(calc_gd.contains("match elem:"));
    assert!(calc_gd.contains("DamageElement.Lightning, DamageElement.Ice:"));
    assert!(calc_gd.contains("var mul: Callable = func(v: float, rate: float) -> float: return v * rate"));
    assert!(calc_gd.contains("var apply_crit: Callable = (func(__p0): return mul.call(__p0, crit_rate))"));
    assert!(calc_gd.contains("clamp_damage(apply_defense.call(apply_crit.call(self.apply_element_mod(base_damage, elem, weakness, resist)), defense), 1.0, MAX_DAMAGE)"));
    assert!(calc_gd.contains("(func(__c0): return (func(__p0): return scale.call(__p0, buff_rate, __c0))).call(self.get_bonus_flat(elem))"));
    assert!(calc_gd.contains("return (func(__p0, __p1): return combo.call(__p0, __p1, base_bonus))"));
}

#[test]
fn transpiles_builtin_value_types_with_new_and_legacy_syntax() {
    let src = r#"<?php
class HexGrid extends Node2D
{
    public const array DIRS = [new Vector2i(-1, 0), new Vector2i(1, 0)];
    public Color $accent = new Color('#8FD18E');
    public ?Vector2i $hovered = null;

    public function offset(Vector2 $delta = new Vector2(0.0, 0.0)): Vector2
    {
        $pos = new Vector2(1.0, 2.0);
        $tinted = new Color('#8FD18E', 0.5);
        $pts = new PackedVector2Array([$pos]);
        $np = new NodePath('Player/Sprite');
        $sn = new StringName('ui_accept');
        $legacy = Vector2i(3, 4);
        $node = new Node2D();
        $zero = Vector2::ZERO;
        $sum_x = ($pos + $delta)->x;
        return $pos + $delta;
    }
}
"#;
    let gd = transpile(src).expect("builtin value types with `new` should transpile cleanly");
    assert!(gd.contains("const DIRS = [Vector2i(-1, 0), Vector2i(1, 0)]"));
    assert!(gd.contains("var accent: Color = Color(\"#8FD18E\")"));
    // Nullable Godot value type erases to Variant so `= null` is valid in GDScript 4
    assert!(gd.contains("var hovered = null"));
    assert!(gd.contains("func offset(delta: Vector2 = Vector2(0.0, 0.0)) -> Vector2:"));
    assert!(gd.contains("var pos: Vector2 = Vector2(1.0, 2.0)"));
    assert!(gd.contains("var tinted: Color = Color(\"#8FD18E\", 0.5)"));
    assert!(gd.contains("var pts: PackedVector2Array = PackedVector2Array([pos])"));
    assert!(gd.contains("var np: NodePath = NodePath(\"Player/Sprite\")"));
    assert!(gd.contains("var sn: StringName = StringName(\"ui_accept\")"));
    // Backward compatibility: legacy function-call syntax still emits `Vector2i(3, 4)`
    assert!(gd.contains("var legacy: Vector2i = Vector2i(3, 4)"));
    // Engine classes still emit `.new(...)`
    assert!(gd.contains("var node: Node2D = Node2D.new()"));
    assert!(gd.contains("var zero: Vector2 = Vector2.ZERO"));
    assert!(gd.contains("var sum_x = (pos + delta).x"));
}

#[test]
fn generates_builtin_constructors_constants_and_split_stubs() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "global_constants": [ { "name": "MY_CONST", "value": 42 } ],
        "utility_functions": [],
        "builtin_classes": [
            {
                "name": "Vector2i",
                "constructors": [
                    { "index": 0 },
                    { "index": 1, "arguments": [{ "name": "from", "type": "Vector2i" }] },
                    { "index": 2, "arguments": [{ "name": "from", "type": "Vector2" }] },
                    { "index": 3, "arguments": [{ "name": "x", "type": "int" }, { "name": "y", "type": "int" }] }
                ],
                "constants": [
                    { "name": "ZERO", "type": "Vector2i", "value": "Vector2i(0, 0)" },
                    { "name": "LEFT", "type": "Vector2i", "value": "Vector2i(-1, 0)" }
                ],
                "enums": [
                    { "name": "Axis", "values": [{ "name": "AXIS_X", "value": 0 }, { "name": "AXIS_Y", "value": 1 }] }
                ],
                "members": [{ "name": "x", "type": "int" }, { "name": "y", "type": "int" }],
                "methods": []
            },
            {
                "name": "Color",
                "constructors": [
                    { "index": 0 },
                    { "index": 1, "arguments": [{ "name": "from", "type": "Color" }] },
                    { "index": 2, "arguments": [{ "name": "code", "type": "String" }] },
                    { "index": 3, "arguments": [{ "name": "code", "type": "String" }, { "name": "alpha", "type": "float" }] },
                    { "index": 4, "arguments": [{ "name": "r", "type": "float" }, { "name": "g", "type": "float" }, { "name": "b", "type": "float" }, { "name": "a", "type": "float" }] }
                ],
                "constants": [
                    { "name": "WHITE", "type": "Color", "value": "Color(1, 1, 1, 1)" }
                ],
                "members": [{ "name": "r", "type": "float" }],
                "methods": []
            },
            {
                "name": "PackedVector2Array",
                "constructors": [
                    { "index": 0 },
                    { "index": 1, "arguments": [{ "name": "from", "type": "PackedVector2Array" }] },
                    { "index": 2, "arguments": [{ "name": "from", "type": "Array" }] }
                ],
                "methods": [
                    { "name": "size", "return_type": "int", "is_static": false, "is_vararg": false },
                    { "name": "count", "return_type": "int", "is_static": false, "is_vararg": false, "arguments": [{ "name": "value", "type": "Vector2" }] },
                    { "name": "resize", "return_type": "int", "is_static": false, "is_vararg": false, "arguments": [{ "name": "new_size", "type": "int" }] },
                    { "name": "to_byte_array", "return_type": "PackedByteArray", "is_static": false, "is_vararg": false }
                ]
            }
        ],
        "singletons": [],
        "classes": [
            { "name": "Object", "methods": [] },
            { "name": "Node", "inherits": "Object", "methods": [] }
        ]
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("should parse mini api");
    let stubs = api.generate_php_stubs();

    // Builtin constructors merged with PHP 8+ union types and optional defaults
    assert!(stubs.contains(
        "public function __construct(Vector2i|Vector2|int|null $x = null, ?int $y = null) {}"
    ));
    assert!(stubs.contains(
        "public function __construct(Color|string|float|int|null $r = null, float|int|null $g = null, float|int|null $b = null, float|int|null $a = null) {}"
    ));
    assert!(stubs.contains(
        "public function __construct(PackedVector2Array|GDArray|array|null $from = null) {}"
    ));

    // Builtin typed constants (PHP-valid `/** @var Type */ public const NAME = null;`) & enum constants
    assert!(stubs.contains("    /** @var Vector2i */\n    public const ZERO = null;"));
    assert!(stubs.contains("    /** @var Vector2i */\n    public const LEFT = null;"));
    assert!(stubs.contains("public const int AXIS_X = 0;"));
    assert!(stubs.contains("    /** @var Color */\n    public const WHITE = null;"));

    // Packed*Array gets @extends GDArray<Vector2>, inherits GDArray methods without redeclaring them, and keeps unique methods
    assert!(stubs.contains("/** @extends GDArray<Vector2> */\nclass PackedVector2Array extends GDArray {"));
    assert!(stubs.contains("public function to_byte_array(): PackedByteArray {}"));
    assert!(!stubs.contains("public function count("));
    assert!(!stubs.contains("public function resize("));

    // TypeIndex roundtrip preserves `builtin_classes`
    let idx = api.to_type_index();
    let rt = GodotTypeIndex::from_json(&idx.to_json()).unwrap();
    assert!(rt.builtin_classes.contains("Vector2i"));
    assert!(rt.builtin_classes.contains("Color"));
    assert!(rt.builtin_classes.contains("PackedVector2Array"));

    // Split stubs output + stale file cleanup
    let split = api.generate_split_php_stubs(64 * 1024);
    assert_eq!(split[0].0, "godot_stubs_builtins.php");
    assert_eq!(split[1].0, "godot_stubs_classes_1.php");
    assert!(split[0].1.contains("class Vector2i {"));
    assert!(split[1].1.contains("class Node extends GDObject {"));

    let tmp_dir = std::env::temp_dir().join(format!("phungd_split_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    std::fs::write(tmp_dir.join("godot_stubs.php"), "stale").unwrap();
    std::fs::write(tmp_dir.join("godot_stubs_classes_99.php"), "stale").unwrap();
    std::fs::write(tmp_dir.join("phungd_stubs.php"), "keep").unwrap();

    let written = write_split_php_stubs(&tmp_dir, "godot_stubs", &split).unwrap();
    assert_eq!(written.len(), 2);
    assert!(!tmp_dir.join("godot_stubs.php").exists());
    assert!(!tmp_dir.join("godot_stubs_classes_99.php").exists());
    assert!(tmp_dir.join("phungd_stubs.php").exists());
    assert!(tmp_dir.join("godot_stubs_builtins.php").exists());
    assert!(tmp_dir.join("godot_stubs_classes_1.php").exists());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn transpiles_static_property_access_and_visibility() {
    let counter_src = r#"<?php
class Counter extends RefCounted
{
    public static bool $_initialized = false;
    public static int $count = 0;
    public private(set) static int $readonly_total = 0;
    private static string $secret = 'hidden';

    public static function ensure_init(): void
    {
        if (!self::$_initialized) {
            self::$_initialized = true;
            self::$count += 1;
        }
        $was_init = self::$_initialized;
        $cur = self::$count;
    }
}
"#;
    let user_src = r#"<?php
class CounterUser extends RefCounted
{
    public function bump(): int
    {
        Counter::$count += 5;
        $n = Counter::$count;
        return $n + Counter::$readonly_total;
    }
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.register_source(counter_src).unwrap();
    symbols.register_source(user_src).unwrap();

    let counter_gd = transpile_with_symbols(counter_src, &symbols).expect("Counter should transpile");
    assert!(counter_gd.contains("static var _initialized: bool = false"));
    assert!(counter_gd.contains("if not _initialized:"));
    assert!(counter_gd.contains("_initialized = true"));
    assert!(counter_gd.contains("count += 1"));
    assert!(counter_gd.contains("var was_init: bool = _initialized"));
    assert!(counter_gd.contains("var cur: int = count"));

    let user_gd = transpile_with_symbols(user_src, &symbols).expect("CounterUser should transpile");
    assert!(user_gd.contains("Counter.count += 5"));
    assert!(user_gd.contains("var n: int = Counter.count"));
    assert!(user_gd.contains("return n + Counter.readonly_total"));

    // Cross-class visibility checks must apply to static properties too
    let bad_read = "<?php class Bad { public function f(): string { return Counter::$secret; } }";
    assert!(transpile_with_symbols(bad_read, &symbols).is_err());

    let bad_write = "<?php class Bad { public function f(): void { Counter::$readonly_total = 99; } }";
    assert!(transpile_with_symbols(bad_write, &symbols).is_err());
}

#[test]
fn allows_php_keywords_as_member_names_while_forbidding_standalone_eval() {
    let src = r#"<?php
class BridgeDemo extends RefCounted
{
    public function run(GDObject $obj): mixed
    {
        $url = JavaScriptBridge::eval('window.location.href');
        $m = $obj->match('*.gd');
        $d = $obj->default();
        $e = $obj->eval('1 + 1');
        return $url;
    }
}
"#;
    let gd = transpile(src).expect("keyword member names like `eval` should transpile");
    assert!(gd.contains("var url = JavaScriptBridge.eval(\"window.location.href\")"));
    assert!(gd.contains("var m = obj.match(\"*.gd\")"));
    assert!(gd.contains("var d = obj.default()"));
    assert!(gd.contains("var e = obj.eval(\"1 + 1\")"));

    // Standalone `eval(...)` statement and expression must remain forbidden
    let bad_stmt = "<?php class Bad { public function f(): void { eval('1+1'); } }";
    assert!(transpile(bad_stmt).is_err());

    let bad_expr = "<?php class Bad { public function f(): mixed { return eval('1+1'); } }";
    assert!(transpile(bad_expr).is_err());
}

#[test]
fn indents_expression_position_match_iife_properly() {
    let src = r#"<?php
class TierDemo extends RefCounted
{
    public function describe(int $radius, string $prefix): string
    {
        $tier = match (true) {
            $radius === 3 => '初級',
            $radius === 4 => '中級',
            default => str($prefix)->to_upper(),
        };

        if ($radius > 0) {
            $code = match ($radius) {
                3 => 'S',
                4 => 'M',
                default => 'L',
            };
        }

        $fn = function (int $x): string {
            $sign = match (true) {
                $x > 0 => 'pos',
                default => 'nonpos',
            };
            return $sign;
        };

        return $tier;
    }
}
"#;
    let gd = transpile(src).expect("expression-position match should transpile cleanly");

    // Top-level method body (indent 1) -> IIFE body at indent 2, return at indent 3, close at indent 1
    assert!(gd.contains(
        "\tvar tier: String = (func():\n\t\tif radius == 3:\n\t\t\treturn \"初級\"\n\t\telif radius == 4:\n\t\t\treturn \"中級\"\n\t\telse:\n\t\t\treturn prefix.to_upper()\n\t).call()\n"
    ));

    // Inside `if` block (indent 2) -> IIFE body at indent 3, patterns at indent 4, return at indent 5, close at indent 2
    assert!(gd.contains(
        "\t\tvar code: String = (func():\n\t\t\tmatch radius:\n\t\t\t\t3:\n\t\t\t\t\treturn \"S\"\n\t\t\t\t4:\n\t\t\t\t\treturn \"M\"\n\t\t\t\t_:\n\t\t\t\t\treturn \"L\"\n\t\t).call()\n"
    ));

    // Inside multiline closure (indent 2) -> IIFE body at indent 3, close at indent 2
    assert!(gd.contains(
        "\t\tvar sign: String = (func():\n\t\t\tif x > 0:\n\t\t\t\treturn \"pos\"\n\t\t\telse:\n\t\t\t\treturn \"nonpos\"\n\t\t).call()\n"
    ));
}

#[test]
fn transpiles_full_gdarray_and_gddictionary_methods() {
    let src = r#"<?php
class Solver extends RefCounted
{
    public function solve(GDArray $nb_list, GDArray $solution, GDArray $f_arr, GDArray $placed, GDDictionary $memo, int $n, int $idx): GDArray
    {
        $nb_list->sort();
        $rc = $solution->resize($n);
        $solution->fill(-1);
        $f_arr->remove_at($idx);
        $copy = $placed->duplicate();
        $memo_copy = $memo->duplicate();
        return $copy;
    }
}
"#;
    let gd = transpile(src).expect("GDArray/GDDictionary standard methods should transpile");
    assert!(gd.contains("nb_list.sort()"));
    assert!(gd.contains("var rc: int = solution.resize(n)"));
    assert!(gd.contains("solution.fill(-1)"));
    assert!(gd.contains("f_arr.remove_at(idx)"));
    assert!(gd.contains("var copy: Array = placed.duplicate()"));
    assert!(gd.contains("var memo_copy: Dictionary = memo.duplicate()"));

    let phungd_stubs = include_str!("../../../stubs/phungd_stubs.php");
    for expected in [
        "public function sort(): void",
        "public function resize(int $size): int",
        "public function fill(mixed $value): void",
        "public function remove_at(int $position): void",
        "public function duplicate(bool $deep = false): static",
        "public function sort_custom(callable $func): void",
        "public function shuffle(): void",
        "public function path_join(string $path): GDString",
    ] {
        assert!(
            phungd_stubs.contains(expected),
            "phungd_stubs.php missing: {expected}"
        );
    }
}

#[test]
fn transpiles_gdscript_builtin_functions_and_stubs() {
    let src = r#"<?php
class Assets extends Node
{
    public ?Texture2D $tex = null;

    public function _ready(): void
    {
        $this->tex = load('res://assets/mole.png');
        $c = Color8(255, 128, 0);
        $ch = char(65);
        $n = len([1, 2, 3]);
        $ok = type_exists('Node2D');
        $rad = PI * 2.0;
        $full = TAU;
    }
}
"#;
    let gd = transpile(src).expect("@GDScript built-ins should transpile cleanly");
    assert!(gd.contains("self.tex = load(\"res://assets/mole.png\")"));
    assert!(gd.contains("var c: Color = Color8(255, 128, 0)"));
    assert!(gd.contains("var ch: String = char(65)"));
    assert!(gd.contains("var n: int = len([1, 2, 3])"));
    assert!(gd.contains("var ok: bool = type_exists(\"Node2D\")"));
    assert!(gd.contains("var rad: float = PI * 2.0"));
    assert!(gd.contains("var full: float = TAU"));

    let phungd_stubs = include_str!("../../../stubs/phungd_stubs.php");
    for expected in [
        "function load(string $path): mixed",
        "function preload(string $path): mixed",
        "const PI = 3.141592653589793;",
        "const TAU = 6.283185307179586;",
        "function Color8(int $r8, int $g8, int $b8, int $a8 = 255): Color",
        "function len(mixed $var): int",
        "function char(int $char): string",
        "function is_instance_of(mixed $value, mixed $type): bool",
        "function type_exists(string|StringName $type): bool",
        "function get_stack(): GDArray",
        "function print_debug(mixed ...$args): void",
    ] {
        assert!(
            phungd_stubs.contains(expected),
            "phungd_stubs.php missing: {expected}"
        );
    }
}

#[test]
fn transpiles_builtin_operator_methods_with_precedence_and_types() {
    let src = r#"<?php
class GridMath extends RefCounted
{
    public function add(int $a, int $b): int
    {
        return $a + $b;
    }

    public function compute(Vector2i $cur, Vector2i $dir, Vector2i $c, Vector2 $v, Color $col, Transform2D $xf): Vector2i
    {
        $nb = $cur->add($dir);
        $prec1 = $cur->add($dir)->mul(2);
        $prec2 = $cur->add($dir->mul(2));
        $prec3 = $cur->sub($dir->sub($c));
        $promoted = $cur->mul(0.5);
        $rem = $cur->mod(3);
        $inv = $dir->neg();
        $neg_sum = $cur->add($dir)->neg();
        $nx = $cur->add($dir)->x;
        $norm = $v->mul(2.0)->normalized();
        $tinted = $col->mul(0.5);
        $transformed = $xf->mul($v);
        $adder = $cur->add(?);
        $piped = $dir |> $cur->add(?);
        // Non-builtin receiver must remain a normal method call
        $user_sum = $this->add(1, 2);
        return $nb;
    }
}
"#;
    let gd = transpile(src).expect("builtin operator methods should transpile cleanly");
    assert!(gd.contains("var nb: Vector2i = cur + dir"));
    assert!(gd.contains("var prec1: Vector2i = (cur + dir) * 2"));
    assert!(gd.contains("var prec2: Vector2i = cur + dir * 2"));
    assert!(gd.contains("var prec3: Vector2i = cur - (dir - c)"));
    assert!(gd.contains("var promoted: Vector2 = cur * 0.5"));
    assert!(gd.contains("var rem: Vector2i = cur % 3"));
    assert!(gd.contains("var inv: Vector2i = -dir"));
    assert!(gd.contains("var neg_sum: Vector2i = -(cur + dir)"));
    assert!(gd.contains("var nx = (cur + dir).x"));
    assert!(gd.contains("var norm = (v * 2.0).normalized()"));
    assert!(gd.contains("var tinted: Color = col * 0.5"));
    assert!(gd.contains("var transformed: Vector2 = xf * v"));
    assert!(gd.contains("var adder: Callable = (func(__p0): return cur + __p0)"));
    assert!(gd.contains("var piped = cur + dir"));
    assert!(gd.contains("var user_sum: int = self.add(1, 2)"));
}

#[test]
fn generates_builtin_operator_stubs_from_extension_api() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "builtin_classes": [
            {
                "name": "Vector2i",
                "constructors": [{ "index": 0 }],
                "operators": [
                    { "name": "unary-", "return_type": "Vector2i" },
                    { "name": "+", "right_type": "Vector2i", "return_type": "Vector2i" },
                    { "name": "-", "right_type": "Vector2i", "return_type": "Vector2i" },
                    { "name": "*", "right_type": "int", "return_type": "Vector2i" },
                    { "name": "*", "right_type": "float", "return_type": "Vector2" },
                    { "name": "*", "right_type": "Vector2i", "return_type": "Vector2i" },
                    { "name": "%", "right_type": "int", "return_type": "Vector2i" },
                    { "name": "%", "right_type": "Vector2i", "return_type": "Vector2i" }
                ],
                "methods": []
            },
            {
                "name": "Color",
                "constructors": [{ "index": 0 }],
                "operators": [
                    { "name": "unary-", "return_type": "Color" },
                    { "name": "+", "right_type": "Color", "return_type": "Color" },
                    { "name": "*", "right_type": "float", "return_type": "Color" },
                    { "name": "*", "right_type": "Color", "return_type": "Color" }
                ],
                "methods": []
            }
        ],
        "classes": []
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("mini api should parse");
    let stubs = api.generate_php_stubs();

    assert!(stubs.contains("    public function add(Vector2i $rhs): Vector2i {}"));
    assert!(stubs.contains("    public function sub(Vector2i $rhs): Vector2i {}"));
    assert!(stubs.contains("    /** @return ($rhs is float ? Vector2 : Vector2i) */\n    public function mul(int|float|Vector2i $rhs): Vector2i|Vector2 {}"));
    assert!(stubs.contains("    public function mod(int|Vector2i $rhs): Vector2i {}"));
    assert!(stubs.contains("    public function neg(): Vector2i {}"));
    assert!(stubs.contains("    public function add(Color $rhs): Color {}"));
    assert!(stubs.contains("    public function mul(float|int|Color $rhs): Color {}"));
    assert!(stubs.contains("    public function neg(): Color {}"));
}

#[test]
fn transpiles_init_attribute_on_consts_and_properties() {
    let src = r#"<?php
class BoardView extends Control
{
    /** @var GDArray<Vector2i> */
    #[Init([
        new Vector2i(-1, 0),
        new Vector2i(1, 0),
        new Vector2i(0, -1),
        new Vector2i(0, 1),
    ])]
    public const array DIRS = [];

    #[Init([
        new Color('#F6D67E'),
        new Color('#C6B4E5'),
    ])]
    public const array PALETTE = [];

    /** @var Color */
    #[Init(new Color('#E55353'))]
    public const ERROR_COLOR = null;

    #[Init(new Color('#E03E3E'))]
    public const INFERRED_COLOR = null;

    #[Export]
    #[Init(new Color('#8FD18E'))]
    public Color $accent;

    #[Init(new Vector2(10.0, 20.0))]
    public static Vector2 $default_offset;

    public function get_err(): Color
    {
        $c = self::ERROR_COLOR;
        $c2 = self::INFERRED_COLOR;
        return $c;
    }
}
"#;
    let gd = transpile(src).expect("#[Init(...)] on consts and properties should transpile cleanly");
    assert!(gd.contains(
        "const DIRS: Array[Vector2i] = [Vector2i(-1, 0), Vector2i(1, 0), Vector2i(0, -1), Vector2i(0, 1)]"
    ));
    assert!(gd.contains("const PALETTE = [Color(\"#F6D67E\"), Color(\"#C6B4E5\")]"));
    assert!(gd.contains("const ERROR_COLOR: Color = Color(\"#E55353\")"));
    assert!(gd.contains("const INFERRED_COLOR: Color = Color(\"#E03E3E\")"));
    assert!(gd.contains("@export\nvar accent: Color = Color(\"#8FD18E\")"));
    assert!(gd.contains("static var default_offset: Vector2 = Vector2(10.0, 20.0)"));
    assert!(gd.contains("var c: Color = ERROR_COLOR"));
    assert!(gd.contains("var c2: Color = INFERRED_COLOR"));

    // #[Init] without argument must fail
    let bad = "<?php class A { #[Init] public const X = null; }";
    assert!(transpile(bad).is_err());
}

#[test]
fn infers_inherited_nullable_const_array_and_packed_array_receivers_for_builtin_ops() {
    let index_json = r#"{
        "godot_version": "Godot Engine v4.7.stable",
        "builtin_classes": ["Vector2", "Vector2i", "Rect2", "Color", "PackedVector2Array"],
        "parents": {
            "CanvasItem": "Node",
            "Control": "CanvasItem",
            "Panel": "Control"
        },
        "utilities": {},
        "props": {
            "Control": { "size": "Vector2" },
            "Rect2": { "size": "Vector2" }
        },
        "methods": {
            "Control": { "get_rect": "Rect2" }
        }
    }"#;
    let index = GodotTypeIndex::from_json(index_json).unwrap();

    let consts_src = r#"<?php
class HexConsts extends RefCounted
{
    #[Init([new Vector2(1.0, 0.0), new Vector2(0.0, 1.0)])]
    public const array SHARED_HEX = [];
}
"#;

    let view_src = r#"<?php
class BoardView extends Control
{
    /** @var GDArray<Vector2> */
    #[Init([new Vector2(1.0, 0.0), new Vector2(0.5, 0.866)])]
    public const array UNIT_HEX = [];

    #[Init([new Vector2(1.0, 0.0), new Vector2(0.5, 0.866)])]
    public const array UNIT_HEX_NO_DOC = [];

    public ?Panel $cal_streak_panel = null;

    /**
     * @param GDArray<Vector2> $vecs
     * @param GDDictionary<string, Color> $colors
     */
    public function draw_hex(int $k, int $i, float $r, Vector2 $c, PackedVector2Array $pts, GDArray $vecs, GDDictionary $colors): void
    {
        $half = $this->size->mul(0.5);
        $panel_half = $this->cal_streak_panel->size->mul(0.5);
        $rect_half = $this->get_rect()->size->mul(0.5);
        $u1 = self::UNIT_HEX[$k]->mul($r);
        $u2 = self::UNIT_HEX_NO_DOC[$k]->mul($r);
        $u3 = HexConsts::SHARED_HEX[$k]->mul($r);
        $diff = $pts[$i]->sub($c);
        $sum = $vecs[$i]->add($c);
        $dim = $colors['bg']->mul(0.5);
        $one2 = Vector2::ONE->mul(2.0);
        foreach (self::UNIT_HEX as $v) {
            $scaled = $v->mul($r);
        }
        foreach ($pts as $pt) {
            $rel = $pt->sub($c);
        }
    }
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.load_godot_type_index(&index);
    symbols.register_source(consts_src).unwrap();
    symbols.register_source(view_src).unwrap();

    let gd = transpile_with_symbols(view_src, &symbols)
        .expect("inherited, nullable, const array, and PackedVector2Array receivers should infer");

    assert!(gd.contains("var half: Vector2 = self.size * 0.5"));
    assert!(gd.contains("var panel_half: Vector2 = self.cal_streak_panel.size * 0.5"));
    assert!(gd.contains("var rect_half: Vector2 = self.get_rect().size * 0.5"));
    assert!(gd.contains("var u1: Vector2 = UNIT_HEX[k] * r"));
    assert!(gd.contains("var u2: Vector2 = UNIT_HEX_NO_DOC[k] * r"));
    assert!(gd.contains("var u3: Vector2 = HexConsts.SHARED_HEX[k] * r"));
    assert!(gd.contains("var diff: Vector2 = pts[i] - c"));
    assert!(gd.contains("var sum: Vector2 = vecs[i] + c"));
    assert!(gd.contains("var dim: Color = colors[\"bg\"] * 0.5"));
    assert!(gd.contains("var one2: Vector2 = Vector2.ONE * 2.0"));
    assert!(gd.contains("for v: Vector2 in UNIT_HEX:\n\t\tvar scaled: Vector2 = v * r"));
    assert!(gd.contains("for pt: Vector2 in pts:\n\t\tvar rel: Vector2 = pt - c"));
}

#[test]
fn transpiles_nullable_enums_and_backed_unit_enum_interop() {
    let int_enum_src = r#"<?php
enum CellState: int
{
    case EMPTY = 0;
    case FILL = 1;
    case CROSS = 2;

    public static function next_value(int $raw): int
    {
        $cur = self::from($raw);
        $fallback = self::tryFrom($raw) ?? self::EMPTY;
        $count = self::cases()->size();
        return ($cur->value + $fallback->value + self::CROSS->value) % $count;
    }
}
"#;

    let str_enum_src = r#"<?php
enum ThemeMode: string
{
    case LIGHT = 'light';
    case DARK = 'dark';
}
"#;

    let pure_enum_src = r#"<?php
enum Direction
{
    case UP;
    case DOWN;
}
"#;

    let consumer_src = r#"<?php
class BoardInput extends RefCounted
{
    public CellState $default_state = CellState::CROSS;
    public ?CellState $drag_target_state = null;
    public CellState|null $alt_state = null;
    public ?ThemeMode $theme = null;
    public ?Direction $facing = null;

    public function set_drag(?CellState $state = null): ?CellState
    {
        $this->drag_target_state = $state;
        return $this->drag_target_state;
    }

    public function demo(int $raw, bool $flag, string $theme_raw): void
    {
        $resolved = $this->drag_target_state ?? CellState::EMPTY;
        $v_cur = $this->default_state->value;
        $v_null = $this->drag_target_state->value;
        $v_const = CellState::CROSS->value;
        $v_expr = ($flag ? CellState::FILL : CellState::CROSS)->value + 1;
        $v_res = $resolved->value;
        $n_cur = $this->default_state->name;

        $from_int = CellState::from($raw);
        $try_int = CellState::tryFrom($raw);
        $all_cells = CellState::cases();
        foreach (CellState::cases() as $st) {
            $sv = $st->value;
            $sn = $st->name;
        }

        $piped_from = $raw |> CellState::from(...);
        $piped_try = $raw |> CellState::tryFrom(...);
        $try_cb = CellState::tryFrom(...);

        $t_from = ThemeMode::from($theme_raw);
        $t_try = ThemeMode::tryFrom($theme_raw);
        $t_val = $t_from->value;
        $t_name = $t_from->name;
        $t_all = ThemeMode::cases();

        $d_all = Direction::cases();
        $d_name = Direction::UP->name;
    }
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.register_source(int_enum_src).unwrap();
    symbols.register_source(str_enum_src).unwrap();
    symbols.register_source(pure_enum_src).unwrap();
    symbols.register_source(consumer_src).unwrap();

    // 1. Int-backed enum emission
    let int_gd = transpile_with_symbols(int_enum_src, &symbols).expect("int enum should transpile");
    assert!(int_gd.contains("static func cases() -> Array[Type]:\n\treturn [EMPTY, FILL, CROSS]"));
    assert!(int_gd.contains("static func from(value: int) -> Type:\n\tassert(Type.values().has(value), \"Invalid CellState value: %s\" % [value])\n\treturn value as Type"));
    assert!(int_gd.contains("static func try_from(value: int):\n\treturn value as Type if Type.values().has(value) else null"));
    assert!(int_gd.contains("var cur: CellState.Type = from(raw)"));
    assert!(int_gd.contains("var fallback: CellState.Type = ((func(__v): return __v if __v != null else EMPTY).call(try_from(raw)))")
        || int_gd.contains("var fallback: CellState.Type = (func(__v): return __v if __v != null else EMPTY).call(try_from(raw))"));
    assert!(int_gd.contains("var count: int = cases().size()"));
    assert!(int_gd.contains("return (cur + fallback + CROSS) % count"));

    // 2. String-backed enum emission
    let str_gd = transpile_with_symbols(str_enum_src, &symbols).expect("string enum should transpile");
    assert!(str_gd.contains("const LIGHT: String = \"light\""));
    assert!(str_gd.contains("const _CASE_NAMES: Dictionary = {\n\tLIGHT: \"LIGHT\",\n\tDARK: \"DARK\",\n}"));
    assert!(str_gd.contains("static func cases() -> Array[String]:\n\treturn [LIGHT, DARK]"));
    assert!(str_gd.contains("static func from(value: String) -> String:\n\tassert(_CASE_NAMES.has(value), \"Invalid ThemeMode value: %s\" % [value])\n\treturn value"));
    assert!(str_gd.contains("static func try_from(value: String):\n\treturn value if _CASE_NAMES.has(value) else null"));

    // 3. Pure unit enum emission (cases() only, no from/try_from)
    let pure_gd = transpile_with_symbols(pure_enum_src, &symbols).expect("pure enum should transpile");
    assert!(pure_gd.contains("static func cases() -> Array[Type]:\n\treturn [UP, DOWN]"));
    assert!(!pure_gd.contains("static func from("));
    assert!(!pure_gd.contains("static func try_from("));

    // 4. Consumer: nullable erasure + BackedEnum/UnitEnum interop
    let gd = transpile_with_symbols(consumer_src, &symbols).expect("consumer should transpile");
    assert!(gd.contains("var default_state: CellState.Type = CellState.CROSS"));
    assert!(gd.contains("var drag_target_state = null"));
    assert!(gd.contains("var alt_state = null"));
    assert!(gd.contains("var theme = null"));
    assert!(gd.contains("var facing = null"));
    assert!(gd.contains("func set_drag(state = null):"));
    assert!(gd.contains("var resolved: CellState.Type = (self.drag_target_state if self.drag_target_state != null else CellState.EMPTY)"));
    assert!(gd.contains("var v_cur: int = self.default_state"));
    assert!(gd.contains("var v_null: int = self.drag_target_state"));
    assert!(gd.contains("var v_const: int = CellState.CROSS"));
    assert!(gd.contains("var v_expr: int = (CellState.FILL if flag else CellState.CROSS) + 1"));
    assert!(gd.contains("var v_res: int = resolved"));
    assert!(gd.contains("var n_cur: String = str(CellState.Type.find_key(self.default_state))"));
    assert!(gd.contains("var from_int: CellState.Type = CellState.from(raw)"));
    assert!(gd.contains("var try_int = CellState.try_from(raw)"));
    assert!(gd.contains("var all_cells: Array[CellState.Type] = CellState.cases()"));
    assert!(gd.contains("for st: CellState.Type in CellState.cases():\n\t\tvar sv: int = st\n\t\tvar sn: String = str(CellState.Type.find_key(st))"));
    assert!(gd.contains("var piped_from: CellState.Type = CellState.from(raw)"));
    assert!(gd.contains("var piped_try = CellState.try_from(raw)"));
    assert!(gd.contains("var try_cb: Callable = CellState.try_from"));
    assert!(gd.contains("var t_from: String = ThemeMode.from(theme_raw)"));
    assert!(gd.contains("var t_try = ThemeMode.try_from(theme_raw)"));
    assert!(gd.contains("var t_val: String = t_from"));
    assert!(gd.contains("var t_name: String = ThemeMode._CASE_NAMES.get(t_from, \"\")"));
    assert!(gd.contains("var t_all: Array[String] = ThemeMode.cases()"));
    assert!(gd.contains("var d_all: Array[Direction.Type] = Direction.cases()"));
    assert!(gd.contains("var d_name: String = str(Direction.Type.find_key(Direction.UP))"));

    // 5. Pure enum rejects ->value, ::from(), ::tryFrom()
    let bad_value = "<?php class Bad { public function f(Direction $d): int { return $d->value; } }";
    assert!(transpile_with_symbols(bad_value, &symbols).is_err());

    let bad_from = "<?php class Bad { public function f(): Direction { return Direction::from(0); } }";
    assert!(transpile_with_symbols(bad_from, &symbols).is_err());

    let bad_try_from = "<?php class Bad { public function f(): ?Direction { return Direction::tryFrom(0); } }";
    assert!(transpile_with_symbols(bad_try_from, &symbols).is_err());

    let bad_fcc = "<?php class Bad { public function f(): callable { return Direction::tryFrom(...); } }";
    assert!(transpile_with_symbols(bad_fcc, &symbols).is_err());
}

#[test]
fn transpiles_signal_properties_method_emit_desugaring_and_compile_time_validation() {
    let trait_src = r#"<?php
trait AudioEmitter
{
    #[Signal('sfx_name: string', 'pitch_jitter: float')]
    public Signal $sfx_requested;
}
"#;

    let emitter_src = r#"<?php
class BoardEmitter extends Node
{
    use AudioEmitter;

    #[Signal]
    public Signal $board_cleared;

    #[Signal(['row' => 'int', 'col' => 'int', 'items' => 'GDArray<int>'])]
    public Signal $cell_changed;

    #[Signal('payload')]
    public Signal $raw_event;

    #[Signal]
    public function cleared(int $stage_id): void {}

    #[Signal]
    public function stepped(string $kind, float $gain = 1.0): void {}

    public function trigger(GDArray $nums, mixed $dyn): void
    {
        $this->board_cleared->emit();
        $this->sfx_requested->emit('ui_click', 0.05);
        $this->sfx_requested->emit('ui_click', 1); // int -> float widening allowed
        $this->sfx_requested->emit(sname('ui_click'), 0.2); // StringName -> string allowed
        $this->cell_changed->emit(2, 3, $nums);
        $this->raw_event->emit($dyn);

        $this->cleared(5);
        $this->stepped('walk');
        $this->stepped('run', 0.5);
        $cb = $this->cleared(...);
        $pfa = $this->stepped('hop', ?);
    }
}
"#;

    let listener_src = r#"<?php
class GameController extends Node
{
    public function wire(BoardEmitter $board): void
    {
        $board->sfx_requested->connect($this->on_sfx(...));
        $board->sfx_requested->emit('fanfare', 0.0);
        $board->cleared(9);
        await($board->board_cleared);
    }

    public function on_sfx(string $sfx_name, float $pitch_jitter): void {}
}
"#;

    let mut symbols = SymbolTable::new();
    symbols.register_source(trait_src).unwrap();
    symbols.register_source(emitter_src).unwrap();
    symbols.register_source(listener_src).unwrap();

    let emitter_gd =
        transpile_with_symbols(emitter_src, &symbols).expect("emitter should transpile cleanly");
    assert!(emitter_gd.contains("signal sfx_requested(sfx_name: String, pitch_jitter: float)"));
    assert!(emitter_gd.contains("signal board_cleared\n"));
    assert!(emitter_gd.contains("signal cell_changed(row: int, col: int, items: Array[int])"));
    assert!(emitter_gd.contains("signal raw_event(payload)"));
    assert!(emitter_gd.contains("signal cleared(stage_id: int)"));
    assert!(emitter_gd.contains("signal stepped(kind: String, gain: float)"));
    assert!(!emitter_gd.contains("var sfx_requested"));
    assert!(!emitter_gd.contains("var board_cleared"));
    assert!(emitter_gd.contains("self.board_cleared.emit()"));
    assert!(emitter_gd.contains("self.sfx_requested.emit(\"ui_click\", 0.05)"));
    assert!(emitter_gd.contains("self.cleared.emit(5)"));
    assert!(emitter_gd.contains("self.stepped.emit(\"walk\", 1.0)"));
    assert!(emitter_gd.contains("self.stepped.emit(\"run\", 0.5)"));
    assert!(emitter_gd.contains("var cb: Callable = self.cleared.emit"));
    assert!(emitter_gd.contains("var pfa: Callable = (func(__p0): self.stepped.emit(\"hop\", __p0))"));

    let listener_gd =
        transpile_with_symbols(listener_src, &symbols).expect("listener should transpile cleanly");
    assert!(listener_gd.contains("board.sfx_requested.connect(self.on_sfx)"));
    assert!(listener_gd.contains("board.sfx_requested.emit(\"fanfare\", 0.0)"));
    assert!(listener_gd.contains("board.cleared.emit(9)"));
    assert!(listener_gd.contains("await board.board_cleared"));

    // Compile-time emit validation errors (property signals & cross-class signals)
    let bad_arity_few = r#"<?php
class BadArity extends Node {
    public function f(BoardEmitter $b): void { $b->sfx_requested->emit('ui_click'); }
}"#;
    let err = transpile_with_symbols(bad_arity_few, &symbols).unwrap_err();
    assert!(err.message.contains("expects 2 argument(s), got 1"));

    let bad_arity_many = r#"<?php
class BadArity2 extends Node {
    public function f(BoardEmitter $b): void { $b->board_cleared->emit(1); }
}"#;
    let err = transpile_with_symbols(bad_arity_many, &symbols).unwrap_err();
    assert!(err.message.contains("expects 0 argument(s), got 1"));

    let bad_type_arg1 = r#"<?php
class BadType1 extends Node {
    public function f(BoardEmitter $b): void { $b->sfx_requested->emit(123, 0.05); }
}"#;
    let err = transpile_with_symbols(bad_type_arg1, &symbols).unwrap_err();
    assert!(err.message.contains("expects `string`, got `int`"));

    let bad_type_arg2 = r#"<?php
class BadType2 extends Node {
    public function f(BoardEmitter $b): void { $b->sfx_requested->emit('ui_click', 'loud'); }
}"#;
    let err = transpile_with_symbols(bad_type_arg2, &symbols).unwrap_err();
    assert!(err.message.contains("expects `float`, got `string`"));

    let bad_null_arg = r#"<?php
class BadNull extends Node {
    public function f(BoardEmitter $b): void { $b->sfx_requested->emit(null, 0.05); }
}"#;
    let err = transpile_with_symbols(bad_null_arg, &symbols).unwrap_err();
    assert!(err.message.contains("got `null`"));

    let bad_method_signal_type = r#"<?php
class BadMethodSig extends Node {
    public function f(BoardEmitter $b): void { $b->cleared('wrong'); }
}"#;
    let err = transpile_with_symbols(bad_method_signal_type, &symbols).unwrap_err();
    assert!(err.message.contains("expects `int`, got `string`"));

    let bad_attr_syntax = r#"<?php
class BadAttr extends Node {
    #[Signal(123)]
    public Signal $broken;
}"#;
    assert!(transpile_with_symbols(bad_attr_syntax, &symbols).is_err());
}

#[test]
fn generates_godot_builtin_class_signal_stubs_and_index() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "builtin_classes": [],
        "classes": [
            {
                "name": "Node",
                "inherits": "Object",
                "properties": [],
                "signals": [
                    { "name": "ready" },
                    { "name": "child_entered_tree", "arguments": [ { "name": "node", "type": "Node" } ] }
                ],
                "methods": []
            },
            {
                "name": "BaseButton",
                "inherits": "Node",
                "properties": [
                    { "name": "button_pressed", "type": "bool" }
                ],
                "signals": [
                    { "name": "pressed" },
                    { "name": "toggled", "arguments": [ { "name": "toggled_on", "type": "bool" } ] },
                    { "name": "button_pressed" },
                    { "name": "ready" }
                ],
                "methods": []
            }
        ],
        "singletons": [],
        "utility_functions": [],
        "global_constants": [],
        "global_enums": []
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("mini api should parse");
    let stubs = api.generate_php_stubs();
    assert!(stubs.contains("    public Signal $ready;\n"));
    assert!(stubs.contains("    /** Signal: child_entered_tree(?Node $node) */\n    public Signal $child_entered_tree;\n"));
    assert!(stubs.contains("    public Signal $pressed;\n"));
    assert!(stubs.contains("    /** Signal: toggled(bool $toggled_on) */\n    public Signal $toggled;\n"));
    // Colliding property `button_pressed` and ancestor signal `ready` must not be duplicated on BaseButton
    assert_eq!(stubs.matches("public Signal $ready;").count(), 1);
    assert!(!stubs.contains("public Signal $button_pressed;"));

    let idx = api.to_type_index();
    assert_eq!(
        idx.props.get("BaseButton").and_then(|m| m.get("pressed")).map(|s| s.as_str()),
        Some("Signal")
    );
    assert_eq!(
        idx.props.get("Node").and_then(|m| m.get("ready")).map(|s| s.as_str()),
        Some("Signal")
    );
}

#[test]
fn emits_narrow_param_types_for_virtual_methods_to_avoid_php_contravariance_errors() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "builtin_classes": [],
        "classes": [
            {
                "name": "Node",
                "inherits": "Object",
                "properties": [],
                "signals": [],
                "methods": [
                    {
                        "name": "_process",
                        "is_virtual": true,
                        "arguments": [ { "name": "delta", "type": "float" } ]
                    },
                    {
                        "name": "_input",
                        "is_virtual": true,
                        "arguments": [ { "name": "event", "type": "InputEvent" } ]
                    },
                    {
                        "name": "_set",
                        "is_virtual": true,
                        "arguments": [
                            { "name": "property", "type": "StringName" },
                            { "name": "value", "type": "Variant" }
                        ],
                        "return_value": { "type": "bool" }
                    },
                    {
                        "name": "_custom_virtual",
                        "is_virtual": true,
                        "arguments": [
                            { "name": "items", "type": "Array" },
                            { "name": "meta", "type": "Dictionary" },
                            { "name": "obj", "type": "Object" }
                        ]
                    },
                    {
                        "name": "add_child",
                        "is_virtual": false,
                        "arguments": [ { "name": "node", "type": "Node" } ]
                    },
                    {
                        "name": "set_time_scale",
                        "is_virtual": false,
                        "arguments": [ { "name": "scale", "type": "float" } ]
                    },
                    {
                        "name": "set_name",
                        "is_virtual": false,
                        "arguments": [ { "name": "name", "type": "StringName" } ]
                    }
                ]
            },
            {
                "name": "Control",
                "inherits": "Node",
                "properties": [],
                "signals": [],
                "methods": [
                    {
                        "name": "_gui_input",
                        "is_virtual": true,
                        "arguments": [ { "name": "event", "type": "InputEvent" } ]
                    }
                ]
            }
        ],
        "singletons": [],
        "utility_functions": [],
        "global_constants": [],
        "global_enums": []
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("mini api should parse");
    let stubs = api.generate_php_stubs();

    // Virtual methods emit narrow parameter types (safe to override with narrow or wide types)
    assert!(stubs.contains("public function _process(float $delta): void {}"));
    assert!(stubs.contains("public function _input(InputEvent $event): void {}"));
    assert!(stubs.contains("public function _gui_input(InputEvent $event): void {}"));
    assert!(stubs.contains("public function _set(StringName $property, mixed $value): bool {}"));
    assert!(stubs.contains("public function _custom_virtual(GDArray $items, GDDictionary $meta, GDObject $obj): void {}"));

    // Non-virtual methods keep ergonomic widened parameter types for callers
    assert!(stubs.contains("public function add_child(?Node $node): void {}"));
    assert!(stubs.contains("public function set_time_scale(float|int $scale): void {}"));
    assert!(stubs.contains("public function set_name(string|StringName $name): void {}"));
}

#[test]
fn emits_dynamic_proxy_magic_methods_for_java_and_javascript_objects() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "builtin_classes": [],
        "classes": [
            {
                "name": "JavaClass",
                "inherits": "RefCounted",
                "properties": [],
                "signals": [],
                "methods": [
                    { "name": "get_java_class_name", "return_value": { "type": "String" } }
                ]
            },
            {
                "name": "JavaObject",
                "inherits": "RefCounted",
                "properties": [],
                "signals": [],
                "methods": []
            },
            {
                "name": "JavaScriptObject",
                "inherits": "RefCounted",
                "properties": [],
                "signals": [],
                "methods": []
            },
            {
                "name": "Node",
                "inherits": "Object",
                "properties": [],
                "signals": [],
                "methods": []
            }
        ],
        "singletons": [],
        "utility_functions": [],
        "global_constants": [],
        "global_enums": []
    }"#;

    let api = GodotApi::from_extension_api_json(mini_api).expect("mini api should parse");
    let stubs = api.generate_php_stubs();

    // JavaClass, JavaObject, and JavaScriptObject all receive __call / __get / __set
    assert_eq!(
        stubs.matches("public function __call(string $name, array $arguments): mixed {}").count(),
        3
    );
    assert_eq!(
        stubs.matches("public function __get(string $name): mixed {}").count(),
        3
    );
    assert_eq!(
        stubs.matches("public function __set(string $name, mixed $value): void {}").count(),
        3
    );
    // Regular classes like Node do not receive dynamic proxy magic methods
    let node_section = stubs.split("class Node extends GDObject {").nth(1).unwrap();
    assert!(!node_section.contains("__call"));
}

#[test]
fn transpiles_void_arrow_functions_pfa_and_inline_closures() {
    let mini_api = r#"{
        "header": { "version_full_name": "Godot Engine v4.7.stable" },
        "builtin_classes": [],
        "classes": [
            {
                "name": "CanvasItem",
                "inherits": "Node",
                "properties": [],
                "signals": [ { "name": "draw" } ],
                "methods": [
                    { "name": "queue_redraw" }
                ]
            },
            {
                "name": "Control",
                "inherits": "CanvasItem",
                "properties": [],
                "signals": [],
                "methods": []
            }
        ],
        "singletons": [],
        "utility_functions": [
            { "name": "print", "is_vararg": true }
        ],
        "global_constants": [],
        "global_enums": []
    }"#;
    let index = GodotApi::from_extension_api_json(mini_api).unwrap().to_type_index();
    assert_eq!(
        index.methods.get("CanvasItem").and_then(|m| m.get("queue_redraw")).map(|s| s.as_str()),
        Some("void")
    );
    assert_eq!(index.utilities.get("print").map(|s| s.as_str()), Some("void"));

    let src = r#"<?php
class HexBoardView extends Control
{
    public ?Control $_terrain_canvas = null;
    #[Signal('name: string')]
    public Signal $sfx;

    public function _draw_terrain(Control $canvas): void {}
    public function double_it(int $n): int { return $n * 2; }

    public function _ready(): void
    {
        $this->_terrain_canvas->draw->connect(fn() => $this->_draw_terrain($this->_terrain_canvas));
        $this->_terrain_canvas->draw->connect(fn(): void => $this->_draw_terrain($this->_terrain_canvas));
        $this->_terrain_canvas->draw->connect(fn() => $this->queue_redraw());
        $this->_terrain_canvas->draw->connect(fn() => print('drawn'));
        $this->_terrain_canvas->draw->connect(fn() => $this->sfx->emit('ok'));
        $this->_terrain_canvas->draw->connect(function (): void {
            $this->_draw_terrain($this->_terrain_canvas);
        });

        $pfa_void = $this->_draw_terrain(?);
        $pfa_val = $this->double_it(?);
        $scale = fn(Vector2 $v) => $v->mul(2.0);
        $doubler = fn(int $x) => $x * 2;
    }
}
"#;
    let mut symbols = SymbolTable::new();
    symbols.load_godot_type_index(&index);
    symbols.register_source(src).unwrap();

    let gd = transpile_with_symbols(src, &symbols).expect("should transpile cleanly");
    assert!(gd.contains("self._terrain_canvas.draw.connect(func(): self._draw_terrain(self._terrain_canvas))"));
    assert!(gd.contains("self._terrain_canvas.draw.connect(func() -> void: self._draw_terrain(self._terrain_canvas))"));
    assert!(gd.contains("self._terrain_canvas.draw.connect(func(): self.queue_redraw())"));
    assert!(gd.contains("self._terrain_canvas.draw.connect(func(): print(\"drawn\"))"));
    assert!(gd.contains("self._terrain_canvas.draw.connect(func(): self.sfx.emit(\"ok\"))"));
    assert!(gd.contains("self._terrain_canvas.draw.connect(func() -> void:\n\t\tself._draw_terrain(self._terrain_canvas))"));
    assert!(gd.contains("var pfa_void: Callable = (func(__p0): self._draw_terrain(__p0))"));
    assert!(gd.contains("var pfa_val: Callable = (func(__p0): return self.double_it(__p0))"));
    assert!(gd.contains("var scale: Callable = func(v: Vector2): return v * 2.0"));
    assert!(gd.contains("var doubler: Callable = func(x: int): return x * 2"));
}
