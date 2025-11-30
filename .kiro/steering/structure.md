# Project Structure

## Organization Philosophy

ドメイン駆動 + レイヤード構成。Rustコアライブラリを共通基盤とし、各WASMモジュール（Popup、Content Script、Service Worker）がそれを利用する。JavaScriptは最小限のブリッジとして機能する。

## Directory Patterns

### Rust Core Library
**Location**: `/rust/core/`
**Purpose**: 全WASMモジュールで共有するコアビジネスロジック
**Example**: データモデル、暗号化、マッピングエンジン、動的値生成、パーサー

### WASM Modules
**Location**: `/rust/{popup,content,worker}-wasm/`
**Purpose**: 各Chrome Extension コンポーネント用のWASMエントリポイント
**Example**:
- `popup-wasm`: Popup UI用ロジック
- `content-wasm`: Content Script用DOM解析・入力処理
- `worker-wasm`: Service Worker用ストレージ管理

### Extension Files
**Location**: `/extension/`
**Purpose**: Chrome Extension マニフェストとフロントエンドファイル
**Example**:
- `manifest.json`: Extension設定
- `popup/`: Popup UI (HTML/CSS/JS)
- `content/`: Content Script (JS Bridge)
- `background/`: Service Worker
- `wasm/`: ビルド成果物

### Build Scripts
**Location**: `/scripts/`
**Purpose**: ビルド・デプロイ用スクリプト
**Example**: `build.sh`, `test.sh`

### E2E Tests
**Location**: `/e2e/`
**Purpose**: Playwrightによるエンドツーエンドテスト
**Example**:
- `e2e/*.spec.ts`: テストファイル
- `e2e/fixtures/`: テスト用HTMLページ

## Naming Conventions

- **Rust Files**: snake_case (`field_mapping.rs`)
- **Rust Modules**: snake_case (`mapping/`, `generator/`)
- **Rust Structs/Enums**: PascalCase (`DataSet`, `FieldValueType`)
- **JavaScript Files**: kebab-case または camelCase (`popup.js`, `content.js`)
- **HTML/CSS Files**: kebab-case (`popup.html`, `popup.css`)

## Rust Module Organization

```rust
// rust/core/src/lib.rs
pub mod models;      // データモデル定義・バリデーション
pub mod crypto;      // 暗号化/復号
pub mod mapping;     // マッピングエンジン
pub mod generator;   // 動的値生成
pub mod parser;      // インポート/エクスポート
pub mod i18n;        // 国際化サポート
pub mod migration;   // データマイグレーション
```

## Data Models (Core)

```rust
// 主要データ構造
DataSet          // テストデータセット
FieldValue       // 個々のフィールド値
FieldValueType   // Static or Dynamic
DynamicRule      // 動的生成ルール
SiteMapping      // URL別マッピング
FieldMapping     // フィールド紐付け
FieldSelector    // DOM要素特定方法
AppStorage       // 全体ストレージ構造
AppSettings      // アプリ設定

// 履歴管理
FillHistory      // 入力履歴エントリ
FilledValue      // 個々のフィールド入力結果
HistoryManager   // 履歴管理（件数制限・ページネーション）

// バリデーション
ValidationError  // バリデーションエラー列挙型
Validate         // 検証トレイト（validate, is_valid）

// マイグレーション
MigrationService // バージョン間データ移行
MigrationError   // マイグレーションエラー型
```

## Code Organization Principles

### 依存関係の方向

```
popup-wasm ──┐
             │
content-wasm ├──▶ core (共通ライブラリ)
             │
worker-wasm ─┘
```

### JS-WASM境界

- JavaScriptは「薄いブリッジ」としてのみ機能
- DOM操作、Chrome API呼び出し、イベントリスナーのみJS
- ビジネスロジックは必ずRust/WASMで実装

### ストレージアクセス

- `chrome.storage.local`への読み書きはService Worker経由
- 暗号化/復号はWASM内で実行

---
_Document patterns, not file trees. New files following patterns shouldn't require updates_
