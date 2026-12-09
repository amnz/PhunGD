# PhunGD

**PhunGD** (`.phun`) は、**100% 有効なモダン PHP（PHP 8.6 準拠）** で Godot 4 スクリプトを記述し、ランタイム依存ゼロのネイティブ **GDScript (`.gd`)** へ変換する Rust 製トランスパイラです。

- **ゼロランタイム:** 100% ネイティブ GDScript へ展開され、Godot 4 の GDScript VM 上でそのまま動作します。
- **モダン PHP 8.6 構文:** `enum`、`interface`、`trait`、`match`、Property Hooks、`public private(set)`、Attributes、パイプ演算子 (`|>`)、部分関数適用 (PFA: `?`)、First-class Callable (`...`) をサポート。
- **古い PHP 記法の排除:** `array_*` / `str_*` などのグローバル関数群や緩い比較 (`==`) 等のレガシー構文は禁止し、Godot 標準の `snake_case` メソッドチェーンへ統一します。
- **既存 PHP ツール対応:** VSCode（Intelephense）や PHPStan の型補完・静的解析を活用できます。
- **Godot 4 GDExtension プラグイン対応:** Godot エディタ上で `.phun` の保存を自動検知して `.gd` を生成するエディタプラグイン（`addons/phungd/`）と CLI の両方を提供しています（実行時エクスポートに DLL 同梱不要）。

---

## インストール（Godot 4 GDExtension プラグイン）

**対応バージョン:** Godot 4.4 以降（4.4 / 4.5 / 4.6 / 4.7 動作確認済み）  
利用者は Rust や CLI をインストールする必要はありません。

### 1. アドオンをダウンロードして配置
1. [GitHub Releases](https://github.com/amnz/PhunGD/releases) から **`phungd-godot-addon.zip`** をダウンロードします。
2. 自分の Godot プロジェクトのルート（`res://`）に展開します。以下のように配置されれば完了です。
   ```text
   <your-godot-project>/
   ├── addons/
   │   └── phungd/
   │       ├── plugin.cfg
   │       ├── phungd.gdextension
   │       ├── plugin.gd
   │       ├── config.gd
   │       ├── cli.gd
   │       └── bin/
   │           ├── phungd_gdext.windows.x86_64.dll
   │           ├── libphungd_gdext.linux.x86_64.so
   │           └── libphungd_gdext.macos.universal.dylib
   └── stubs/
       └── phungd_stubs.php
   ```

> **ソースからローカルビルドする場合:**
> `cargo build -p phungd-gdext --release` を実行し、生成されたバイナリ（Windows なら `target/release/phungd_gdext.dll`）を `addons/phungd/bin/phungd_gdext.windows.x86_64.dll` 等へコピーしてください。

### 2. Godot エディタでプラグインを有効化
1. Godot エディタでプロジェクトを開き、**`プロジェクト` → `プロジェクト設定` → `プラグイン`** タブを開きます。
2. **`PhunGD`** にチェックを入れて有効化します。
3. 有効化すると以下が利用可能になります：
   - プロジェクト内の `.phun` ファイルの保存を自動検知して同階層に `.gd` を再生成（エラーは Godot の出力／エラーパネルへ表示）
   - **`プロジェクト` → `ツール`** メニューへのコマンド追加：
     - `PhunGD: Rebuild All (.phun -> .gd)`
     - `PhunGD: Check All (.phun)`
     - `PhunGD: Generate Godot Stubs`

### 3. `.phun` ソースディレクトリと `.gd` 出力ディレクトリを分ける（任意）
デフォルトではプロジェクト全体（`res://`）をスキャンして各 `.phun` と同階層に `.gd` を生成しますが、**`プロジェクト設定` → `PhunGD`**（または `project.godot`）で分離できます。

```ini
[phungd]
source_dir="res://phun"     # .phun ソースのルート（相対パスや res:// 外の ../phun 等も指定可）
output_dir="res://scripts"  # .gd の出力先（空文字 "" にすると従来通り .phun と同階層へ出力）
stubs_dir="res://stubs"     # PHP スタブ & godot_api_types.json の出力先
```

`output_dir` を設定した場合、サブディレクトリ構造を保ったまま出力されます（例：`res://phun/ui/board_view.phun` → `res://scripts/ui/board_view.gd`）。

### 4. Godot エディタを使わずヘッドレスで実行する（`addons/phungd/cli.gd`）
VSCode で編集し `godot --path .` で直接デバッグ起動するワークフローでは、`phungd.exe` を別途インストールしなくてもアドオン同梱の `cli.gd` 経由で GDExtension をそのまま実行できます（`project.godot` の `[phungd]` 設定を自動で読み込みます）。

```powershell
# .phun -> .gd ビルドしてそのままゲーム起動
godot --headless --path . --script res://addons/phungd/cli.gd && godot --path .

# サブコマンド & ディレクトリ上書き指定
godot --headless --path . --script res://addons/phungd/cli.gd -- build --src res://phun --out res://scripts
godot --headless --path . --script res://addons/phungd/cli.gd -- check
godot --headless --path . --script res://addons/phungd/cli.gd -- gen-stubs
```

### 5. VSCode (Intelephense) で補完を有効化
1. Godot エディタ上で **`プロジェクト` → `ツール` → `PhunGD: Generate Godot Stubs`** を 1 回実行します。
   - `res://stubs/godot_stubs_builtins.php` + `res://stubs/godot_stubs_classes_1.php`, `_2.php`...（Intelephense の 1MB 上限を回避するため約 550KB 単位に自動分割された全クラススタブ）と、`res://stubs/godot_api_types.json`（外部 API 自動型推論用キャッシュ）が生成されます。
   - これら自動生成ファイルは `.gitignore`（`/stubs/godot_stubs_*.php`, `/stubs/godot_api_types.json`）に追加して問題ありません。
2. VSCode 拡張 **PHP Intelephense** をインストールし、プロジェクトの `.vscode/settings.json` に以下を追加します：
   ```json
   {
     "files.associations": {
       "*.phun": "php"
     },
     "intelephense.files.associations": [
       "*.php",
       "*.phtml",
       "*.phun"
     ],
     "intelephense.environment.phpVersion": "8.6.0",
     "intelephense.environment.includePaths": [
       "stubs"
     ],
     "intelephense.files.maxSize": 5000000
   }
   ```

*(※ Godot エディタを使わず CLI 単体や CI で利用したい場合は [CLI の使い方と VSCode セットアップ](#cli-の使い方と-vscode-セットアップ) を参照してください。)*

---

## 目次

1. [インストール（Godot 4 GDExtension プラグイン）](#インストールgodot-4-gdextension-プラグイン)
2. [記述時の絶対ルール（Quick Reference / LLM 向け要約）](#記述時の絶対ルールquick-reference--llm-向け要約)
3. [基本構文（クラス・定数・プロパティ・メソッド）](#基本構文クラス定数プロパティメソッド)
4. [型システムとローカル変数の静的型付け](#型システムとローカル変数の静的型付け)
5. [Godot アノテーション（PHP Attributes）](#godot-アノテーションphp-attributes)
6. [Enum と複数ファイル参照](#enum-と複数ファイル参照)
7. [Interface（静的チェック + ゼロコスト型消去）](#interface静的チェック--ゼロコスト型消去)
8. [Trait（ゼロコスト Mixin 展開）](#traitゼロコスト-mixin-展開)
9. [モダン PHP 8.4〜8.6 構文（match / パイプ / PFA / Property Hooks）](#モダン-php-8486-構文match--パイプ--pfa--property-hooks)
10. [コレクションと文字列操作（`collect` / `dict` / `str`）](#コレクションと文字列操作collect--dict--str)
11. [Godot 固有機能のヘルパー関数](#godot-固有機能のヘルパー関数)
12. [使用できない記法（禁止リスト & 書き換えガイド）](#使用できない記法禁止リスト--書き換えガイド)
13. [CLI の使い方と VSCode セットアップ](#cli-の使い方と-vscode-セットアップ)
14. [ディレクトリ構成](#ディレクトリ構成)

---

## 記述時の絶対ルール（Quick Reference / LLM 向け要約）

`.phun` ファイルを記述・生成する際は、以下のルールに従ってください。

| 項目 | ルール（OK） | 禁止（NG） |
| :--- | :--- | :--- |
| ファイル構成 | 先頭 `<?php`、**1 ファイル = 1 `class` / 1 `enum` / 1 `interface` / 1 `trait`** | `namespace` の使用、1 ファイルに複数クラス |
| 比較演算子 | 厳密比較 **`===` / `!==`** のみ使用 | 緩い比較 `==` / `!=`（コンパイルエラー） |
| 配列・辞書操作 | **`GDArray` / `GDDictionary` の `snake_case` メソッド** + `collect()` / `dict()` | `array_*`, `count()`, `in_array()`, `sort()` 等 |
| 文字列操作 | **`str($x)->...` の `snake_case` メソッド**（Godot `String` API 準拠） | `str_*`, `strlen()`, `substr()`, `trim()`, `explode()`, `implode()` 等 |
| 許可された標準関数 | **`sprintf()`**（`% [...]` へ展開）、**`intdiv()`**（整数除算）、**`typeof()`** | 上記以外の PHP レガシーグローバル関数 |
| 型名・予約語回避 | **`GDObject`**, **`GDArray`**, **`GDDictionary`**, **`GDString`**, `callable` | PHP の素の `array` を戻り値・引数型に使う、`Object` クラス定義 |
| ローカル変数の型 | 自明な式は自動推論。外部 Godot API の戻り値には **`/** @var Type $x */`** を付ける | 意図しない Variant の放置（Variant にしたい場合は `@var mixed`） |
| 変数名 | GDScript 予約語以外を使用 | `$match`, `$in`, `$pass`, `$is`, `$func`, `$var`, `$signal` 等（予約語衝突エラー） |
| 禁止された PHP 機能 | — | `try`/`catch`/`throw`, `&$var`（参照渡し）, `use (&$var)`, `yield`, `eval`, `$$var` |

---

## 基本構文（クラス・定数・プロパティ・メソッド）

1 ファイルに 1 つの `class`（または `enum` / `interface`）を定義します。

```php
<?php

class Player extends CharacterBody2D
{
    public const string DEFAULT_NAME = 'Hero';
    public const int MAX_HP = 100;

    public int $hp = 100;
    private float $speed = 240.0;

    public function __construct(int $initial_hp = 100)
    {
        $this->hp = $initial_hp;
    }

    public function _ready(): void
    {
        parent::_ready();
    }

    public static function clamp_hp(int $value): int
    {
        return $value < 0 ? 0 : ($value > self::MAX_HP ? self::MAX_HP : $value);
    }
}
```

変換後の GDScript：

```gdscript
class_name Player
extends CharacterBody2D

const DEFAULT_NAME: String = "Hero"
const MAX_HP: int = 100

var hp: int = 100
var speed: float = 240.0


func _init(initial_hp: int = 100):
	self.hp = initial_hp


func _ready() -> void:
	super._ready()


static func clamp_hp(value: int) -> int:
	return 0 if value < 0 else (MAX_HP if value > MAX_HP else value)
```

### 主な変換対応
- `class Name extends Parent` → `class_name Name` + `extends Parent`
- `__construct(...)` → `_init(...)`（`public int $hp = 100` のコンストラクタ引数昇格にも対応）
- `private` / `protected` / `public private(set)` / `readonly` はクラス間の不正アクセスをトランスパイル時に静的検証（静的プロパティ含む）
- `parent::foo()` → `super.foo()`
- `self::CONST` / `self::$static_prop` / `self::method()` → `CONST` / `static_prop` / `method()`（他クラスは `Foo::$prop` → `Foo.prop`）
- `$this->prop` / `$this->method()` → `self.prop` / `self.method()`
- **Godot 組み込み値型（`Vector2`, `Vector2i`, `Color`, `Rect2`, `PackedVector2Array` 等）の `new` 構文 & ゼロコスト演算子メソッド:**
  - `new Vector2i(-1, 0)` → `Vector2i(-1, 0)`、`new Color('#8FD18E')` → `Color("#8FD18E")`（`.new()` を付けずに値型コンストラクタへ直接展開）
  - PHP 8.1+ の「New in Initializers」に準拠しているため、`public const array DIRS = [new Vector2i(-1, 0)];` やプロパティ初期値・デフォルト引数にも Intelephense エラーゼロで記述可能（従来の `Vector2i(-1, 0)` 関数形式も後方互換で動作）
  - **演算子メソッド（Intelephense の演算子型エラー `P1006` 回避）:** PHP には演算子オーバーロードが無いため、組み込み値型には `->add($rhs)` / `->sub($rhs)` / `->mul($rhs)` / `->div($rhs)` / `->mod($rhs)` / `->neg()` をスタブ自動生成し、トランスパイル時に優先順位を保ってネイティブ演算子（`cur + dir`, `(cur + dir) * 2`, `-dir`）へゼロコスト展開します（`$cur->add($dir)->x` のように戻り値型も自動推論されます）
  - `Vector2::ZERO` / `Color::WHITE` 等の組み込み定数や、`JavaScriptBridge::eval(...)` のような PHP 予約語メソッド名にも対応
- `&&` / `||` / `!` → `and` / `or` / `not`
- `(int)` / `(float)` / `(bool)` / `(string)` → `int()` / `float()` / `bool()` / `str()`
- `$dict[$key] ?? $default` → `dict.get(key, default)`
- `$x ?? $default` → `(x if x != null else default)`
- `$arr[] = $val;` → `arr.append(val)`
- `++$i;` / `$i++;` / `--$i;` / `$i--;` → `i += 1` / `i -= 1`
- `for ($i = $start; $i < $end; ++$i)`（または `$i++`） → `for i in range(start, end):`
- `foreach ($arr as $v)` → `for v in arr:`
- `foreach ($dict as $k => $v)` → `for k in dict:\n\tvar v = dict[k]`

---

## 型システムとローカル変数の静的型付け

### 1. 基本型と PHPDoc ジェネリクス

Godot の型付き配列・辞書は PHPDoc のジェネリクスから自動展開されます。

```php
/** @var GDArray<int> */
public GDArray $scores; // -> var scores: Array[int]

/** @var GDDictionary<string, int> */
public GDDictionary $counts; // -> var counts: Dictionary[String, int]

/** @var GDDictionary<string, GDDictionary<string, mixed>> */
public GDDictionary|array $data = [
    'settings' => ['sfx' => true],
    'stages' => [], // 親の PHPDoc 値型が GDDictionary のため `{}` へ展開
];
```

> **Note:** PHP の文法上、`public GDDictionary $data = [...]` のようにオブジェクト型プロパティへ配列リテラルをデフォルト値として書けないため、初期値を持つ辞書プロパティは `public GDDictionary|array $data = [...]`（配列は `GDArray|array`）と記述します。トランスパイル時に `Dictionary` / `Array` へ正規化されます。

### 2. ローカル変数の静的型付けルール（重要）

PHP にはローカル変数の型宣言構文（`int $x = 0;`）がないため、PhunGD では以下の優先順位で GDScript の静的型（`: Type`）を出力します。

1. **明示的な `/** @var Type $x */` を最優先（Variant を使わない）**
   外部 Godot API（`FileAccess::open`, `Time::get_date_dict_from_system` 等）の戻り値を受け取る変数に `@var` を付けると、確実に静的型が出力されます。
   ```php
   /** @var ?FileAccess $file */
   $file = FileAccess::open(self::SAVE_PATH, FileAccess::READ);
   // -> var file: FileAccess = FileAccess.open(SAVE_PATH, FileAccess.READ)

   /** @var string $text */
   $text = $file->get_as_text();
   // -> var text: String = file.get_as_text()
   ```
2. **トランスパイラによる自動型推論**
   リテラル、キャスト、比較・論理・算術演算、三項演算子、`sprintf` / `intdiv`、自クラスおよび別ファイルの型付きメソッド呼び出し、`GDArray` / `GDDictionary` / `GDString` メソッド、Enum ケース、`Callable` 等は `@var` を書かなくても自動で `: Type` が付きます。
   ```php
   $key = (string) $radius;                       // -> var key: String = str(radius)
   $is_new = ($prev < 0.0) || ($elapsed < $prev); // -> var is_new: bool = ...
   $parts = str($date_key)->split('-');           // -> var parts: PackedStringArray = date_key.split("-")
   ```
3. **意図的な Variant**
   外部 API の戻り値で `@var` を省略した場合、または明示的に `/** @var mixed $x */` を付けた場合は `var x = ...`（Variant）になります。
   ```php
   $parsed = JSON::parse_string($text); // -> var parsed = JSON.parse_string(text)
   ```

---

## Godot アノテーション（PHP Attributes）

PHP 8 の Attribute を使って Godot 4 のアノテーションを記述します。

```php
<?php

#[Tool]
class StageCell extends Node2D
{
    #[Preload('res://scenes/spark.tscn')]
    private const PackedScene SPARK_SCENE;

    /** @var GDArray<Vector2i> */
    #[Init([new Vector2i(-1, 0), new Vector2i(1, 0)])]
    public const array DIRS = [];

    /** @var Color */
    #[Init(new Color('#E55353'))]
    public const ERROR_COLOR = null;

    #[Export]
    #[Init(new Color('#8FD18E'))]
    public Color $accent;

    #[Export]
    public int $cell_id = 0;

    #[ExportRange(0, 100)]
    public int $hp = 100;

    #[OnReady('%ScoreLabel')]
    private Label $score_label;

    #[Signal]
    public function cleared(int $stage_id): void {}

    #[Signal('sfx_name: string', 'pitch_jitter: float')]
    public Signal $sfx_requested;
}
```

変換後：

```gdscript
@tool
class_name StageCell
extends Node2D

const SPARK_SCENE: PackedScene = preload("res://scenes/spark.tscn")
const DIRS: Array[Vector2i] = [Vector2i(-1, 0), Vector2i(1, 0)]
const ERROR_COLOR: Color = Color("#E55353")

@export
var accent: Color = Color("#8FD18E")
@export
var cell_id: int = 0
@export_range(0, 100)
var hp: int = 100
@onready var score_label: Label = %ScoreLabel
signal cleared(stage_id: int)
signal sfx_requested(sfx_name: String, pitch_jitter: float)
```

### `#[Signal]` の使い分け（メソッド形式 vs `Signal` プロパティ形式）

PhunGD ではシグナルを 2 通りの方法で宣言できます。用途に応じて使い分けてください。

- **`emit` のみで事足りる場合 → メソッド形式（`#[Signal] public function ...`）**
  - `$this->cleared($stage_id);` のようにメソッド呼び出しすると、トランスパイル時に `self.cleared.emit(stage_id)` へ自動展開されます（`$this->cleared(...)` も `self.cleared.emit` になります）。
  - PHP メソッドの引数型がそのまま効くため、**VSCode（Intelephense）入力中でも引数の個数・型チェックがリアルタイムに機能**します。
- **`connect` / `disconnect` / `await` など `emit` 以外も使いたい場合 → `Signal` プロパティ形式（`#[Signal(...)] public Signal $...;`）**
  - 引数なしは `#[Signal] public Signal $board_cleared;`、引数ありは `#[Signal('sfx_name: string', 'pitch_jitter: float')]`（または `#[Signal(['sfx_name' => 'string', 'pitch_jitter' => 'float'])]`）と記述します。
  - Godot 4 のファーストクラス `Signal` として、`$this->sfx_requested->emit('ui_click', 0.05)`・`$board->sfx_requested->connect($this->on_sfx(...))`・`await($board->sfx_requested)` が Intelephense エラーゼロでそのまま書けます。
  - さらに、PhunGD トランスパイル時に `->emit(...)` の**引数個数・型不一致をコンパイルエラーとして静的検出**します。
  - Godot 組み込みクラスのシグナル（`$button->pressed` / `$timer->timeout` / `$this->ready` 等）も `phungd gen-stubs` により `public Signal $...;` として自動スタブ生成されます。

---

## Enum と複数ファイル参照

PHP 8.1+ の `enum` を 1 ファイルで定義し、別の `.phun` ファイルから型注釈・値参照・`match` でそのまま利用できます。

### 定義側（`scripts/damage_element.phun`）

```php
<?php

enum DamageElement: int
{
    case Physical = 0;
    case Fire = 1;
    case Ice = 2;
    case Lightning = 3;
    case Poison = 4;
}
```

生成される GDScript（`DamageElement.Fire` でアクセスでき、`DamageElement.Type` で型注釈・`@export` ドロップダウンも効きます）：

```gdscript
class_name DamageElement
extends RefCounted

enum Type {
	Physical = 0,
	Fire = 1,
	Ice = 2,
	Lightning = 3,
	Poison = 4,
}

const Physical := Type.Physical
const Fire := Type.Fire
const Ice := Type.Ice
const Lightning := Type.Lightning
const Poison := Type.Poison
```

*(※ `enum StatusKey: string` のような string-backed enum は `const Key: String = "..."` へ展開され、参照側の型注釈は `String` になります。)*

### 参照側（別ファイル）

```php
#[Export]
public DamageElement $default_element = DamageElement::Physical;
// -> @export
//    var default_element: DamageElement.Type = DamageElement.Physical

public function get_element_label(DamageElement $elem): string
{
    return match ($elem) {
        DamageElement::Physical => '物理',
        DamageElement::Fire => '炎',
        DamageElement::Ice => '氷',
        DamageElement::Lightning => '雷',
        DamageElement::Poison => '毒',
    };
}
```

> **Note:** PHP では全ケース網羅の `match` に `default` を省略できます。GDScript 4 は Enum の網羅性解析を行わないため、`default` のない `return match` にはトランスパイラが自動で `_:` フォールバック（`push_error` + 型デフォルト値 `return`）を補完します。

---

## Interface（静的チェック + ゼロコスト型消去）

GDScript にはない多重実装可能な `interface` を、TypeScript と同様の**コンパイル時検証 + ゼロコスト型消去**でサポートします。

### 1. Interface 定義（`scripts/damageable.phun`）

```php
<?php

interface Damageable
{
    public function take_damage(float $amount, DamageElement $elem): float;
    public function is_alive(): bool;
    public function get_display_name(): string;
}
```

- `interface` ファイル自体は **`.gd` ファイルを出力しません**（ランタイムコスト 0）。
- `interface Child extends ParentA, ParentB` のような多重継承にも対応しています。

### 2. 実装クラス（`scripts/training_dummy.phun`）

```php
<?php

class TrainingDummy extends RefCounted implements Damageable
{
    public float $hp = 100.0;

    public function take_damage(float $amount, DamageElement $elem): float
    {
        $this->hp = ($this->hp - $amount) > 0.0 ? ($this->hp - $amount) : 0.0;
        return $amount;
    }

    public function is_alive(): bool
    {
        return $this->hp > 0.0;
    }

    public function get_display_name(): string
    {
        return 'Training Dummy';
    }
}
```

- トランスパイル時に必須メソッド・`static` 修飾子・引数数の整合性を検証し、未実装があればコンパイルエラーになります。
- 出力される `.gd` からは `implements Damageable` が消去されます。

### 3. 利用側と `instanceof`（`scripts/combat_resolver.phun`）

```php
<?php

class CombatResolver extends RefCounted
{
    public function strike(Damageable $target, float $raw_damage, DamageElement $elem): float
    {
        if (!$target->is_alive()) {
            return 0.0;
        }
        // Interface のメソッド戻り値型も自動推論される -> var dealt: float = ...
        $dealt = $target->take_damage($raw_damage, $elem);
        return $dealt;
    }

    public function try_strike(mixed $candidate, float $raw_damage, DamageElement $elem): float
    {
        if ($candidate instanceof Damageable) {
            return $this->strike($candidate, $raw_damage, $elem);
        }
        return -1.0;
    }
}
```

変換後：

```gdscript
class_name CombatResolver
extends RefCounted


func strike(target: Object, raw_damage: float, elem: DamageElement.Type) -> float:
	if not target.is_alive():
		return 0.0
	var dealt: float = target.take_damage(raw_damage, elem)
	return dealt


func try_strike(candidate, raw_damage: float, elem: DamageElement.Type) -> float:
	if (candidate != null and candidate.has_method("take_damage") and candidate.has_method("is_alive") and candidate.has_method("get_display_name")):
		return self.strike(candidate, raw_damage, elem)
	return -1.0
```

- 通常クラスに対する `$node instanceof Node2D` は GDScript ネイティブの `node is Node2D` に変換されます。

---

## Trait（ゼロコスト Mixin 展開）

GDScript の単一継承の制約を突破するため、PHP の `trait` を**コンパイル時にクラスへ直接インライン展開**します。

### 1. Trait 定義（`scripts/has_health.phun`）

定数・プロパティ・`#[Export]`・`#[Signal]`・メソッド・ネストした `use OtherTrait;` をまとめて定義できます。Trait ファイル自体は `.gd` を出力しません。

```php
<?php

trait HasHealth
{
    #[Export]
    public float $max_hp = 100.0;

    public float $hp = 100.0;

    #[Signal]
    public function hp_changed(float $current, float $max): void {}

    public function heal(float $amount): void
    {
        $next = $this->hp + $amount;
        $this->hp = $next > $this->max_hp ? $this->max_hp : $next;
    }

    public function is_alive(): bool
    {
        return $this->hp > 0.0;
    }
}
```

### 2. クラスへの合成（`use HasHealth;` + `implements Damageable`）

```php
<?php

class TrainingDummy extends RefCounted implements Damageable
{
    use HasHealth;

    public string $name = 'Training Dummy';
    public DamageElement $weakness = DamageElement::Fire;

    public function take_damage(float $amount, DamageElement $elem): float
    {
        $multiplier = ($elem === $this->weakness) ? 1.5 : 1.0;
        $actual = $amount * $multiplier;
        $this->hp = ($this->hp - $actual) > 0.0 ? ($this->hp - $actual) : 0.0;
        return $actual;
    }

    public function get_display_name(): string
    {
        return $this->name;
    }
}
```

- `HasHealth` の `$max_hp`・`$hp`・`hp_changed` シグナル・`heal()`・`is_alive()` が `TrainingDummy` の `.gd` にそのまま展開されます。
- Trait 由来の `is_alive()` も `implements Damageable` の静的検証を満たします。
- クラス自身が同名メンバーを定義すればオーバーライドでき、複数 Trait 間で未解決の名前衝突がある場合はコンパイルエラーになります。

---

## モダン PHP 8.4〜8.6 構文（match / パイプ / PFA / Property Hooks）

### 1. `match` 式（値マッチ・複数条件・`match (true)`）

```php
// 複数条件の値マッチ -> GDScript `match`
public static function get_days_in_month(int $year, int $month): int
{
    return match ($month) {
        2 => (($year % 4 === 0 && $year % 100 !== 0) || ($year % 400 === 0)) ? 29 : 28,
        4, 6, 9, 11 => 30,
        default => 31,
    };
}

// 条件分岐マッチ -> `if / elif / else`
public static function get_stage_radius(int $stage_id): int
{
    return match (true) {
        $stage_id <= 3 => 2,
        $stage_id <= 12 => 3,
        $stage_id <= 21 => 4,
        default => 5,
    };
}
```

### 2. パイプ演算子 (`|>`) と部分関数適用 (PFA: `?`)

PHP 8.5 のパイプ演算子と PHP 8.6 の部分関数適用（`?`）を、クロージャー変数も含めてそのまま使えます。

```php
// アロー関数 & クロージャーの部分関数適用
$mul = fn(float $v, float $rate): float => $v * $rate;
$apply_crit = $mul(?, $crit_rate);
$apply_defense = fn(float $v, float $def): float => ($v - $def * 0.5) > 0.0 ? ($v - $def * 0.5) : 0.0;

// パイプ演算子による多段変換（ネスト呼び出しへゼロコスト展開）
return $base_damage
    |> $this->apply_element_mod(?, $elem, $weakness, $resist)
    |> $apply_crit(?)
    |> $apply_defense(?, $defense)
    |> self::clamp_damage(?, 1.0, self::MAX_DAMAGE);
```

- **即時評価の再現:** `$scale(?, $buff_rate, $this->get_bonus_flat($elem))` のようにプレースホルダー以外の引数に非自明な式がある場合、生成時に一時変数へ束縛して PHP 8.6 と同じ即時評価セマンティクスを再現します。
- **複数プレースホルダー:** `$combo(?, ?, $base_bonus)` → `(func(__p0, __p1): return combo.call(__p0, __p1, base_bonus))`
- **First-class Callable:** `$cb = $this->onHit(...);` → `var cb: Callable = self.onHit`
- **クロージャー変数の呼び出し:** `$fn($a, $b)` → `fn.call(a, b)` に自動変換されます。

### 3. Property Hooks & 非対称可視性 (PHP 8.4+)

```php
#[Export]
public private(set) int $hp = 100 {
    get => $this->hp;
    set => $this->hp = $value;
}
```

変換後：

```gdscript
@export
var hp: int = 100:
	get:
		return self.hp
	set(value):
		self.hp = value
```

### 4. 複数行クロージャー (`function (...) { ... }`)

コールバック等で複数行書きたい場合は通常の無名関数も使えます（GDScript のラムダは外側の変数を自動キャプチャするため `use ($bonus)` の値キャプチャはそのまま動作します。参照キャプチャ `use (&$bonus)` はエラー）。

```php
$calc = function (int $x) use ($bonus): int {
    $tmp = $x + $bonus;
    return $tmp * 2;
};
```

---

## コレクションと文字列操作（`collect` / `dict` / `str`）

PhunGD では PHP の古いグローバル関数（`array_*`, `str_*` 等）を廃止し、**Godot 標準の `snake_case` メソッドチェーン**に統一します。

### 1. 配列・辞書（`GDArray` / `GDDictionary` + `collect()` / `dict()`）

```php
// GDScript 標準メソッドへ直接展開
$stars = $this->data['hex_stages']->values()->count(
    fn(GDDictionary $rec): bool => (bool) ($rec['no_mistake'] ?? false)
);

// リテラルからチェーンを開始するゼロコスト補助
$total = collect([10, 20, 30])->sum();
$avg = $recent->avg(); // 空なら -1.0、それ以外は float 合計 / size

// 辞書リテラルを型安全に返すゼロコスト補助
return dict([
    'year' => (int) $parts[0],
    'month' => (int) $parts[1],
    'day' => (int) $parts[2],
]);
```

利用可能なゼロコスト拡張メソッド：
- 標準直結: `filter`, `map`, `any`, `all`, `reduce`, `is_empty`, `size`, `keys`, `values`, `has`, `get`, `append`, `pop_front`, `pop_back`, `erase`, `clear`
- 拡張展開: `sum()`, `avg()`, `count($fn = null)`, `each($fn)`, `pluck($key)`, `first($fn, $default = null)`

### 2. 文字列（`GDString` + `str()` + ダブルクォート補間）

```php
// ダブルクォート文字列補間 -> `"..." % [...]` へ自動展開（リテラル `%` も自動で `%%` エスケープ）
$msg = "HP: {$this->hp}/{$this->max_hp} (100% ready!)";
// -> var msg: String = "HP: %s/%s (100%% ready!)" % [self.hp, self.max_hp]

// 引数が string 型と確定している場合 -> `str()` を自動省略してゼロコスト展開
$parts = str($date_key)->split('-');             // -> var parts: PackedStringArray = date_key.split("-")
$clean = str($input)->strip_edges()->to_lower(); // -> var clean: String = input.strip_edges().to_lower()

// 引数が mixed / int 等の場合 -> `str()` キャストを自動維持
$matched = str($k)->begins_with($prefix);        // -> var matched: bool = str(k).begins_with(prefix)

// フォーマットと整数除算は sprintf / intdiv を使用
$date = sprintf('%04d-%02d-%02d', $year, $month, $day); // -> "%04d-%02d-%02d" % [year, month, day]
$mins = intdiv((int) $sec, 60);                         // -> var mins: int = int(sec) / 60
```

---

## Godot 固有機能のヘルパー関数

PHP 構文と衝突する Godot 固有表現はヘルパー関数で記述します（すべてゼロコスト展開）。

| PhunGD (`.phun`) | 生成 GDScript (`.gd`) | 用途 |
| :--- | :--- | :--- |
| `await($expr)` | `await expr` | シグナル / コルーチン待機 |
| `node('Sprite2D')` | `$Sprite2D` | 子ノード参照 |
| `unique_node('ScoreLabel')` | `%ScoreLabel` | シーン固有ノード参照 |
| `sname('ui_accept')` | `&"ui_accept"` | `StringName` リテラル |
| `npath('Player/Sprite')` | `^"Player/Sprite"` | `NodePath` リテラル |
| `preload('res://...')` | `preload("res://...")` | リソースのプリロード |
| `collect([...])` / `collect()` | `[...]` / `[]` | `GDArray` 構築・チェーン開始 |
| `dict([...])` / `dict()` | `{...}` / `{}` | `GDDictionary` 構築 |
| `str($x)` | `x` または `str(x)` | `GDString` メソッド呼び出し |

---

## 使用できない記法（禁止リスト & 書き換えガイド）

以下の PHP レガシー構文・関数は **トランスパイルエラー** になります。

| 禁止（NG） | 理由 | 正しい PhunGD の書き方（OK） |
| :--- | :--- | :--- |
| `$a == $b`, `$a != $b` | 暗黙型変換バグ防止 | `$a === $b`, `$a !== $b` |
| `array_map($fn, $arr)`, `array_filter(...)`, `array_*` | 古いグローバル配列関数 | `$arr->map($fn)`, `$arr->filter($fn)`, `collect([...])->...` |
| `count($arr)`, `sizeof($arr)`, `in_array($v, $arr)` | 古いグローバル配列関数 | `$arr->size()`, `$arr->has($v)` |
| `str_starts_with($s, $p)`, `str_contains(...)`, `str_*` | 古いグローバル文字列関数 | `str($s)->begins_with($p)`, `str($s)->contains($p)` |
| `explode('-', $s)`, `strlen($s)`, `trim($s)`, `substr(...)` | 古いグローバル文字列関数 | `str($s)->split('-')`, `str($s)->length()`, `str($s)->strip_edges()`, `str($s)->substr(...)` |
| `try { ... } catch (...) { ... }`, `throw` | GDScript に例外機構がない | 戻り値 / `null` チェックで処理 |
| `function foo(int &$x)` | 参照渡し非サポート | 戻り値またはオブジェクト/辞書経由 |
| `namespace App\Game;` | 1 ファイル = 1 グローバル `class_name` | 宣言せずフラットに記述 |
| `yield`, `eval(...)`, `$$var` | 動的実行・ジェネレータ非サポート | 通常のループ・メソッドで記述 |

---

## CLI の使い方と VSCode セットアップ

### CLI 実行

```powershell
# 単一ファイルを標準出力へトランスパイル
cargo run -p phungd-cli -- scripts/stats_manager.phun --stdout

# 単一ファイルを指定パスへ出力
cargo run -p phungd-cli -- scripts/stats_manager.phun -o target/stats_manager.gd

# ディレクトリ配下の全 .phun を一括トランスパイル（クロスファイル Enum / Interface / Trait を自動解決）
cargo run -p phungd-cli -- scripts -o target/generated

# ファイル変更を監視して自動再トランスパイル（--watch / -w）
cargo run -p phungd-cli -- scripts -o target/generated --watch

# .gd を出力せずプロジェクト全体の構文・型・Interface・Trait・可視性を一括チェック（CI 向け）
cargo run -p phungd-cli -- check scripts

# ローカルの Godot 実行ファイルから全クラス PHP スタブ & 型インデックスを自動生成
cargo run -p phungd-cli -- gen-stubs --from-godot

# テスト実行
cargo test --workspace
```

### VSCode (Intelephense) セットアップ & Godot 全 API スタブ

リポジトリ同梱の [.vscode/settings.json](.vscode/settings.json) と [stubs/phungd_stubs.php](stubs/phungd_stubs.php) に加え、初回セットアップ時に以下を 1 回実行すると、手元の Godot バージョンに完全一致した全 API スタブと型キャッシュが生成されます（`.gitignore` 対象）。

```powershell
cargo run -p phungd-cli -- gen-stubs --from-godot
```

- `stubs/godot_stubs_builtins.php` + `stubs/godot_stubs_classes_*.php`: Godot 全クラス・組み込み値型コンストラクタ＆定数・全ユーティリティ関数・全グローバル定数の Intelephense / PHPStan 用スタブ（Intelephense の 1MB 上限を回避するため約 550KB ごとに自動分割出力。`--single-file` で単一ファイル出力も可能）
- `stubs/godot_api_types.json`: `phungd` が自動読み込みする型キャッシュ。存在すると `FileAccess::open()` や `Time::get_date_dict_from_system()` などの外部 Godot API の戻り値も **`@var` なしで自動型推論**されます。

*(補足: パイプ `|>` は PHP 8.5、PFA `?` は PHP 8.6 の最新仕様のため、Intelephense のパーサバージョンによってはこれら 2 構文に警告波線が表示される場合があります。)*

---

## ディレクトリ構成

```text
PhunGD/
├── Cargo.toml                         # Rust Cargo Workspace
├── SPEC.md                            # 言語・トランスパイラ詳細仕様書
├── .github/workflows/
│   ├── ci.yml                         # Linux / Windows 自動テスト & GDExtension ビルドチェック
│   └── release.yml                    # Windows / Linux / macOS Universal 自動ビルド & Addon zip 配布
├── .vscode/
│   └── settings.json                  # *.phun の PHP 関連付け・Intelephense 設定
├── addons/phungd/                     # Godot 4 エディタプラグイン（パターン A: 自動トランスパイラ）
│   ├── plugin.cfg                     # EditorPlugin メタデータ
│   ├── phungd.gdextension             # 3 OS 向け GDExtension ライブラリ定義
│   └── plugin.gd                      # 薄い EditorPlugin ラッパー（自動監視・ツールメニュー）
├── stubs/
│   └── phungd_stubs.php               # PhunGD 固有のスタブ（godot_stubs.php 等は gen-stubs で自動生成）
├── crates/
│   ├── phungd-core/                   # トランスパイラ本体（外部依存ゼロ・GDExtension 流用前提）
│   ├── phungd-cli/                    # CLI バイナリ（phungd: build / --watch / check / gen-stubs）
│   └── phungd-gdext/                  # Godot 4 GDExtension ブリッジ（PhunGDTranspiler クラス）
└── scripts/                           # サンプルスクリプト群（.gd リファレンス & .phun 実装）
    ├── stats_manager.phun             # 統計・セーブ管理（Null合体・match・Collection・str() 等）
    ├── damage_element.phun            # Enum 定義サンプル
    ├── damage_calculator.phun         # クロスファイル Enum 参照・match・パイプ・クロージャー PFA
    ├── damageable.phun                # Interface 定義サンプル（型消去）
    ├── has_health.phun                # Trait 定義サンプル（ゼロコスト Mixin 展開）
    ├── training_dummy.phun            # Trait 合成 + Interface 実装クラスサンプル
    └── combat_resolver.phun           # Interface 型受け取り & instanceof サンプル
```
