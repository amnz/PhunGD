# GDPHPScript (v0.2 PHP-Strict MVP) トランスパイラ仕様書

## 概要
**100%有効なPHP 8.6構文**で記述された Godot 4 専用スクリプト（`.gdphp`）を、完全互換の `.gd` (GDScript) へ変換するトランスパイラ。
VSCode の既存 PHP 拡張（Intelephense 等）や PHPStan の補完・静的解析をそのまま利用できるよう、PHP の構文エラーになる独自文法は一切導入しない。

## 基本設計方針
- **ファイル先頭:** 標準の `<?php` を使用（VSCode の `files.associations` で `"*.gdphp": "php"` を設定して編集）。
- **1ファイル = 1クラス:** `class Foo extends Bar` -> `class_name Foo` + `extends Bar`。`namespace` は非サポート。
- **実行基盤:** 100% GDScript VM 上で実行（独自ランタイム不要）。
- **切り捨てるPHPの負債:** 例外（`try/catch/throw`）、参照渡し（`&$var`）、`yield`、緩い比較（`==` / `!=`）、可変変数（`$$var`）、`eval`、マジックメソッド（`__call` 等）、`array_*` 組み込み関数群。

---

## 変換マッピング

### 1. クラス・メンバー・可視性
- `class Name extends Parent { ... }` -> `class_name Name\nextends Parent`
- `public const string NAME = "val";` -> `const NAME: String = "val"`
- `public int $hp = 100;` -> `var hp: int = 100`
- **可視性 (`private`, `protected`, `public private(set)`):**
  - トランスパイル時の静的チェックにのみ使用し、出力は通常の `var` / `func`。
- **Property Hooks (PHP 8.4+):**
  - `public int $hp = 100 { get => ...; set => ...; }` -> GDScript の `get:` / `set(value):` 構文へ変換。
- **親メソッド呼び出し:** `parent::_ready()` -> `super._ready()`

### 2. 型システムとジェネリクス（PHPDoc連携）
PHPの予約語（`array` 等）との衝突を避け、Godotコレクション用のスタブクラス `GDArray` / `GDDictionary` を使用する。ジェネリクスは PHPDoc から読み取る。

- **基本型:**
  - `int`, `float`, `bool`, `void` -> そのまま
  - `string` -> `String`
  - `mixed` -> 型注釈なし（Variant）
  - `GDArray` -> `Array`、`GDDictionary` -> `Dictionary`
- **ジェネリクス（PHPDocから展開）:**
  - `/** @var GDArray<int> */ public GDArray $scores;` -> `var scores: Array[int]`
  - `/** @var GDDictionary<string, int> */ public GDDictionary $map;` -> `var map: Dictionary[String, int]`
  - `@param` / `@return` の型引数も同様に引数・戻り値の型注釈へ展開。

### 3. アトリビュート（Godotアノテーション・特殊宣言）
PHP 8 の Attribute を使用し、IDEの構文チェックを維持する。

- `#[Tool]` -> `@tool`
- `#[Export]` / `#[ExportRange(0, 100)]` -> `@export` / `@export_range(0, 100)`
- `#[OnReady('%ScoreLabel')] private Label $scoreLabel;` -> `@onready var scoreLabel: Label = %ScoreLabel`
- `#[Signal] public function cleared(int $stageId): void {}` -> `signal cleared(stageId: int)`
- `#[Preload('res://scenes/cell.tscn')] private const PackedScene CELL_SCENE;`
  - ※ PHP の `const` に直接関数呼び出しは書けないため、Attribute で `const CELL_SCENE: PackedScene = preload("res://scenes/cell.tscn")` へ展開する。

### 4. 変数・演算子・式
- `$this->foo` -> `self.foo`（または `foo`）
- `$var` -> `var`（`$` を除去）
- `->` -> `.`、`::` -> `.`
- `===` / `!==` -> `==` / `!=`
- `&&` / `||` / `!` -> `and` / `or` / `not`
- キャスト: `(int) $x`, `(float) $x`, `(bool) $x`, `(string) $x` -> `int(x)`, `float(x)`, `bool(x)`, `str(x)`
- 三項演算子: `$c ? $a : $b` -> `a if c else b`
- Null合体演算子:
  - `$dict[$k] ?? $def` -> `dict.get(k, def)`
  - `$x ?? $def` -> `x if x != null else def`
- 配列・辞書リテラル:
  - `[1, 2, 3]` -> `[1, 2, 3]`
  - `['a' => 1]` -> `{"a": 1}`
  - 空リテラル `[]` は左辺・戻り値の型が `GDDictionary` なら `{}`、それ以外は `[]`。
- `sprintf(fmt, a, b)` -> `fmt % [a, b]`

### 5. Godot専用ヘルパー関数（記号衝突の回避）
PHPの構文と衝突する Godot 固有機能は組み込み関数として記述し、トランスパイル時にネイティブ構文へ展開する。

- `await($expr)` -> `await expr`
- `node('Sprite2D')` -> `$Sprite2D`
- `unique_node('ScoreLabel')` -> `%ScoreLabel`
- `sname('ui_accept')` -> `&"ui_accept"`
- `npath('Player/Sprite')` -> `^"Player/Sprite"`
- `preload('res://...')` -> `preload("res://...")`（式の中で使用する場合）
- `collect([1, 2, 3])` -> `[1, 2, 3]`（リテラルに直接メソッドチェーンを繋ぐためのゼロコスト記述補助）

### 6. 関数型構文（PHP 8.6 コア機能）
- **アロー関数:** `fn($x) => expr` -> `func(x): return expr`
- **First-class Callable:** `$this->onHit(...)` -> `self.onHit`
- **部分関数適用 (PFA):**
  - `foo($a, ?)` -> `func(__p0): return foo(a, __p0)`
  - 複数の `?` は `__p0, __p1, ...` へ順番に展開。プレースホルダー以外の引数は生成時に一時変数へ束縛し、PHP 8.6 と同じ即時評価セマンティクスを再現する。
- **パイプ演算子 (`|>`):**
  - `$x |> f(?) |> g(?, 10)` -> 中間変数またはネスト呼び出し `g(f(x), 10)` へ展開。

### 7. ゼロコストCollectionメソッド（`GDArray` / `GDDictionary`）
PHP標準の `array_*` 関数群は廃止し、Laravel Collection / Kotlin 風のメソッドチェーンに統一する。実行時のラッパー生成は行わず、トランスパイル時に GDScript の配列メソッドへ直接展開する。

- **GDScript標準メソッドへ直接展開:**
  - `->filter($fn)`, `->map($fn)`, `->any($fn)`, `->all($fn)`, `->reduce($fn, $init)`
  - `->is_empty()`, `->size()`, `->keys()`, `->values()`, `->has($k)`, `->append($v)`, `->pop_front()`
- **インライン展開（または静的ヘルパー `GDPHP` 呼び出し）:**
  - `->sum()` -> `reduce(func(a, b): return a + b, 0.0)`
  - `->avg()` -> 空なら `-1.0`、それ以外は `sum / float(size)`
  - `->count($fn)` -> `filter(fn).size()`（引数なしは `size()`）
  - `->each($fn)` -> `for __item in ...: fn.call(__item)`
  - `->pluck('key')` -> `map(func(x): return x.get("key"))`
  - `->first($fn, $default)` -> 最初に条件を満たす要素を返すヘルパーへ展開

### 8. 制御構文
- **`match ($x) { ... }`:**
  - 値マッチは GDScript の `match` 文（式として使う場合は即時実行ラムダまたは一時変数への代入）へ変換。
  - `match (true) { cond1 => v1, default => v2 }` は `if / elif / else` チェーンへ変換。
- **`foreach`:**
  - `foreach ($arr as $v)` -> `for v in arr:`
  - `foreach ($dict as $k => $v)` -> `for k in dict:\n\tvar v = dict[k]`

---

## IDEサポート（スタブファイル構成）
トランスパイラと併せて、VSCode / PHPStan 用のスタブファイル（`gdphp_stubs.php`）をプロジェクト内に配置する（実行時は読み込まれない）。
- `GDArray<T>` / `GDDictionary<K, V>` の `@template` 付きクラス定義
- `await()`, `node()`, `unique_node()`, `sname()`, `npath()`, `preload()`, `collect()` の関数定義
- `#[Tool]`, `#[Export]`, `#[OnReady]`, `#[Signal]`, `#[Preload]` の Attribute クラス定義
- Godot エンジンAPI（`RefCounted`, `Node`, `FileAccess`, `JSON`, `Time` 等）の型スタブ