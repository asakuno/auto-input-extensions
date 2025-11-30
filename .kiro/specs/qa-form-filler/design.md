# 技術設計書

**バージョン:** 1.1  
**最終更新:** 2025年  
**ステータス:** Phase 1 (MVP) 設計

---

## 概要

**目的**: QA Form Fillerは、QAエンジニアがWebフォームへのテストデータ入力作業を効率化するためのChrome拡張機能を提供する。

**ユーザー**: QAエンジニアが、繰り返しのフォーム入力テスト、複数パターンのテストデータ検証、チーム間でのテストデータ共有（Phase 2）に活用する。

**技術的特徴**: ビジネスロジックの80%以上をRust/WebAssemblyで実装し、高性能かつ安全な処理を実現する。JavaScriptは最小限のブリッジとしてのみ機能する。

### ゴール

- Rust/WASMによる高速・安全なデータ処理（100フィールド入力を1秒以内）
- AES-256-GCMによるローカルデータの暗号化保護
- Manifest V3準拠のモダンなChrome拡張機能
- 直感的なUIによる学習コストの最小化
- 日本語/英語の多言語対応

### 非ゴール

- Phase 2機能（クラウド同期、チーム共有）の実装
- モバイルブラウザ対応
- Chrome以外のブラウザ対応
- 外部サービスとの連携

---

## アーキテクチャ

### ハイレベルアーキテクチャ

```mermaid
graph TB
    subgraph Chrome Extension
        subgraph Popup
            PUI[Popup UI<br/>HTML/CSS]
            PJS[popup.js<br/>薄いJSブリッジ]
            PWASM[popup-wasm<br/>UIロジック]
        end

        subgraph Content Script
            CJS[content.js<br/>薄いJSブリッジ]
            CWASM[content-wasm<br/>DOM解析・入力処理]
        end

        subgraph Service Worker
            SWJS[service-worker.js]
            WWASM[worker-wasm<br/>ストレージ管理]
        end

        subgraph Shared
            CORE[core<br/>共通ビジネスロジック]
            I18N[i18n<br/>多言語リソース]
        end
    end

    subgraph Browser APIs
        STORAGE[chrome.storage.local]
        TABS[chrome.tabs]
        SCRIPTING[chrome.scripting]
        COMMANDS[chrome.commands]
    end

    subgraph Web Page
        DOM[DOM Elements]
    end

    PUI --> PJS
    PJS --> PWASM
    PWASM --> CORE
    PWASM --> I18N

    CJS --> CWASM
    CWASM --> CORE
    CJS <--> DOM

    SWJS --> WWASM
    WWASM --> CORE
    SWJS <--> STORAGE

    PJS <--> SWJS
    CJS <--> SWJS
    SWJS <--> TABS
    SWJS <--> SCRIPTING
    SWJS <--> COMMANDS
```

### アーキテクチャ統合

**既存パターン**: 新規プロジェクトのため該当なし

**新規コンポーネントの根拠**:
- `core`: 全WASMモジュールで共有するビジネスロジックを集約
- `popup-wasm`: Popup UI固有のロジックを分離
- `content-wasm`: Content Script固有のDOM解析・入力処理を分離
- `worker-wasm`: Service Worker固有のストレージ管理を分離
- `i18n`: 多言語リソース管理

**ステアリング準拠**:
- structure.md: ドメイン駆動 + レイヤード構成に準拠
- tech.md: Rust/WASM最大活用、JS最小化の方針に準拠

---

## 技術スタックと設計決定

### 技術スタック

| レイヤー | 技術 | 理由 |
|----------|------|------|
| 言語 (Core) | Rust | 型安全性、メモリ安全性、高性能 |
| ブラウザ連携 | WebAssembly | ブラウザ内でRustコードを実行可能 |
| ブリッジ | JavaScript (ES6+) | DOM操作、Chrome API呼び出しに必須 |
| ビルドツール | wasm-pack | Rust→WASM変換の標準ツール |
| 拡張機能 | Manifest V3 | Chrome最新仕様準拠 |
| 暗号化 | aes-gcm (Rust) | AES-256-GCM実装 |
| シリアライズ | serde / serde_json | Rust標準のJSON処理 |
| E2Eテスト | Playwright | Chrome拡張機能テスト対応 |

### 主要設計決定

#### 決定1: WASMモジュール分割戦略

**決定**: 3つの独立したWASMモジュール（popup-wasm、content-wasm、worker-wasm）と1つの共通コアライブラリ（core）に分割する

**コンテキスト**: Chrome拡張機能は3つの実行コンテキスト（Popup、Content Script、Service Worker）を持ち、それぞれ異なる権限と制約がある

**代替案**:
1. 単一WASMモジュール: 全コンテキストで同じWASMをロード
2. コンテキスト別完全分離: 共通コードなし
3. 選択したアプローチ: 共通core + コンテキスト別WASM

**選択理由**:
- 共通ロジック（データモデル、暗号化等）の重複を排除
- 各コンテキストに必要な機能のみをバンドルし、WASMサイズを最適化
- コンテキスト固有の最適化が可能

**トレードオフ**: ビルド複雑性が増加するが、パフォーマンスと保守性が向上

#### 決定2: JS-WASM境界の設計

**決定**: JavaScriptは「薄いブリッジ」としてのみ機能し、DOM操作とChrome API呼び出しのみを担当する

**コンテキスト**: WASMはDOMとChrome APIに直接アクセスできない制約がある

**代替案**:
1. JS中心: ビジネスロジックもJSで実装
2. 完全WASM: web-sysで全DOM操作を実装
3. 選択したアプローチ: 薄いJSブリッジ

**選択理由**:
- セキュリティ: 暗号化キー等をJS変数に露出させない
- パフォーマンス: 計算処理をWASMで高速実行
- 保守性: Rustの型システムによるバグ防止

**トレードオフ**: JS-WASM間のデータ受け渡しオーバーヘッドが発生するが、セキュリティと型安全性が向上

#### 決定3: ストレージアクセスパターン

**決定**: chrome.storage.localへのアクセスはService Worker経由で一元化し、暗号化/復号はWASM内で実行する

**コンテキスト**: データの永続化と暗号化を安全に行う必要がある

**代替案**:
1. 各コンテキストから直接アクセス
2. Popup経由でアクセス
3. 選択したアプローチ: Service Worker一元化

**選択理由**:
- Service Workerは拡張機能のバックグラウンドで常時動作
- 暗号化キーの管理を一箇所に集約
- メッセージパッシングによる安全なデータ受け渡し

**トレードオフ**: 非同期通信のオーバーヘッドが発生するが、セキュリティが向上

#### 決定4: 多言語対応（i18n）戦略

**決定**: 翻訳リソースはJSONファイルで管理し、WASM内で翻訳処理を実行する

**コンテキスト**: 日本語と英語の2言語に対応する必要がある

**代替案**:
1. JS側で翻訳: 翻訳ロジックをJSに配置
2. Chrome i18n API: chrome.i18n.getMessage()を使用
3. 選択したアプローチ: WASM内翻訳

**選択理由**:
- エラーメッセージ等、WASM内で生成される文字列も翻訳可能
- 翻訳キーの型安全性をRustで保証
- 動的なパラメータ埋め込みが容易

**トレードオフ**: WASMバンドルサイズが若干増加するが、一貫性のある翻訳管理が可能

---

## Manifest V3 設定

### manifest.json 完全版

```json
{
  "manifest_version": 3,
  "name": "__MSG_extension_name__",
  "description": "__MSG_extension_description__",
  "version": "1.0.0",
  "default_locale": "ja",

  "permissions": [
    "storage",
    "activeTab",
    "scripting"
  ],

  "host_permissions": [
    "<all_urls>"
  ],

  "background": {
    "service_worker": "background/service-worker.js",
    "type": "module"
  },

  "action": {
    "default_popup": "popup/popup.html",
    "default_icon": {
      "16": "icons/icon16.png",
      "32": "icons/icon32.png",
      "48": "icons/icon48.png",
      "128": "icons/icon128.png"
    },
    "default_title": "__MSG_extension_name__"
  },

  "content_scripts": [{
    "matches": ["<all_urls>"],
    "js": ["content/content.js"],
    "run_at": "document_idle"
  }],

  "commands": {
    "fill_form": {
      "suggested_key": {
        "default": "Ctrl+Shift+F",
        "mac": "Command+Shift+F"
      },
      "description": "__MSG_command_fill_form__"
    },
    "open_mapping": {
      "suggested_key": {
        "default": "Ctrl+Shift+M",
        "mac": "Command+Shift+M"
      },
      "description": "__MSG_command_open_mapping__"
    }
  },

  "content_security_policy": {
    "extension_pages": "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"
  },

  "icons": {
    "16": "icons/icon16.png",
    "32": "icons/icon32.png",
    "48": "icons/icon48.png",
    "128": "icons/icon128.png"
  },

  "web_accessible_resources": [{
    "resources": ["wasm/*.wasm"],
    "matches": ["<all_urls>"]
  }]
}
```

### Chrome i18n ファイル構造

```
extension/
├── _locales/
│   ├── ja/
│   │   └── messages.json
│   └── en/
│       └── messages.json
```

**_locales/ja/messages.json**
```json
{
  "extension_name": {
    "message": "QA Form Filler"
  },
  "extension_description": {
    "message": "QA業務のフォーム入力を効率化する拡張機能"
  },
  "command_fill_form": {
    "message": "フォームに一括入力"
  },
  "command_open_mapping": {
    "message": "マッピング画面を開く"
  }
}
```

**_locales/en/messages.json**
```json
{
  "extension_name": {
    "message": "QA Form Filler"
  },
  "extension_description": {
    "message": "Chrome extension to streamline form filling for QA tasks"
  },
  "command_fill_form": {
    "message": "Fill form"
  },
  "command_open_mapping": {
    "message": "Open mapping"
  }
}
```

---

## システムフロー

### フォーム一括入力フロー

```mermaid
sequenceDiagram
    participant User
    participant Popup as Popup UI
    participant PWASM as popup-wasm
    participant SW as Service Worker
    participant WWASM as worker-wasm
    participant CS as content.js
    participant CWASM as content-wasm
    participant DOM as Web Page DOM

    User->>Popup: 入力実行クリック
    Popup->>PWASM: request_fill()
    PWASM->>SW: get_fill_data(dataset_id, mapping_id)
    SW->>WWASM: decrypt_and_prepare()
    WWASM-->>SW: FillData
    SW-->>PWASM: FillData
    PWASM-->>Popup: FillData (JSON)
    Popup->>CS: fill_form(data)
    CS->>CWASM: process_fill(data)
    CWASM-->>CS: FillInstructions[]

    loop 各フィールド
        CS->>DOM: focus()
        CS->>DOM: set value
        CS->>DOM: dispatchEvent('input')
        CS->>DOM: dispatchEvent('change')
        CS->>DOM: blur()
        Note over CS: delay_ms待機（設定時）
    end

    CS->>CWASM: get_used_sequences()
    CWASM-->>CS: SequenceUpdate[]
    CS->>SW: update_sequences(updates)
    SW->>WWASM: persist_sequence_states()
    Note over SW,WWASM: シーケンス状態を永続化

    CS-->>Popup: FillResult
    Popup->>SW: add_history(result)
    SW->>WWASM: save_history_entry()
    Note over WWASM: 履歴上限チェック＆古いエントリ削除
    Popup-->>User: 完了表示（成功/スキップ数）
```

### フィールド検出フロー

```mermaid
sequenceDiagram
    participant User
    participant Popup as Popup UI
    participant SW as Service Worker
    participant CS as content.js
    participant CWASM as content-wasm
    participant DOM as Web Page DOM

    User->>Popup: Popup開く
    Popup->>SW: detect_fields()
    SW->>CS: scan_dom()
    CS->>DOM: querySelectorAll(input, select, textarea)
    DOM-->>CS: Element[]
    CS->>CS: 各要素の属性を収集
    Note over CS: name, id, type, placeholder,<br/>autocomplete, label, hidden状態
    CS->>CWASM: analyze_fields(elements_info)
    CWASM->>CWASM: classify_field_types()
    Note over CWASM: autocomplete属性も考慮して分類
    CWASM-->>CS: DetectedField[]
    CS-->>SW: DetectedField[]
    SW-->>Popup: DetectedField[]
    Popup-->>User: フィールド一覧表示
```

### データセット保存フロー

```mermaid
sequenceDiagram
    participant User
    participant Popup as Popup UI
    participant PWASM as popup-wasm
    participant SW as Service Worker
    participant WWASM as worker-wasm
    participant Storage as chrome.storage.local

    User->>Popup: データセット保存
    Popup->>PWASM: validate_dataset(data)
    PWASM-->>Popup: ValidationResult
    alt バリデーション成功
        Popup->>SW: save_dataset(data)
        SW->>WWASM: check_storage_quota()
        alt 容量OK
            SW->>WWASM: encrypt_dataset(data)
            WWASM-->>SW: EncryptedData
            SW->>Storage: set(encrypted_data)
            Storage-->>SW: success
            SW-->>Popup: SaveResult
            Popup-->>User: 保存完了
        else 容量超過
            SW-->>Popup: QuotaExceededError
            Popup-->>User: 容量超過エラー＋削除提案
        end
    else バリデーションエラー
        Popup-->>User: エラー表示
    end
```

### 初回起動・オンボーディングフロー

```mermaid
sequenceDiagram
    participant User
    participant Popup as Popup UI
    participant SW as Service Worker
    participant WWASM as worker-wasm
    participant Storage as chrome.storage.local

    User->>Popup: 拡張機能初回起動
    Popup->>SW: get_settings()
    SW->>Storage: get('settings')
    Storage-->>SW: null (初回)
    SW->>WWASM: create_default_settings()
    WWASM-->>SW: DefaultSettings
    SW->>WWASM: create_preset_templates()
    WWASM-->>SW: PresetTemplates[]
    SW->>Storage: set(settings, templates)
    SW-->>Popup: { settings, is_first_launch: true }
    
    alt オンボーディング未完了
        Popup->>Popup: オンボーディングUI表示
        loop 各ステップ
            Popup-->>User: ガイド表示
            User->>Popup: 次へ / スキップ
        end
        Popup->>SW: complete_onboarding()
        SW->>Storage: set(onboarding_completed: true)
    end
    
    Popup-->>User: メイン画面表示
```

---

## 要件トレーサビリティ

| 要件ID | 要件概要 | 実現コンポーネント | インターフェース |
|--------|----------|-------------------|-----------------|
| 1.1-1.10 | データセット管理 | core::models, worker-wasm::storage | DataSetService |
| 2.1-2.6 | フィールド自動検出 | content-wasm::detector, content.js | FieldDetector |
| 3.1-3.7 | フィールドマッピング | core::mapping, popup-wasm::mapping_ui | MappingService |
| 4.1-4.9 | フォーム一括入力 | content-wasm::filler, content.js | FormFiller |
| 5.1-5.8 | 動的値生成 | core::generator | DynamicValueGenerator |
| 6.1-6.8 | インポート/エクスポート | core::parser | ImportExportService |
| 7.1-7.7 | セキュリティ | core::crypto, worker-wasm::auth | CryptoService, AuthService |
| 8.1-8.6 | UI基本機能 | popup-wasm, popup/* | UIComponents |
| 8.7 | 多言語対応 | core::i18n | I18nService |
| 8.8 | オンボーディング | popup-wasm::onboarding | OnboardingService |
| 8.9 | キーボードショートカット | service-worker.js, manifest.json | chrome.commands |
| 9.1-9.5 | パフォーマンス | 全モジュール | N/A (非機能要件) |
| 10.1-10.5 | テンプレート | core::models, worker-wasm::storage | TemplateService |
| 11.1-11.7 | 技術アーキテクチャ | 全モジュール | N/A (技術要件) |
| 12.1-12.9 | クラウド同期 | **Phase 2で設計** | - |
| 13.1-13.6 | チーム共有 | **Phase 2で設計** | - |
| 14.1-14.6 | 入力履歴 | core::models, worker-wasm::storage | HistoryService |
| 15.1-15.6 | エラーハンドリング | 全モジュール | ErrorHandler |

---

## コンポーネントとインターフェース

### Core ドメイン

#### models モジュール

**責務と境界**
- **主責務**: ドメインモデルの定義とバリデーション
- **ドメイン境界**: 全WASMモジュールで共有されるコアデータ構造
- **データ所有**: DataSet、FieldValue、SiteMapping、Template、History

**依存関係**
- **Inbound**: popup-wasm, content-wasm, worker-wasm
- **Outbound**: なし
- **External**: serde, uuid, chrono

**コントラクト定義**

```typescript
// データセット
interface DataSet {
  id: string;           // UUID v4
  name: string;         // 1-100文字
  description: string | null;
  fields: FieldValue[];  // 最大100件
  tags: string[];
  is_template: boolean;
  created_at: string;   // ISO 8601
  updated_at: string;
}

// フィールド値
interface FieldValue {
  id: string;
  label: string;
  value: FieldValueType;
  field_type: FieldType;
}

type FieldValueType =
  | { type: 'static'; value: string }
  | { type: 'dynamic'; rule: DynamicRule };

type DynamicRule =
  | { type: 'sequence'; prefix: string; suffix: string; start: number; increment: number; current: number }
  | { type: 'random_string'; length: number; charset: CharsetFlags }
  | { type: 'random_number'; min: number; max: number }
  | { type: 'timestamp'; format: string }
  | { type: 'uuid' };

interface CharsetFlags {
  uppercase: boolean;
  lowercase: boolean;
  digits: boolean;
  symbols: boolean;
}

type FieldType =
  | 'text' | 'email' | 'password' | 'number'
  | 'tel' | 'date' | 'select' | 'radio'
  | 'checkbox' | 'textarea';

// サイトマッピング
interface SiteMapping {
  id: string;
  url_pattern: string;
  dataset_id: string;
  mappings: FieldMapping[];
  created_at: string;
  updated_at: string;
}

interface FieldMapping {
  field_value_id: string;
  selector: FieldSelector;
}

type FieldSelector =
  | { type: 'css'; value: string }
  | { type: 'xpath'; value: string }
  | { type: 'attributes'; name: string | null; id: string | null; placeholder: string | null; label_text: string | null };

// 入力履歴
interface FillHistory {
  id: string;
  url: string;
  dataset_id: string;
  dataset_name: string;
  filled_values: FilledValue[];
  success_count: number;
  skip_count: number;
  executed_at: string;
}

interface FilledValue {
  field_label: string;
  value: string;
  selector: string;
  success: boolean;
}

// アプリ設定
interface AppSettings {
  encryption_enabled: boolean;
  master_password_hash: string | null;
  auto_detect_fields: boolean;
  default_delay_ms: number;
  language: 'ja' | 'en';
  history_max_count: number;
  show_hidden_fields: boolean;
  onboarding_completed: boolean;
}

// ストレージ構造
interface AppStorage {
  version: string;
  datasets: DataSet[];
  site_mappings: SiteMapping[];
  templates: DataSet[];
  history: FillHistory[];
  settings: AppSettings;
  sequence_states: Record<string, number>;  // field_id -> current_value
}
```

**バリデーションルール**
- DataSet.name: 1-100文字、空白のみ不可
- DataSet.fields: 最大100件
- FieldValue.label: 1-50文字
- DynamicRule.random_string.length: 1-100
- AppStorage全体: 10MB以下（chrome.storage.local制限）

---

#### crypto モジュール

**責務と境界**
- **主責務**: AES-256-GCMによるデータ暗号化/復号
- **ドメイン境界**: セキュリティ関連処理
- **データ所有**: 暗号化キー（メモリ内のみ）

**依存関係**
- **Inbound**: worker-wasm
- **Outbound**: なし
- **External**: aes-gcm, rand, argon2

**コントラクト定義**

```typescript
interface CryptoService {
  // マスターパスワードからキーを導出（Argon2id）
  derive_key(password: string, salt: Uint8Array): Uint8Array;

  // データ暗号化
  encrypt(plaintext: Uint8Array, key: Uint8Array): Result<EncryptedData, CryptoError>;

  // データ復号
  decrypt(encrypted: EncryptedData, key: Uint8Array): Result<Uint8Array, CryptoError>;

  // パスワードハッシュ生成（検証用、Argon2id）
  hash_password(password: string): string;

  // パスワードハッシュ検証
  verify_password(password: string, hash: string): boolean;
}

interface EncryptedData {
  ciphertext: Uint8Array;
  nonce: Uint8Array;  // 12 bytes for GCM
  salt: Uint8Array;   // 32 bytes
}

type CryptoError =
  | { type: 'encryption_failed'; message: string }
  | { type: 'decryption_failed'; message: string }
  | { type: 'invalid_key' }
  | { type: 'invalid_data' };
```

**不変条件**
- 暗号化キーはWASMメモリ内にのみ存在し、JavaScriptに露出しない
- NonceはAES-GCM要件に従い12バイト、各暗号化で一意
- Saltはキー導出時に32バイトのランダム値を使用
- パスワードハッシュはArgon2id（メモリ: 64MB、イテレーション: 3、並列度: 4）

---

#### generator モジュール

**責務と境界**
- **主責務**: 動的値の生成
- **ドメイン境界**: 値生成ロジック
- **データ所有**: シーケンス状態（永続化はworker-wasm経由）

**依存関係**
- **Inbound**: content-wasm, popup-wasm
- **Outbound**: models
- **External**: uuid, chrono, rand

**コントラクト定義**

```typescript
interface DynamicValueGenerator {
  // 動的値を生成
  generate(rule: DynamicRule, sequence_state: number | null): GenerateResult;

  // シーケンス値をリセット
  reset_sequence(rule: DynamicRule): DynamicRule;
}

interface GenerateResult {
  value: string;
  new_sequence_state: number | null;  // シーケンスの場合のみ
}
```

**生成ルール**
- Sequence: `{prefix}{current}{suffix}` 形式、currentはincrement分増加
- RandomString: 指定charsetからlength文字をランダム選択
- RandomNumber: [min, max]範囲の整数
- Timestamp: chronoでformat文字列に従いフォーマット
- UUID: uuid v4生成

**シーケンス状態の永続化タイミング**
1. `process_fill()` で動的値を生成
2. 生成時にシーケンス使用フィールドを記録
3. 全フィールド入力完了後、`update_sequences()` で状態更新
4. Service Worker が `persist_sequence_states()` でストレージに保存
5. 入力失敗時はロールバック（状態更新しない）

---

#### mapping モジュール

**責務と境界**
- **主責務**: フィールドマッピングのマッチングと候補提案
- **ドメイン境界**: マッピングロジック
- **データ所有**: なし（SiteMappingはmodelsで定義）

**依存関係**
- **Inbound**: popup-wasm, content-wasm
- **Outbound**: models
- **External**: regex

**コントラクト定義**

```typescript
interface MappingService {
  // 検出フィールドとデータセットフィールドの自動マッピング候補を生成
  suggest_mappings(
    detected_fields: DetectedField[],
    dataset_fields: FieldValue[]
  ): SuggestedMapping[];

  // URLパターンマッチング
  match_url_pattern(url: string, pattern: string): boolean;

  // セレクタでDOM要素を検索するための情報を生成
  build_selector_query(selector: FieldSelector): string;
}

interface DetectedField {
  temp_id: string;
  tag_name: string;       // input, select, textarea
  input_type: string;     // text, email, password, etc.
  name: string | null;
  id: string | null;
  placeholder: string | null;
  label_text: string | null;
  autocomplete: string | null;
  is_hidden: boolean;
  css_selector: string;
}

interface SuggestedMapping {
  detected_field: DetectedField;
  suggested_field: FieldValue;
  confidence: number;  // 0.0 - 1.0
  reason: string;      // マッチング理由
}
```

**マッチングアルゴリズム**

| 優先度 | 条件 | Confidence | 理由表示 |
|--------|------|------------|----------|
| 1 | name/id が FieldValue.label と完全一致 | 1.0 | "name属性が一致" |
| 2 | autocomplete が標準値と一致（下表参照） | 0.9 | "autocomplete属性が一致" |
| 3 | label要素のテキストが FieldValue.label と完全一致 | 0.85 | "ラベルテキストが一致" |
| 4 | name/id/placeholder が FieldValue.label を含む | 0.7 | "部分一致" |
| 5 | input type と FieldValue.field_type が一致 | 0.5 | "タイプが一致" |

**autocomplete属性マッピング表**

| autocomplete値 | 対応FieldType | 対応ラベル候補 |
|----------------|---------------|----------------|
| email | email | メール, email, Eメール |
| tel | tel | 電話, phone, tel |
| name, given-name, family-name | text | 名前, 氏名, name |
| username | text | ユーザー名, username, ID |
| current-password, new-password | password | パスワード, password |
| postal-code | text | 郵便番号, zip |
| address-line1, street-address | text | 住所, address |
| bday | date | 生年月日, birthday |

---

#### parser モジュール

**責務と境界**
- **主責務**: JSON/CSVのインポート/エクスポート処理
- **ドメイン境界**: データ変換
- **データ所有**: なし

**依存関係**
- **Inbound**: popup-wasm
- **Outbound**: models
- **External**: csv, serde_json

**コントラクト定義**

```typescript
interface ImportExportService {
  // JSONエクスポート
  export_json(datasets: DataSet[], options: ExportOptions): string;

  // CSVエクスポート
  export_csv(datasets: DataSet[], options: ExportOptions): string;

  // JSONインポート
  import_json(content: string): Result<ImportResult, ImportError>;

  // CSVインポート
  import_csv(content: string): Result<ImportResult, ImportError>;
}

interface ExportOptions {
  exclude_sensitive: boolean;  // パスワードフィールドを除外/マスク
  include_mappings: boolean;
}

interface ImportResult {
  datasets: DataSet[];
  warnings: string[];  // 非致命的な問題
}

type ImportError =
  | { type: 'parse_error'; line: number; column: number; message: string }
  | { type: 'validation_error'; field: string; message: string }
  | { type: 'unsupported_format' };
```

**CSVフォーマット仕様**

```csv
dataset_name,field_label,field_type,value_type,value
テストユーザー,メール,email,dynamic,"[SEQ:test+:@example.com:1:1]"
テストユーザー,パスワード,password,static,"*****"
テストユーザー,ユーザーID,text,dynamic,"[UUID]"
```

**動的値のCSV表記ルール**

| ルール種別 | CSV表記 | 例 |
|-----------|---------|-----|
| Sequence | `[SEQ:prefix:suffix:start:increment]` | `[SEQ:test+:@example.com:1:1]` |
| RandomString | `[RND_STR:length:charset]` | `[RND_STR:10:uld]` (u=upper, l=lower, d=digit, s=symbol) |
| RandomNumber | `[RND_NUM:min:max]` | `[RND_NUM:1:100]` |
| Timestamp | `[TS:format]` | `[TS:YYYY-MM-DD]` |
| UUID | `[UUID]` | `[UUID]` |

**CSVインポートパース処理**

```rust
fn parse_dynamic_value(value: &str) -> Result<DynamicRule, ParseError> {
    if value.starts_with("[SEQ:") && value.ends_with("]") {
        // [SEQ:prefix:suffix:start:increment] をパース
        let inner = &value[5..value.len()-1];
        let parts: Vec<&str> = inner.split(':').collect();
        if parts.len() != 4 {
            return Err(ParseError::InvalidFormat("SEQ requires 4 parameters"));
        }
        Ok(DynamicRule::Sequence {
            prefix: parts[0].to_string(),
            suffix: parts[1].to_string(),
            start: parts[2].parse()?,
            increment: parts[3].parse()?,
            current: parts[2].parse()?,
        })
    }
    // ... 他のルールも同様にパース
}
```

---

#### i18n モジュール

**責務と境界**
- **主責務**: 多言語翻訳処理
- **ドメイン境界**: UI文字列・エラーメッセージの翻訳
- **データ所有**: 翻訳リソース

**依存関係**
- **Inbound**: popup-wasm, content-wasm, worker-wasm
- **Outbound**: なし
- **External**: serde_json

**コントラクト定義**

```typescript
interface I18nService {
  // 翻訳取得
  t(key: string, params?: Record<string, string>): string;

  // ロケール設定
  set_locale(locale: 'ja' | 'en'): void;

  // 現在のロケール取得
  get_locale(): 'ja' | 'en';
}
```

**翻訳キー命名規則**

```
{モジュール}.{コンポーネント}.{キー}

例:
- popup.dataset.create_button
- popup.dataset.name_placeholder
- error.validation.name_required
- error.storage.quota_exceeded
- content.fill.success_message
```

**翻訳リソースファイル（locales/ja.json）**

```json
{
  "popup": {
    "dataset": {
      "create_button": "新規作成",
      "name_placeholder": "データセット名を入力",
      "delete_confirm": "「{name}」を削除しますか？"
    },
    "mapping": {
      "title": "フィールドマッピング",
      "save_button": "マッピングを保存"
    },
    "fill": {
      "execute_button": "入力実行",
      "success": "{success}件入力、{skip}件スキップ"
    }
  },
  "error": {
    "validation": {
      "name_required": "名前は必須です",
      "name_too_long": "名前は{max}文字以内で入力してください",
      "fields_limit": "フィールドは{max}件までです"
    },
    "storage": {
      "quota_exceeded": "ストレージ容量が不足しています。不要なデータを削除してください。"
    },
    "wasm": {
      "load_failed": "拡張機能の読み込みに失敗しました。ページを再読み込みしてください。"
    }
  },
  "onboarding": {
    "welcome": {
      "title": "QA Form Fillerへようこそ",
      "description": "フォーム入力を効率化する拡張機能です"
    },
    "step1": {
      "title": "データセットを作成",
      "description": "テストに使用する入力値のセットを作成します"
    },
    "step2": {
      "title": "フィールドをマッピング",
      "description": "Webページのフォームとデータを紐付けます"
    },
    "step3": {
      "title": "一括入力",
      "description": "ボタン一つでフォームに自動入力します"
    },
    "skip": "スキップ",
    "next": "次へ",
    "finish": "始める"
  }
}
```

---

#### migration モジュール

**責務と境界**
- **主責務**: ストレージデータのバージョンマイグレーション
- **ドメイン境界**: データスキーマ変更時の互換性維持
- **データ所有**: マイグレーション定義

**依存関係**
- **Inbound**: worker-wasm
- **Outbound**: models
- **External**: serde_json

**コントラクト定義**

```typescript
interface MigrationService {
  // 保存データのバージョンチェックとマイグレーション
  migrate_if_needed(data: StorageData): Result<AppStorage, MigrationError>;

  // 現在のスキーマバージョン
  current_version(): string;

  // マイグレーションが必要かチェック
  needs_migration(stored_version: string): boolean;
}

interface StorageData {
  version: string;
  data: unknown;  // 旧バージョンのデータ構造
}

type MigrationError =
  | { type: 'unsupported_version'; version: string }
  | { type: 'migration_failed'; from: string; to: string; reason: string }
  | { type: 'data_corrupted' };
```

**マイグレーション定義**

```rust
// マイグレーション関数の型
type MigrationFn = fn(serde_json::Value) -> Result<serde_json::Value, MigrationError>;

// マイグレーション登録
lazy_static! {
    static ref MIGRATIONS: HashMap<(&'static str, &'static str), MigrationFn> = {
        let mut m = HashMap::new();
        m.insert(("1.0", "1.1"), migrate_1_0_to_1_1 as MigrationFn);
        m.insert(("1.1", "1.2"), migrate_1_1_to_1_2 as MigrationFn);
        m
    };
}

// バージョン1.0 → 1.1のマイグレーション例
fn migrate_1_0_to_1_1(data: serde_json::Value) -> Result<serde_json::Value, MigrationError> {
    let mut obj = data.as_object().cloned().ok_or(MigrationError::DataCorrupted)?;
    
    // 新フィールド追加
    if let Some(settings) = obj.get_mut("settings") {
        let settings_obj = settings.as_object_mut().ok_or(MigrationError::DataCorrupted)?;
        settings_obj.insert("history_max_count".to_string(), json!(100));
        settings_obj.insert("show_hidden_fields".to_string(), json!(false));
    }
    
    // 履歴配列追加
    obj.insert("history".to_string(), json!([]));
    
    Ok(serde_json::Value::Object(obj))
}
```

**マイグレーション実行フロー**

```mermaid
flowchart TD
    A[ストレージからデータ読み込み] --> B{バージョンチェック}
    B -->|同じ| C[そのまま使用]
    B -->|古い| D[マイグレーションパス計算]
    D --> E{パス存在?}
    E -->|Yes| F[順次マイグレーション実行]
    F --> G{成功?}
    G -->|Yes| H[新バージョンで保存]
    G -->|No| I[エラー表示・ロールバック]
    E -->|No| J[未サポートバージョンエラー]
    H --> C
```

---

### popup-wasm モジュール

**責務と境界**
- **主責務**: Popup UI用のビジネスロジック
- **ドメイン境界**: UI関連ロジック
- **データ所有**: UI状態

**依存関係**
- **Inbound**: popup.js
- **Outbound**: core (models, generator, mapping, parser, i18n)
- **External**: wasm-bindgen

**コントラクト定義**

```typescript
// wasm-bindgenでエクスポートされる関数

// 初期化
function init(): Promise<void>;

// 多言語
function set_locale(locale: string): void;
function t(key: string, params_json: string | null): string;

// データセット操作
function validate_dataset(dataset_json: string): ValidationResult;
function create_dataset_from_template(template_id: string, name: string): string;  // JSON
function duplicate_dataset(dataset_id: string): string;  // JSON

// マッピング操作
function get_mapping_suggestions(detected_fields_json: string, dataset_id: string): string;  // JSON

// インポート/エクスポート
function export_datasets(dataset_ids: string[], format: string, options_json: string): string;
function parse_import_file(content: string, format: string): string;  // JSON (ImportResult or error)

// UI状態
function filter_datasets(datasets_json: string, query: string, tags: string[]): string;  // JSON
function sort_datasets(datasets_json: string, sort_by: string, ascending: boolean): string;  // JSON

// オンボーディング
function get_onboarding_steps(): string;  // OnboardingStep[] JSON
```

---

### content-wasm モジュール

**責務と境界**
- **主責務**: DOM解析とフォーム入力処理
- **ドメイン境界**: Content Script固有ロジック
- **データ所有**: なし

**依存関係**
- **Inbound**: content.js
- **Outbound**: core (models, generator, mapping)
- **External**: wasm-bindgen

**コントラクト定義**

```typescript
// wasm-bindgenでエクスポートされる関数

// フィールド検出
function analyze_fields(elements_info_json: string): string;  // DetectedField[] JSON

// 入力処理
function process_fill(
  fill_data_json: string,
  detected_fields_json: string
): string;  // FillInstruction[] JSON

// シーケンス更新情報取得
function get_used_sequences(): string;  // SequenceUpdate[] JSON

interface FillInstruction {
  selector: string;
  action: FillAction;
  value: string;
  delay_ms: number;
}

interface SequenceUpdate {
  field_id: string;
  new_value: number;
}

type FillAction =
  | 'set_value'      // input[type=text], textarea
  | 'set_checked'    // checkbox
  | 'select_option'  // select
  | 'click_radio';   // radio

// フィールドタイプ分類
function classify_field_type(
  tag_name: string,
  input_type: string,
  autocomplete: string | null
): string;  // FieldType
```

**フィールドタイプ分類ロジック**

```rust
pub fn classify_field_type(
    tag_name: &str,
    input_type: &str,
    autocomplete: Option<&str>,
) -> FieldType {
    // 1. autocomplete属性による推測（最優先）
    if let Some(ac) = autocomplete {
        match ac {
            "email" => return FieldType::Email,
            "tel" | "tel-national" => return FieldType::Tel,
            "current-password" | "new-password" => return FieldType::Password,
            "bday" | "bday-day" | "bday-month" | "bday-year" => return FieldType::Date,
            _ => {}
        }
    }

    // 2. tag_nameによる分類
    match tag_name.to_lowercase().as_str() {
        "select" => FieldType::Select,
        "textarea" => FieldType::Textarea,
        "input" => {
            // 3. input typeによる分類
            match input_type.to_lowercase().as_str() {
                "email" => FieldType::Email,
                "password" => FieldType::Password,
                "number" => FieldType::Number,
                "tel" => FieldType::Tel,
                "date" | "datetime-local" => FieldType::Date,
                "checkbox" => FieldType::Checkbox,
                "radio" => FieldType::Radio,
                _ => FieldType::Text,
            }
        }
        _ => FieldType::Text,
    }
}
```

---

### worker-wasm モジュール

**責務と境界**
- **主責務**: ストレージ管理、暗号化、認証
- **ドメイン境界**: バックグラウンド処理
- **データ所有**: 暗号化キー（セッション中）

**依存関係**
- **Inbound**: service-worker.js
- **Outbound**: core (models, crypto, migration, i18n)
- **External**: wasm-bindgen

**コントラクト定義**

```typescript
// wasm-bindgenでエクスポートされる関数

// 初期化と認証
function init(): Promise<void>;
function unlock(master_password: string): Result<void, AuthError>;
function lock(): void;
function is_unlocked(): boolean;
function get_lockout_remaining_seconds(): number;

// ストレージ操作（暗号化/復号はWASM内で実行）
function prepare_for_storage(data_json: string): string;  // 暗号化済みJSON
function restore_from_storage(encrypted_json: string): Result<string, CryptoError>;  // 復号済みJSON

// マイグレーション
function migrate_storage_if_needed(stored_json: string): Result<string, MigrationError>;

// データセット操作
function save_dataset(dataset_json: string): Result<void, StorageError>;
function delete_dataset(dataset_id: string): Result<void, StorageError>;
function get_fill_data(dataset_id: string, mapping_id: string): Result<string, Error>;  // FillData JSON

// シーケンス状態管理
function update_sequence_states(updates_json: string): void;  // SequenceUpdate[] を受け取り
function reset_sequence(field_id: string, start_value: number): void;
function persist_sequence_states(): void;  // ストレージに保存

// 履歴管理
function add_history_entry(entry_json: string): void;
function get_history(limit: number, offset: number): string;  // FillHistory[] JSON
function clear_history(): void;
function delete_history_entry(history_id: string): void;

// プリセットテンプレート
function get_preset_templates(): string;  // DataSet[] JSON
function initialize_with_presets(): void;  // 初回起動時

type AuthError =
  | { type: 'invalid_password' }
  | { type: 'locked_out'; remaining_seconds: number };

type StorageError =
  | { type: 'quota_exceeded' }
  | { type: 'access_denied' }
  | { type: 'not_found' };
```

**履歴管理の自動削除ロジック**

```rust
pub fn add_history_entry(&mut self, entry: FillHistory) {
    // 履歴追加
    self.history.push(entry);
    
    // 上限チェック＆削除
    let max_count = self.settings.history_max_count as usize;
    while self.history.len() > max_count {
        // 最古のエントリ（先頭）を削除
        self.history.remove(0);
    }
    
    // 変更をマーク（後でストレージに保存）
    self.dirty = true;
}
```

---

### プリセットテンプレート定義

初回インストール時に提供される基本テンプレート:

```rust
pub fn get_preset_templates() -> Vec<DataSet> {
    vec![
        DataSet {
            id: Uuid::new_v4().to_string(),
            name: "ユーザー登録フォーム".to_string(),
            description: Some("一般的なユーザー登録フォーム用のテストデータ".to_string()),
            is_template: true,
            tags: vec!["登録".to_string(), "基本".to_string()],
            fields: vec![
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "メールアドレス".to_string(),
                    field_type: FieldType::Email,
                    value: FieldValueType::Dynamic(DynamicRule::Sequence {
                        prefix: "test+".to_string(),
                        suffix: "@example.com".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    }),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "パスワード".to_string(),
                    field_type: FieldType::Password,
                    value: FieldValueType::Static("Test1234!".to_string()),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "ユーザー名".to_string(),
                    field_type: FieldType::Text,
                    value: FieldValueType::Dynamic(DynamicRule::RandomString {
                        length: 8,
                        charset: CharsetFlags {
                            uppercase: false,
                            lowercase: true,
                            digits: true,
                            symbols: false,
                        },
                    }),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "電話番号".to_string(),
                    field_type: FieldType::Tel,
                    value: FieldValueType::Static("090-1234-5678".to_string()),
                },
            ],
            created_at: Utc::now().to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        },
        DataSet {
            id: Uuid::new_v4().to_string(),
            name: "ログインフォーム".to_string(),
            description: Some("シンプルなログインフォーム用".to_string()),
            is_template: true,
            tags: vec!["ログイン".to_string(), "基本".to_string()],
            fields: vec![
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "メールアドレス".to_string(),
                    field_type: FieldType::Email,
                    value: FieldValueType::Static("test@example.com".to_string()),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "パスワード".to_string(),
                    field_type: FieldType::Password,
                    value: FieldValueType::Static("password123".to_string()),
                },
            ],
            created_at: Utc::now().to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        },
        DataSet {
            id: Uuid::new_v4().to_string(),
            name: "お問い合わせフォーム".to_string(),
            description: Some("一般的なお問い合わせフォーム用".to_string()),
            is_template: true,
            tags: vec!["問い合わせ".to_string()],
            fields: vec![
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "お名前".to_string(),
                    field_type: FieldType::Text,
                    value: FieldValueType::Static("テスト太郎".to_string()),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "メールアドレス".to_string(),
                    field_type: FieldType::Email,
                    value: FieldValueType::Static("test@example.com".to_string()),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "件名".to_string(),
                    field_type: FieldType::Text,
                    value: FieldValueType::Static("テストお問い合わせ".to_string()),
                },
                FieldValue {
                    id: Uuid::new_v4().to_string(),
                    label: "お問い合わせ内容".to_string(),
                    field_type: FieldType::Textarea,
                    value: FieldValueType::Static("これはテスト用のお問い合わせ内容です。".to_string()),
                },
            ],
            created_at: Utc::now().to_rfc3339(),
            updated_at: Utc::now().to_rfc3339(),
        },
    ]
}
```

---

### JavaScript ブリッジ

#### popup.js

**責務**: Popup UIとpopup-wasmの橋渡し、Chrome API呼び出し

```typescript
// WASMモジュール初期化
async function initWasm(): Promise<void>;

// Service Workerとの通信
async function sendMessage(action: string, payload: object): Promise<object>;

// イベントリスナー設定
function setupEventListeners(): void;

// UI更新
function updateUI(state: UIState): void;

// ファイル操作（インポート/エクスポート）
function downloadFile(content: string, filename: string, mimeType: string): void;
function readFile(file: File): Promise<string>;

// オンボーディング
function showOnboarding(): void;
function hideOnboarding(): void;
```

#### content.js

**責務**: DOM操作とcontent-wasmの橋渡し

```typescript
// WASMモジュール初期化
async function initWasm(): Promise<void>;

// DOM要素スキャン
function scanFormFields(): ElementInfo[];

// フォーム入力実行
async function fillForm(instructions: FillInstruction[]): Promise<FillResult>;

// DOMイベント発火（React/Vue/Angular対応）
function dispatchEvents(element: Element, value: string): void {
  // focus
  element.dispatchEvent(new FocusEvent('focus', { bubbles: true }));
  
  // 値設定
  if (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement) {
    element.value = value;
  } else if (element instanceof HTMLSelectElement) {
    element.value = value;
  }
  
  // input（React用にnativeInputValueSetterも考慮）
  const inputEvent = new InputEvent('input', { bubbles: true, data: value });
  element.dispatchEvent(inputEvent);
  
  // change
  element.dispatchEvent(new Event('change', { bubbles: true }));
  
  // blur
  element.dispatchEvent(new FocusEvent('blur', { bubbles: true }));
}

// Service Workerとの通信
function onMessage(message: Message): void;
```

#### service-worker.js

**責務**: バックグラウンド処理、ストレージアクセス、メッセージルーティング

```typescript
// WASMモジュール初期化
async function initWasm(): Promise<void>;

// メッセージハンドラ
chrome.runtime.onMessage.addListener(handleMessage);

// ストレージ操作
async function loadStorage(): Promise<AppStorage>;
async function saveStorage(data: AppStorage): Promise<void>;

// Content Script注入
async function injectContentScript(tabId: number): Promise<void>;

// キーボードショートカット
chrome.commands.onCommand.addListener(async (command) => {
  if (command === 'fill_form') {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    if (tab?.id) {
      await chrome.tabs.sendMessage(tab.id, { action: 'quick_fill' });
    }
  } else if (command === 'open_mapping') {
    // Popupを開いてマッピング画面を表示
    await chrome.action.openPopup();
    // Popup側にマッピング画面表示を指示
    setTimeout(() => {
      chrome.runtime.sendMessage({ action: 'open_mapping_view' });
    }, 200);
  }
});

// 初回インストール時の処理
chrome.runtime.onInstalled.addListener(async (details) => {
  if (details.reason === 'install') {
    // プリセットテンプレートとデフォルト設定を初期化
    await initializeWithPresets();
  } else if (details.reason === 'update') {
    // マイグレーション実行
    await migrateStorageIfNeeded();
  }
});
```

---

## データモデル

### ドメインモデル

前述の「models モジュール」セクションで定義済み。

### 論理データモデル

```mermaid
erDiagram
    AppStorage ||--o{ DataSet : contains
    AppStorage ||--o{ SiteMapping : contains
    AppStorage ||--o{ FillHistory : contains
    AppStorage ||--|| AppSettings : has

    DataSet ||--o{ FieldValue : contains
    DataSet }o--o{ Tag : has

    FieldValue ||--o| DynamicRule : may_have

    SiteMapping ||--o{ FieldMapping : contains
    SiteMapping }o--|| DataSet : references

    FieldMapping }o--|| FieldValue : references
    FieldMapping ||--|| FieldSelector : uses

    FillHistory }o--|| DataSet : references
    FillHistory ||--o{ FilledValue : contains

    DataSet {
        uuid id PK
        string name
        string description
        boolean is_template
        datetime created_at
        datetime updated_at
    }

    FieldValue {
        uuid id PK
        string label
        enum field_type
        variant value_type
    }

    SiteMapping {
        uuid id PK
        string url_pattern
        uuid dataset_id FK
        datetime created_at
        datetime updated_at
    }

    FillHistory {
        uuid id PK
        string url
        uuid dataset_id FK
        string dataset_name
        int success_count
        int skip_count
        datetime executed_at
    }
```

### 物理データモデル（chrome.storage.local）

**ストレージキー設計**

| キー | 型 | 説明 |
|------|-----|------|
| `app_data` | EncryptedData \| AppStorage | 暗号化有効時はEncryptedData、無効時は生AppStorage |
| `settings` | AppSettings | 設定は常に平文（暗号化キー導出に必要） |
| `version` | string | データスキーマバージョン |

**暗号化時のデータ構造**
```json
{
  "version": "1.0",
  "settings": { ... },
  "app_data": {
    "ciphertext": "base64...",
    "nonce": "base64...",
    "salt": "base64..."
  }
}
```

**非暗号化時のデータ構造**
```json
{
  "version": "1.0",
  "settings": { ... },
  "app_data": {
    "datasets": [...],
    "site_mappings": [...],
    "templates": [...],
    "history": [...],
    "sequence_states": {...}
  }
}
```

---

## エラーハンドリング

### エラー戦略

Rust側では`Result<T, E>`型を使用し、エラーをJS側に適切に伝播する。JS側ではtry-catchでエラーをキャッチし、ユーザーフレンドリーなメッセージを表示する。エラーメッセージはi18nモジュールで多言語対応する。

### エラーカテゴリと対応

**ユーザーエラー (入力/操作ミス)**

| エラー | 検出場所 | 対応 | i18nキー |
|--------|----------|------|----------|
| バリデーションエラー | popup-wasm | フィールドレベルでエラー表示 | error.validation.* |
| 認証失敗 | worker-wasm | 残り試行回数表示、ロックアウト | error.auth.* |
| ファイル形式不正 | core::parser | 行番号・フィールド名を含むエラー | error.import.* |

**システムエラー (インフラ障害)**

| エラー | 検出場所 | 対応 | i18nキー |
|--------|----------|------|----------|
| WASM読み込み失敗 | JS初期化 | リロード促進メッセージ | error.wasm.load_failed |
| ストレージ容量超過 | worker-wasm | 不要データ削除を提案 | error.storage.quota_exceeded |
| ストレージアクセス拒否 | service-worker.js | 拡張機能再インストールを提案 | error.storage.access_denied |

**ビジネスロジックエラー (業務ルール違反)**

| エラー | 検出場所 | 対応 | i18nキー |
|--------|----------|------|----------|
| フィールド上限超過 | popup-wasm | 上限メッセージ表示 | error.validation.fields_limit |
| 重複データセット名 | popup-wasm | リネーム/上書き/スキップ選択 | error.dataset.duplicate_name |
| マッピング対象不在 | content-wasm | スキップして継続、結果に表示 | error.fill.field_not_found |

### エラー処理フロー

```mermaid
flowchart TD
    A[エラー発生] --> B{エラー種別}
    B -->|Rust Result::Err| C[WASMでエラー型に変換]
    C --> D[JSにJSON形式で返却]
    D --> E{回復可能?}
    E -->|Yes| F[ユーザーに選択肢提示]
    E -->|No| G[i18nでローカライズしたエラーメッセージ表示]
    F --> H[ユーザー操作待ち]
    G --> I[コンソールに詳細出力]

    B -->|JS例外| J[try-catchでキャッチ]
    J --> K{致命的?}
    K -->|Yes| L[拡張機能リロード促進]
    K -->|No| G
```

### モニタリング

- **開発時**: `console_error_panic_hook`によるWASMパニックのスタックトレース出力
- **本番時**: エラー発生時にコンソールに構造化ログ出力
- **ユーザー向け**: エラーメッセージに「開発者ツールで詳細確認」の案内（多言語対応）

---

## テスト戦略

### ユニットテスト

| 対象 | テスト内容 | ツール |
|------|-----------|--------|
| core::models | バリデーション、シリアライズ | Rust標準テスト |
| core::crypto | 暗号化/復号の正確性 | Rust標準テスト |
| core::generator | 各動的値生成ルール | Rust標準テスト |
| core::mapping | URLパターンマッチング、候補提案 | Rust標準テスト |
| core::parser | JSON/CSVパース、エラーケース | Rust標準テスト |
| core::i18n | 翻訳キー解決、パラメータ埋め込み | Rust標準テスト |
| core::migration | バージョン間マイグレーション | Rust標準テスト |

### 統合テスト

| 対象 | テスト内容 | ツール |
|------|-----------|--------|
| WASM-JS連携 | wasm-bindgen経由の関数呼び出し | wasm-pack test |
| ストレージ操作 | 暗号化→保存→読み込み→復号 | wasm-pack test |
| マイグレーション | 旧バージョンデータの変換 | wasm-pack test |
| メッセージパッシング | Popup↔Service Worker↔Content Script | Jest + chrome-mock |

### E2Eテスト

| シナリオ | テスト内容 | ツール |
|----------|-----------|--------|
| 初回起動 | オンボーディング表示、プリセット確認 | Playwright |
| データセット作成 | 新規作成→保存→一覧表示確認 | Playwright |
| フィールド検出 | テストページでフォーム要素検出 | Playwright |
| マッピング設定 | 検出フィールド→データセット紐付け | Playwright |
| 一括入力 | マッピング済みフォームへの入力実行 | Playwright |
| キーボードショートカット | Ctrl+Shift+F での入力実行 | Playwright |
| インポート/エクスポート | JSON/CSV往復変換 | Playwright |
| 多言語切替 | 日本語↔英語の表示切替 | Playwright |

**Playwright設定例**

```typescript
// playwright.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  use: {
    // Chrome拡張機能をロード
    browserName: 'chromium',
    launchOptions: {
      args: [
        `--disable-extensions-except=${path.join(__dirname, 'extension')}`,
        `--load-extension=${path.join(__dirname, 'extension')}`,
      ],
    },
  },
});
```

### パフォーマンステスト

| 項目 | 目標値 | 計測方法 |
|------|--------|----------|
| WASM初期化 | 200ms以下 | Performance API |
| フィールド検出 | 500ms以下 | Performance API |
| 100フィールド入力 | 1秒以下 | Performance API |
| データセット一覧表示（1000件） | 1秒以下 | Performance API |
| WASMファイルサイズ | 500KB以下 | ビルド後ファイルサイズ |

---

## セキュリティ考慮事項

### 脅威モデル

| 脅威 | リスク | 対策 |
|------|--------|------|
| ローカルデータ漏洩 | 中 | AES-256-GCM暗号化 |
| メモリダンプ攻撃 | 低 | WASMメモリ内でのキー管理 |
| XSS経由の攻撃 | 低 | Content ScriptのDOM操作制限 |
| ブルートフォース | 中 | ロックアウト機能（3回失敗で5分） |
| マスターパスワード忘れ | 中 | リセット機能（データ削除警告付き） |

### セキュリティコントロール

**データ保護**
- AES-256-GCMによる保存データ暗号化
- NonceはAES-GCM要件に従い12バイト一意
- Saltはキー導出時に32バイトランダム

**認証**
- マスターパスワードハッシュはArgon2idで保存
- 3回連続失敗で5分間ロックアウト
- セッション中は暗号化キーをWASMメモリ内に保持

**権限最小化**
- Manifest V3: 必要最小限のpermissions
- Content Script: DOM読み取りと値設定のみ
- host_permissions: ユーザーが訪問したページのみ

---

## パフォーマンスとスケーラビリティ

### パフォーマンス目標

| 指標 | 目標 | 計測ポイント |
|------|------|--------------|
| 起動時間 | 200ms | Popup表示完了まで |
| フィールド検出 | 500ms | 検出結果返却まで |
| 100フィールド入力 | 1秒 | 全フィールド入力完了まで |
| WASM合計サイズ | 500KB | ビルド後の合計サイズ |

### 最適化戦略

**WASMサイズ最適化**
```toml
# Cargo.toml
[profile.release]
lto = true
codegen-units = 1
opt-level = "z"
```
- wasm-optによる後処理
- 未使用コード削除

**実行速度最適化**
- データセット一覧: 仮想スクロール（1000件以上対応）
- 検索: インクリメンタルサーチ（入力中に結果更新）
- シリアライズ: 差分更新（全体再シリアライズ回避）

---

## ディレクトリ構成

```
qa-form-filler/
├── Cargo.toml                    # ワークスペース定義
├── rust/
│   ├── core/                     # コアロジック（WASM共通）
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── models/           # データモデル
│   │   │   │   ├── mod.rs
│   │   │   │   ├── dataset.rs
│   │   │   │   ├── mapping.rs
│   │   │   │   └── history.rs
│   │   │   ├── crypto/           # 暗号化
│   │   │   │   ├── mod.rs
│   │   │   │   └── aes_gcm.rs
│   │   │   ├── mapping/          # マッピングエンジン
│   │   │   │   ├── mod.rs
│   │   │   │   └── matcher.rs
│   │   │   ├── generator/        # 動的値生成
│   │   │   │   ├── mod.rs
│   │   │   │   └── rules.rs
│   │   │   ├── parser/           # インポート/エクスポート
│   │   │   │   ├── mod.rs
│   │   │   │   ├── json.rs
│   │   │   │   └── csv.rs
│   │   │   ├── i18n/             # 多言語対応
│   │   │   │   ├── mod.rs
│   │   │   │   └── locales/
│   │   │   │       ├── ja.json
│   │   │   │       └── en.json
│   │   │   └── migration/        # マイグレーション
│   │   │       ├── mod.rs
│   │   │       └── migrations.rs
│   │   └── Cargo.toml
│   ├── popup-wasm/               # Popup用WASMモジュール
│   │   ├── src/lib.rs
│   │   └── Cargo.toml
│   ├── content-wasm/             # ContentScript用WASMモジュール
│   │   ├── src/lib.rs
│   │   └── Cargo.toml
│   └── worker-wasm/              # ServiceWorker用WASMモジュール
│       ├── src/lib.rs
│       └── Cargo.toml
├── extension/
│   ├── manifest.json
│   ├── _locales/                 # Chrome i18n
│   │   ├── ja/
│   │   │   └── messages.json
│   │   └── en/
│   │       └── messages.json
│   ├── popup/
│   │   ├── popup.html
│   │   ├── popup.css
│   │   ├── popup.js              # 薄いJSブリッジ
│   │   └── components/           # UIコンポーネント
│   │       ├── onboarding.js
│   │       └── ...
│   ├── content/
│   │   └── content.js            # 薄いJSブリッジ
│   ├── background/
│   │   └── service-worker.js
│   ├── icons/
│   │   ├── icon16.png
│   │   ├── icon32.png
│   │   ├── icon48.png
│   │   └── icon128.png
│   └── wasm/                     # ビルド成果物
│       ├── popup_wasm.js
│       ├── popup_wasm_bg.wasm
│       ├── content_wasm.js
│       ├── content_wasm_bg.wasm
│       ├── worker_wasm.js
│       └── worker_wasm_bg.wasm
├── e2e/                          # E2Eテスト
│   ├── onboarding.spec.ts
│   ├── dataset.spec.ts
│   ├── mapping.spec.ts
│   └── fill.spec.ts
├── scripts/
│   ├── build.sh                  # ビルドスクリプト
│   └── test.sh                   # テストスクリプト
├── playwright.config.ts
└── README.md
```

---

## 変更履歴

| バージョン | 日付 | 変更内容 |
|------------|------|----------|
| 1.0 | 2025年 | 初版作成（Phase 1 MVP設計） |
| 1.1 | 2025年 | 多言語対応(i18n)設計追加、マイグレーション設計追加、manifest.json完全版追加、キーボードショートカット詳細追加、オンボーディング設計追加、プリセットテンプレート定義追加、CSVパース仕様詳細化、autocomplete分類ロジック追加、シーケンス永続化タイミング明確化、履歴自動削除ロジック追加、E2Eテストツール(Playwright)追加、Phase2要件のトレーサビリティ明記 |

---

*Document Version: 1.1*  
*Author: Claude*