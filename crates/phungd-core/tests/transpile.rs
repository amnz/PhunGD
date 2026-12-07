use phungd_core::{SymbolTable, transpile, transpile_with_symbols};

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
    let dummy_src = include_str!("../../../scripts/training_dummy.phun");
    let combat_src = include_str!("../../../scripts/combat_resolver.phun");

    let mut symbols = SymbolTable::new();
    symbols.register_source(elem_src).unwrap();
    symbols.register_source(iface_src).unwrap();
    symbols.register_source(dummy_src).unwrap();
    symbols.register_source(combat_src).unwrap();

    // Interface itself is erased to empty output (zero runtime cost)
    let iface_gd = transpile_with_symbols(iface_src, &symbols).expect("interface should transpile");
    assert!(iface_gd.is_empty());

    // Implementing class strips `implements` and compiles cleanly
    let dummy_gd = transpile_with_symbols(dummy_src, &symbols).expect("dummy should transpile");
    assert!(dummy_gd.starts_with("class_name TrainingDummy\nextends RefCounted\n"));
    assert!(!dummy_gd.contains("implements"));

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
