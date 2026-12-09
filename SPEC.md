# PhunGD (v0.3 PHP-Strict MVP) トランスパイラ仕様書

## 概要
**100%有効なPHP 8.6構文**で記述された Godot 4 専用スクリプト（`.phun`）を、完全互換の `.gd` (GDScript) へ変換するトランスパイラ。
VSCode の既存 PHP 拡張（Intelephense 等）や PHPStan の補完・静的解析をそのまま利用できるよう、PHP の構文エラーになる独自文法は一切導入しない。

## 基本設計方針
- **ファイル先頭:** 標準の `<?php` を使用（VSCode の `files.associations` および `intelephense.files.associations` で `*.phun` を PHP 扱いとして編集）。
- **1ファイル = 1クラス（または 1 Enum / 1 Interface / 1 Trait）:**
  - `class Foo extends Bar` -> `class_name Foo` + `extends Bar`
  - `enum Foo: int` -> `class_name Foo` + `extends RefCounted` + `enum Type { ... }` + 定数エイリアス
  - `interface Foo` -> コンパイル時契約のみ（`.gd` は出力しないゼロコスト型消去）
  - `trait Foo` -> 利用クラスへインライン展開するゼロコスト Mixin（`.gd` は出力しない）
  - `namespace` は非サポート。
- **実行基盤:** 100% GDScript VM 上で実行（独自ランタイム不要）。
- **切り捨てるPHPの負債（トランスパイルエラーとして禁止）:**
  - 例外（`try/catch/throw`）、参照渡し（`&$var`）、`yield`、緩い比較（`==` / `!=`）、可変変数（`$$var`）、`eval`、マジックメソッド（`__call` 等）
  - `array_*` / `count` / `in_array` / `sort` 等の配列グローバル関数群（`GDArray` / `GDDictionary` メソッドを使用）
  - `str_*` / `strlen` / `substr` / `strpos` / `trim` / `explode` / `implode` 等の文字列グローバル関数群（`str($x)->...` を使用）
  - ※ 例外として `sprintf()` と `intdiv()` はネイティブ演算へ直接展開するためサポートを維持。

---

## 変換マッピング

### 1. クラス・Enum・メンバー・可視性
- `class Name extends Parent { ... }` -> `class_name Name\nextends Parent`
- `public function __construct(...)` -> `func _init(...)`（PHP 8.0+ コンストラクタ引数昇格 `public int $hp = 100` も自動でプロパティ宣言 + `self.hp = hp` へ展開）
- `public const string NAME = "val";` -> `const NAME: String = "val"`
- `public int $hp = 100;` -> `var hp: int = 100`
- **可視性 (`private`, `protected`, `public private(set)`, `readonly`):**
  - `SymbolTable` 経由でクラス間の不正な読み書き・メソッド呼び出しをトランスパイル時に静的検証し、出力は通常の `var` / `func`。
- **GDScript 予約語衝突ガード:**
  - `$match`, `$in`, `$pass`, `$is`, `$func`, `$var`, `$signal` など `$` 除去後に GDScript 予約語と衝突する変数・引数・プロパティ名はトランスパイルエラーとして検出。
- **Property Hooks (PHP 8.4+):**
  - `public int $hp = 100 { get => ...; set => ...; }` -> GDScript の `get:` / `set(value):` 構文へ変換。
- **親メソッド呼び出し:** `parent::_ready()` -> `super._ready()`
- **Enum とクロスファイル参照 (PHP 8.1+):**
  - Pure Enum / `int` Backed Enum（`enum DamageElement: int`）:
    - `class_name DamageElement` + `extends RefCounted` + `enum Type { ... }` + `const Fire := Type.Fire` エイリアスを生成。
    - 別ファイルからのアクセスは `DamageElement::Fire` -> `DamageElement.Fire`。
    - プロジェクト内の `.phun` 群を事前スキャン（`SymbolTable`）し、別ファイルでの型注釈 `DamageElement $elem` を `elem: DamageElement.Type` へ自動解決する（`@export` でのインスペクタードロップダウン対応）。
  - `string` Backed Enum（`enum StatusKey: string`）:
    - `const Burn: String = "burn"` として展開し、型注釈は `String` へ解決する。
- **Interface（静的チェック + ゼロコスト型消去）:**
  - `interface Damageable { public function take_damage(float $amount): float; }`（`extends` による親インターフェース継承もサポート）:
    - 実行時の `.gd` ファイルは出力せず、プロジェクト横断の `SymbolTable` に契約として登録。
  - `class Enemy extends Node implements Damageable`:
    - トランスパイル時に必須メソッド・`static` 修飾子・引数数の互換性を静的検証し、出力 `.gd` からは `implements` を消去する。
  - 別ファイルからの型注釈 `Damageable $target`:
    - `SymbolTable` 経由で `target: Object` へ型消去する（メソッド呼び出しの戻り値型推論も維持）。
  - `$x instanceof T`:
    - `T` が Interface なら `($x != null and $x.has_method("m1") and ...)` へ展開。
    - `T` が通常クラスなら GDScript ネイティブの `x is T` へ展開。
- **Trait（ゼロコスト Mixin インライン展開）:**
  - `trait HasHealth { ... }`（定数・プロパティ・`#[Export]`・`#[Signal]`・メソッド・ネスト `use OtherTrait;` をすべてサポート）:
    - 単体の `.gd` ファイルは出力せず、`use HasHealth;` を宣言したクラスへコンパイル時にメンバーを直接インライン展開する。
  - `implements Interface` との連携: Trait から展開されたメソッドもインターフェース契約の実装として静的検証を通過する。
  - 競合解決: クラス自身のメンバーは Trait より優先（オーバーライド）。複数 Trait 間で同名メンバーが衝突し、クラス側でオーバーライドしていない場合はトランスパイルエラー。循環 `use` もエラーとして検出。

### 2. 型システム・ジェネリクス・ローカル変数の静的型付け
PHPの予約語（`array`, `object` 等）との衝突を避け、Godot 用のスタブクラス `GDObject` / `GDArray` / `GDDictionary` / `GDString` を使用する。ジェネリクスは PHPDoc から読み取る。

- **基本型:**
  - `int`, `float`, `bool`, `void` -> そのまま
  - `string`, `GDString` -> `String`
  - `callable` -> `Callable`
  - `mixed` -> 型注釈なし（Variant）
  - `GDObject` -> `Object`
  - `GDArray` -> `Array`、`GDDictionary` -> `Dictionary`
  - `GDDictionary|array` / `GDArray|array` -> `Dictionary` / `Array`（PHP のプロパティデフォルト値で配列リテラルを許容するための正規化）
  - Nullable `?T` -> クラス型は `T`、プリミティブ型および Godot 組み込み値型（`Vector2`, `Color` 等）は Variant（GDScript では `null` 非許容のため）
- **ジェネリクス（PHPDocから展開）:**
  - `/** @var GDArray<int> */ public GDArray $scores;` -> `var scores: Array[int]`
  - `/** @var GDDictionary<string, int> */ public GDDictionary $map;` -> `var map: Dictionary[String, int]`
  - `@param` / `@return` の型引数も同様に引数・戻り値の型注釈へ展開。
  - ※ Godot 4 で非サポートのネスト型・`mixed` を含むジェネリクス、および untyped な辞書アクセス等から初期化するローカル変数については安全に untyped `Array` / `Dictionary` へフォールバックする（元のジェネリクス型は空リテラル `[]` -> `{}` 判定等の期待型コンテキストとして保持）。
- **ローカル変数の静的型付けルール:**
  1. **明示的 `@var` 最優先:** 外部 Godot API 呼び出し等に対して `/** @var ?FileAccess $file */` や `/** @var string $text */` のように `@var` を付与すれば Variant を使わず静的型（`var file: FileAccess = ...`）を出力する。
  2. **静的型推論による自動付与:** リテラル、キャスト、比較/論理・算術演算、三項演算子、`sprintf` / `intdiv`、自クラスの型付きメソッド・定数・プロパティ、`GDArray` / `GDDictionary` / `GDString` メソッド、Enum ケース、`Callable` 等、トランスパイラが型を確定できる式は `@var` なしでも自動で `: Type` を出力する。
  3. **Variant フォールバック:** 外部 API の戻り値や辞書インデックス等で型が確定せず `@var` もない場合、または明示的に `/** @var mixed $x */` と書いた場合は `var x = ...`（Variant）を出力する。

### 3. アトリビュート（Godotアノテーション・特殊宣言）
PHP 8 の Attribute を使用し、IDEの構文チェックを維持する。

- `#[Tool]` -> `@tool`、`#[Icon('res://icon.svg')]` -> `@icon("res://icon.svg")`
- `#[Export]` / `#[ExportRange(0, 100)]` -> `@export` / `@export_range(0, 100)`
- `#[ExportGroup(...)]`, `#[ExportSubgroup(...)]`, `#[ExportCategory(...)]`, `#[ExportFlags(...)]`, `#[ExportFile(...)]`, `#[ExportDir]`, `#[ExportMultiline]`, `#[ExportColorNoAlpha]`, `#[ExportNodePath(...)]` -> 対応する `@export_*` アノテーション
- `#[OnReady('%ScoreLabel')] private Label $scoreLabel;` -> `@onready var scoreLabel: Label = %ScoreLabel`
- `#[Signal] public function cleared(int $stageId): void {}` -> `signal cleared(stageId: int)`
- `#[Rpc('any_peer', 'call_local')]` -> `@rpc("any_peer", "call_local")`
- `#[Preload('res://scenes/cell.tscn')] private const PackedScene CELL_SCENE;`
  - ※ PHP の `const` に直接関数呼び出しは書けないため、Attribute で `const CELL_SCENE: PackedScene = preload("res://scenes/cell.tscn")` へ展開する。
- `#[Init(expr)]`（`const`・プロパティ両対応）:
  - PHP 8.1+ の仕様上、`class const` やプロパティ初期値には `new Vector2i(...)` / `new Color(...)` を直接書けない（`P1089`）が、Attribute 引数内であれば 100% 合法となる。
  - `/** @var GDArray<Vector2i> */ #[Init([new Vector2i(-1, 0), new Vector2i(1, 0)])] public const array DIRS = [];` -> `const DIRS: Array[Vector2i] = [Vector2i(-1, 0), Vector2i(1, 0)]`
  - `/** @var Color */ #[Init(new Color('#E55353'))] public const ERROR_COLOR = null;` -> `const ERROR_COLOR: Color = Color("#E55353")`
  - `#[Export] #[Init(new Color('#8FD18E'))] public Color $accent;` -> `@export\nvar accent: Color = Color("#8FD18E")`

### 4. 変数・演算子・式
- `$this->foo` -> `self.foo`
- `self::FOO` / `self::$prop` / `self::bar()` -> `FOO` / `prop` / `bar()`（他クラスの静的プロパティ `Foo::$bar` -> `Foo.bar`、可視性チェック・型推論対応）
- **Godot 組み込み値型の `new` 構文 & ゼロコスト演算子メソッド:** `Vector2`, `Vector2i`, `Color`, `Rect2`, `PackedVector2Array`, `NodePath`, `StringName` 等の `builtin_classes` に対して `new Type(...)` を書くと `Type.new(...)` ではなく `Type(...)` へ展開する（PHP 8.1+ の `const` / プロパティ初期値 / デフォルト引数で有効。従来の関数形式 `Vector2(...)` も後方互換で維持）。通常エンジン/ユーザー クラスは従来どおり `ClassName.new(...)`。
  - また、PHP にはユーザー定義型の演算子オーバーロードが無いため、`extension_api.json` の `builtin_classes[].operators` から `->add()` / `->sub()` / `->mul()` / `->div()` / `->mod()` / `->neg()` メソッドをスタブ自動生成し、レシーバが組み込み値型と確定している場合のみ優先順位括弧付きでネイティブ演算子（`+`, `-`, `*`, `/`, `%`, 単項 `-`）へゼロコスト展開する（PFA `$cur->add(?)` やパイプにも対応）。
- **予約語メンバー名:** `JavaScriptBridge::eval(...)` や `$obj->match(...)` のように `::` / `->` の右辺に PHP 予約語が来るケースをメンバー名として許容（単体の `eval(...)` 文・式呼び出しの禁止は維持）。
- `$var` -> `var`（`$` を除去。ローカル変数の初回代入時に自動で `var` 宣言を付与）
- `->` -> `.`、`::` -> `.`
- `===` / `!==` -> `==` / `!=`（`==` / `!=` はエラー）
- `&&` / `||` / `!` -> `and` / `or` / `not`
- キャスト: `(int) $x`, `(float) $x`, `(bool) $x`, `(string) $x` -> `int(x)`, `float(x)`, `bool(x)`, `str(x)`
- 三項演算子: `$c ? $a : $b` -> `a if c else b`
- Null合体演算子:
  - `$dict[$k] ?? $def` -> `dict.get(k, def)`
  - `$x ?? $def` -> `(x if x != null else def)`（複雑式は IIFE で 1 回評価）
- 配列・辞書リテラル:
  - `[1, 2, 3]` -> `[1, 2, 3]`
  - `['a' => 1]` -> `{"a": 1}`
  - 空リテラル `[]` は期待型（左辺・戻り値・親辞書の値型）が `GDDictionary` なら `{}`、それ以外は `[]`。
- **ダブルクォート文字列補間:**
  - `"HP: $hp"` / `"HP: {$this->hp} (100%)"` -> `"HP: %s" % [hp]` / `"HP: %s (100%%)" % [self.hp]`（リテラル `%` は自動で `%%` エスケープ、`\$` およびシングルクォートは補間しない）
- **配列末尾追加 & 前置/後置インクリメント:**
  - `$arr[] = $val;` -> `arr.append(val)`
  - `++$i;` / `$i++;` / `--$i;` / `$i--;` -> `i += 1` / `i -= 1`
- `sprintf(fmt, a, b)` -> `fmt % [a, b]`
- `intdiv(a, b)` -> 整数除算（`int(a) / int(b)`、既に `int` キャストや整数リテラルなら冗長な `int()` を省略）

### 5. Godot専用ヘルパー関数（ゼロコスト記述補助・記号衝突回避）
PHPの構文・型システムと衝突する Godot 固有機能は組み込み関数として記述し、トランスパイル時にネイティブ構文へ展開する。

- `await($expr)` -> `await expr`
- `node('Sprite2D')` -> `$Sprite2D`
- `unique_node('ScoreLabel')` -> `%ScoreLabel`
- `sname('ui_accept')` -> `&"ui_accept"`
- `npath('Player/Sprite')` -> `^"Player/Sprite"`
- `preload('res://...')` -> `preload("res://...")`（式の中で使用する場合）
- `collect([1, 2, 3])` / `collect()` -> `[1, 2, 3]` / `[]`（`GDArray` としてメソッドチェーンを繋ぐゼロコスト補助）
- `dict(['a' => 1])` / `dict()` -> `{"a": 1}` / `{}`（`GDDictionary` として扱うゼロコスト補助）
- `str($x)` -> `GDString` として Godot 標準 `snake_case` 文字列メソッドをチェーンするためのゼロコスト補助
  - `$x` の型が `string` / `GDString` と確定している場合は `str()` を省略して直接展開（例: `str($date_key)->split('-')` -> `date_key.split("-")`）
  - `$x` が `mixed` / 非文字列の場合は `str()` キャストを自動維持（例: `str($k)->begins_with($prefix)` -> `str(k).begins_with(prefix)`）

### 6. 関数型構文（PHP 8.6 コア機能）
- **アロー関数:** `fn($x) => expr` -> `func(x): return expr`
- **複数行クロージャー:** `function ($x) use ($y): int { ... }` -> 複数行 `func(x) -> int:\n\t...`（GDScript が外側変数を自動キャプチャするため `use` は無視。`use (&$y)` は禁止エラー）
- **クロージャー変数の呼び出し:** `$fn($a, $b)` -> `fn.call(a, b)`（GDScript の `Callable` 仕様に合わせて自動変換）
- **First-class Callable:** `$this->onHit(...)` -> `self.onHit`
- **部分関数適用 (PFA):**
  - `foo($a, ?)` -> `(func(__p0): return foo(a, __p0))`
  - クロージャー変数への PFA: `$scale(?, $rate, $flat)` -> `(func(__p0): return scale.call(__p0, rate, flat))`
  - 複数の `?` は `__p0, __p1, ...` へ順番に展開。プレースホルダー以外の非自明な引数式は生成時に一時変数 `__c0, ...` へ束縛し、PHP 8.6 と同じ即時評価セマンティクスを再現する。
- **パイプ演算子 (`|>`):**
  - `$x |> f(?) |> g(?, 10)` -> プレースホルダーへ直接埋め込んだネスト呼び出し `g(f(x), 10)` へ展開（クロージャー変数なら `.call(...)` へ展開）。

### 7. ゼロコスト Collection / String メソッド（すべて `snake_case` 統一）
PHP 標準の `array_*` / `str_*` 関数群は廃止し、Godot 標準の `snake_case` メソッドチェーンに統一する。実行時のラッパー生成は行わず、トランスパイル時に GDScript のネイティブメソッドへ直接展開する。

- **GDScript 標準メソッドへ直接展開 (`GDArray` / `GDDictionary`):**
  - `->filter($fn)`, `->map($fn)`, `->any($fn)`, `->all($fn)`, `->reduce($fn, $init)`
  - `->is_empty()`, `->size()`, `->keys()`, `->values()`, `->has($k)`, `->append($v)`, `->pop_front()`, `->pop_back()`
- **ゼロコスト展開 Collection 補助メソッド:**
  - `->sum()` -> `float(arr.reduce(func(__acc, __x): return __acc + float(__x), 0.0))`
  - `->avg()` -> 空なら `-1.0`、それ以外は `sum / float(size)`
  - `->count($fn)` -> `filter(fn).size()`（引数なしは `size()`）
  - `->each($fn)` -> 文位置では `for __item in ...: fn.call(__item)`
  - `->pluck('key')` -> `map(func(__x): return __x.get("key"))`
  - `->first($fn, $default)` -> 最初に条件を満たす要素を返す IIFE へ展開
- **GDScript 標準 String メソッドへ直接展開 (`str($x)->...` / `GDString`):**
  - `->begins_with($s)`, `->ends_with($s)`, `->contains($s)`, `->split($delim)`, `->strip_edges()`, `->length()`, `->is_empty()`, `->to_lower()`, `->to_upper()`, `->replace($a, $b)`, `->substr($from, $len)`, `->find($s)` 等

### 8. 制御構文
- **`match ($x) { ... }`:**
  - 値マッチは GDScript の `match` 文（式として使う場合は IIFE）へ変換。複数条件 `A, B => v` は `A, B:` へ展開。
  - `match (true) { cond1 => v1, default => v2 }` は `if / elif / else` チェーンへ変換。
  - **網羅的 `match` の自動フォールバック:** GDScript の `match` は Enum 網羅性解析を行わないため、`default` を省略した `return match` には自動的に `_:\n\tpush_error("Unhandled match case")\n\treturn <default>` を補完する。
- **`foreach`:**
  - `foreach ($arr as $v)` -> `for v in arr:`（同型リテラル配列の場合は `for v: Type in [...]`）
  - `foreach ($dict as $k => $v)` -> `for k in dict:\n\tvar v = dict[k]`
- **`for`:**
  - `for ($i = $start; $i < $end; $i++)`（および `<=` / `+= 1`） -> `for i in range(start, end):`
  - 一般の `for` 文は `init` + `while` ループへ展開。

---

## IDEサポート（スタブファイル構成 & 自動生成）
トランスパイラと併せて、VSCode / PHPStan 用のスタブファイルと `.vscode/settings.json` をプロジェクト内に配置する（実行時は読み込まれない）。
- `stubs/phungd_stubs.php`: PhunGD 固有のスタブ（`GDArray<T>`, `GDDictionary<K, V>`, `GDString`, `await()`/`node()`/`unique_node()`/`sname()`/`npath()`/`preload()`/`collect()`/`dict()`/`str()`, Godot アトリビュート群）
- `stubs/godot_stubs_builtins.php` + `stubs/godot_stubs_classes_*.php` & `stubs/godot_api_types.json`: `phungd gen-stubs --from-godot`（内部で `godot --headless --dump-extension-api` を実行）により自動生成される Godot 4 全クラス・組み込み値型コンストラクタ＆定数・全ユーティリティ関数・全グローバル定数の PHP スタブおよび軽量型キャッシュ。
  - Intelephense のデフォルトファイルサイズ上限（1 MB）を超えないよう約 550 KB 単位で自動分割出力し、再生成時に古い分割ファイル・旧 `godot_stubs.php` を自動クリーンアップする（`--single-file` で単一ファイル出力も選択可）。
  - `stubs/godot_api_types.json` が存在する場合、`phungd` は自動で読み込み、組み込み値型一覧（`builtin_classes`）および外部 Godot API（`FileAccess::open()`, `Time::get_date_dict_from_system()`, `lerpf()`, `Vector2::$x` 等）の戻り値・プロパティ型も `@var` なしで自動推論する。

---

## 実装アーキテクチャ（GDExtension 流用前提）
最終的に Godot 4 の GDExtension（`godot-rust/gdext`）へそのまま組み込めるよう、Rust の Cargo Workspace 構成でトランスパイラ本体を分離する。

- `crates/phungd-core`: 外部依存ゼロの純粋 Rust トランスパイラライブラリ（`parse`, `transpile`, `transpile_with_symbols`, `SymbolTable`, `GodotApi`, `GodotTypeIndex`）
- `crates/phungd-cli`: CLI バイナリ（`phungd` — `build` / `--watch` 監視 / `check` 検証 / `gen-stubs` スタブ自動生成）
- `crates/phungd-gdext`: `phungd-core` をそのままリンクする Godot 4 GDExtension ライブラリ（`PhunGDTranspiler` クラスを公開）
- `addons/phungd/`: 薄い GDScript `EditorPlugin`（保存時自動トランスパイル・ツールメニュー・エラー表示）+ `phungd.gdextension`（GitHub Actions により Windows / Linux / macOS Universal バイナリを自動ビルド）
