# 技術設計書

## 概要

**目的**: 本機能は、フォームフィールド検出後のデータセット作成を自動化し、QAエンジニアの作業効率を大幅に向上させる。

**ユーザー**: QAエンジニアが、検出されたフォームフィールドからワンクリックでデータセットを生成し、手動入力の手間を削減する。

**影響**: 既存のPopup UIに「検出フィールドからデータセット作成」機能を追加。`MappingService`に新しいフィールド生成ロジックを追加し、既存のデータセット作成フローを拡張する。

### ゴール

- 検出フィールドから適切なラベルとフィールドタイプを推測し、`FieldValue`を自動生成
- ユーザーが保存前に自動生成フィールドをプレビュー・編集可能
- 隠しフィールドやシステムフィールドの自動除外
- 日本語/英語の多言語対応

### 非ゴール

- フィールド値の自動入力（値は空文字列で初期化）
- 既存マッピング機能との統合（別機能として分離）
- 動的値ルールの自動推測

## アーキテクチャ

### 既存アーキテクチャ分析

本機能は既存システムを拡張する形で実装する：

- **現行パターン**: Rust/WASMコアによるビジネスロジック + JavaScript薄ブリッジ
- **既存ドメイン境界**: `MappingService`（マッピングロジック）、`I18nService`（多言語対応）
- **維持すべき統合ポイント**: `popup.js`の`openDatasetModal()`、Service Worker経由のストレージアクセス

### ハイレベルアーキテクチャ

```mermaid
graph TB
    subgraph Popup["Popup UI (JavaScript)"]
        A[検出フィールドセクション] --> B[自動生成ボタン]
        B --> C[データセットモーダル]
    end

    subgraph WASM["popup-wasm Module"]
        D[generate_dataset_fields]
        E[extract_label]
        F[map_field_type]
    end

    subgraph Core["core Library (Rust)"]
        G[DatasetGenerator]
        H[LabelExtractor]
        I[MappingService]
        J[I18nService]
    end

    B --> D
    D --> G
    G --> H
    G --> I
    G --> J
    C --> D
```

**アーキテクチャ統合**:
- 既存パターン維持: Rust/WASMでビジネスロジック、JSは薄いブリッジ
- 新規コンポーネント: `DatasetGenerator`（コア）、WASM公開関数
- 技術スタック整合: `serde_json`、`wasm-bindgen`使用
- Steering準拠: `structure.md`のモジュール構成に従う

### 技術スタック整合

| レイヤー | 技術 | 目的 |
|---------|------|------|
| UIロジック | JavaScript | イベントハンドリング、DOM操作 |
| ビジネスロジック | Rust/WASM | フィールド生成、ラベル抽出、タイプマッピング |
| 国際化 | I18nService | autocomplete値の多言語ラベル生成 |
| シリアライズ | serde_json | JS-WASM間データ受け渡し |

### 主要設計決定

#### 決定1: ラベル生成の優先順位

- **決定**: `label_text` > `name` > `placeholder` > `autocomplete` > 連番の優先順位でラベルを生成
- **コンテキスト**: 複数の属性から最も適切なラベルを選択する必要がある
- **代替案**:
  1. すべての属性を結合（冗長になる）
  2. `name`属性のみ使用（ユーザーに分かりにくい）
  3. 機械学習による推測（複雑すぎる）
- **選択アプローチ**: ユーザーにとって最も理解しやすい情報源を優先
- **理由**: `label_text`はフォーム作成者が意図したラベルであり、ユーザーにとって最も直感的
- **トレードオフ**: 複数属性を考慮するため処理は若干複雑になるが、生成ラベルの品質が向上

#### 決定2: 既存MappingService.input_type_to_field_typeの再利用

- **決定**: 既存の`input_type_to_field_type`関数を拡張し、`month`/`week`タイプを追加
- **コンテキスト**: HTML input typeからFieldTypeへの変換が必要
- **代替案**:
  1. 新規関数を作成（コード重複）
  2. 完全に別のマッピングテーブル（一貫性欠如）
- **選択アプローチ**: 既存関数を維持しつつ、新しいタイプ対応を追加
- **理由**: コードの再利用性と一貫性を維持
- **トレードオフ**: 既存テストへの影響を最小限に抑えつつ拡張

## システムフロー

### フィールド自動生成フロー

```mermaid
sequenceDiagram
    participant User as ユーザー
    participant Popup as Popup UI
    participant WASM as popup-wasm
    participant Core as core Library

    User->>Popup: フィールド検出完了
    Popup->>Popup: 検出フィールド表示
    Popup->>Popup: 「自動生成」ボタン表示

    User->>Popup: 「自動生成」ボタンクリック
    Popup->>WASM: generate_dataset_fields(detected_fields, locale)
    WASM->>Core: DatasetGenerator::generate(fields, locale)

    Core->>Core: フィルタリング（hidden/system除外）
    Core->>Core: ラベル抽出
    Core->>Core: タイプマッピング
    Core->>Core: 重複ラベル解決

    Core-->>WASM: GeneratedFields
    WASM-->>Popup: JSON(GeneratedFields)

    Popup->>Popup: プレビューモーダル表示
    User->>Popup: フィールド編集（任意）
    User->>Popup: 保存ボタンクリック
    Popup->>Popup: saveDatasetFromModal()
```

### フィールド除外判定フロー

```mermaid
flowchart TD
    A[DetectedField入力] --> B{is_hidden == true?}
    B -->|Yes| C[除外]
    B -->|No| D{input_type判定}
    D -->|hidden/submit/button/reset/image| C
    D -->|その他| E[生成対象]
    E --> F[ラベル抽出]
    F --> G[タイプマッピング]
    G --> H[GeneratedField出力]
```

## 要件トレーサビリティ

| 要件 | 要件概要 | コンポーネント | インターフェース | フロー |
|------|---------|---------------|-----------------|--------|
| 1 | 自動生成トリガー | Popup UI | ボタン表示ロジック | フィールド自動生成フロー |
| 2 | ラベル生成 | LabelExtractor | extract_label() | ラベル抽出 |
| 3 | タイプマッピング | MappingService | input_type_to_field_type() | タイプマッピング |
| 4 | プレビュー編集 | Popup UI | renderGeneratedFields() | プレビューモーダル |
| 5 | フィールド除外 | DatasetGenerator | filter_fields() | フィールド除外判定フロー |
| 6 | 初期値設定 | DatasetGenerator | set_default_value() | GeneratedField出力 |
| 7 | 保存ワークフロー | Popup UI | saveDatasetFromModal() | 保存処理 |
| 8 | エラーハンドリング | DatasetGenerator | GenerationResult | 全フロー |
| 9 | UI/UX | Popup UI | CSS/HTML | 全UI |
| 10 | 多言語対応 | I18nService | t(), autocomplete_to_label() | ラベル抽出 |

## コンポーネントとインターフェース

### Rustコアライブラリ

#### DatasetGenerator

**責務と境界**
- **主責務**: DetectedFieldからFieldValueへの変換、フィールドフィルタリング、ラベル生成
- **ドメイン境界**: generator/モジュール配下
- **データ所有**: 生成されたFieldValueの一時的な所有
- **トランザクション境界**: 単一生成処理内で完結

**依存関係**
- **Inbound**: popup-wasm
- **Outbound**: MappingService, I18nService
- **External**: なし

**サービスインターフェース**

```rust
/// データセットフィールド自動生成サービス
pub struct DatasetGenerator {
    i18n: I18nService,
}

impl DatasetGenerator {
    /// 検出フィールドからFieldValueリストを生成
    fn generate(
        detected_fields: Vec<DetectedField>,
        locale: Locale,
    ) -> GenerationResult;

    /// フィールドをフィルタリング（hidden/system除外）
    fn filter_fields(fields: &[DetectedField]) -> Vec<DetectedField>;

    /// 単一フィールドを変換
    fn convert_field(
        field: &DetectedField,
        index: usize,
        locale: Locale,
    ) -> Option<GeneratedField>;
}

/// 生成結果
pub struct GenerationResult {
    /// 生成されたフィールド
    pub fields: Vec<GeneratedField>,
    /// 除外されたフィールド数
    pub excluded_count: usize,
    /// エラーがあった場合のメッセージ
    pub errors: Vec<String>,
}

/// 生成されたフィールド（プレビュー用の追加情報付き）
pub struct GeneratedField {
    /// 生成されたFieldValue
    pub field_value: FieldValue,
    /// 元のDetectedFieldのtemp_id
    pub source_temp_id: String,
    /// ラベル生成元（"label_text", "name", "placeholder", etc.）
    pub label_source: String,
    /// 元のname属性（ツールチップ用）
    pub original_name: Option<String>,
}
```

- **事前条件**: detected_fieldsが空でないこと
- **事後条件**: 除外対象以外のすべてのフィールドが変換される
- **不変条件**: 生成されるラベルは一意

#### LabelExtractor

**責務と境界**
- **主責務**: DetectedFieldの属性からラベル文字列を抽出
- **ドメイン境界**: generator/モジュール配下

**依存関係**
- **Inbound**: DatasetGenerator
- **Outbound**: I18nService

**サービスインターフェース**

```rust
/// ラベル抽出サービス
pub struct LabelExtractor;

impl LabelExtractor {
    /// フィールドからラベルを抽出
    fn extract(
        field: &DetectedField,
        index: usize,
        locale: Locale,
        i18n: &I18nService,
    ) -> (String, String);

    /// autocomplete属性からローカライズされたラベルを生成
    fn autocomplete_to_label(
        autocomplete: &str,
        locale: Locale,
        i18n: &I18nService,
    ) -> Option<String>;

    /// 重複ラベルに連番を付与
    fn resolve_duplicates(labels: Vec<String>) -> Vec<String>;
}
```

### popup-wasmモジュール

#### WASM公開関数

**責務と境界**
- **主責務**: JS-Rust間のブリッジ、JSONシリアライズ/デシリアライズ
- **ドメイン境界**: popup-wasm/src/lib.rs

**依存関係**
- **Inbound**: popup.js
- **Outbound**: DatasetGenerator, I18nService

**サービスインターフェース**

```rust
use wasm_bindgen::prelude::*;

/// 検出フィールドからデータセットフィールドを生成
#[wasm_bindgen]
pub fn generate_dataset_fields(
    detected_fields_json: &str,
    locale: &str,
) -> String;

/// 生成結果のJSON構造
/// {
///   "fields": [GeneratedField...],
///   "excluded_count": number,
///   "errors": [string...]
/// }
```

### Popup UI（JavaScript）

#### 自動生成ボタンと表示ロジック

**責務と境界**
- **主責務**: 検出フィールド数に応じたボタン表示/非表示
- **ドメイン境界**: extension/popup/popup.js

**統合戦略**
- **修正アプローチ**: 既存のrescan処理後にボタン表示ロジックを追加
- **後方互換性**: 既存の「新規データセット」ボタンは維持
- **マイグレーションパス**: 不要（UI追加のみ）

**イベントハンドラ**

```javascript
// 検出フィールドからデータセットを作成
async function openDatasetModalFromDetected() {
    const detectedFields = await getDetectedFields();
    if (!detectedFields || detectedFields.length === 0) return;

    const result = wasmModule.generate_dataset_fields(
        JSON.stringify(detectedFields),
        currentLocale
    );

    const generated = JSON.parse(result);
    openDatasetModalWithGeneratedFields(generated);
}

// 自動生成フィールド付きでモーダルを開く
function openDatasetModalWithGeneratedFields(generated) {
    currentEditDataset = null;
    editFieldsData = generated.fields.map(gf => gf.field_value);
    generatedFieldsMetadata = generated.fields; // メタデータ保持

    // モーダル表示
    const modal = document.getElementById('dataset-modal');
    modal.classList.remove('hidden');

    // タイトル変更
    document.getElementById('dataset-modal-title').textContent =
        translate('popup.dataset.create_from_detected');

    // 除外メッセージ表示
    if (generated.excluded_count >= 5) {
        showExcludedMessage(generated.excluded_count);
    }

    renderGeneratedFields();
}

// 自動生成フィールドの描画
function renderGeneratedFields() {
    // 既存のrenderEditFields()を拡張
    // 自動生成インジケーター追加
    // ツールチップ追加
}
```

## データモデル

### ドメインモデル

**コア概念**:

- **DetectedField（既存）**: フォーム要素の検出情報
- **FieldValue（既存）**: データセット内のフィールド値
- **GeneratedField（新規）**: 生成されたフィールドと生成メタデータ

**ビジネスルールと不変条件**:

- ラベルはデータセット内で一意でなければならない
- フィールドタイプはFieldType enumの値のみ
- 初期値は空文字列（Checkbox以外）

### 論理データモデル

```mermaid
erDiagram
    DetectedField ||--o| GeneratedField : "generates"
    GeneratedField ||--|| FieldValue : "contains"

    DetectedField {
        string temp_id
        string tag_name
        string input_type
        string name
        string id
        string placeholder
        string label_text
        string autocomplete
        boolean is_hidden
        string css_selector
    }

    GeneratedField {
        string source_temp_id
        string label_source
        string original_name
    }

    FieldValue {
        string id
        string label
        FieldValueType value
        FieldType field_type
    }
```

### autocomplete属性のラベルマッピング

| autocomplete値 | 日本語ラベル | 英語ラベル |
|---------------|-------------|-----------|
| email | メールアドレス | Email Address |
| tel | 電話番号 | Phone Number |
| tel-national | 電話番号 | Phone Number |
| name | 氏名 | Full Name |
| given-name | 名 | First Name |
| family-name | 姓 | Last Name |
| username | ユーザー名 | Username |
| current-password | パスワード | Password |
| new-password | 新しいパスワード | New Password |
| postal-code | 郵便番号 | Postal Code |
| address-line1 | 住所1 | Address Line 1 |
| address-line2 | 住所2 | Address Line 2 |
| street-address | 番地 | Street Address |
| bday | 生年月日 | Date of Birth |
| organization | 会社名 | Organization |
| cc-name | カード名義 | Card Holder Name |
| cc-number | カード番号 | Card Number |

## エラーハンドリング

### エラー戦略

すべてのエラーは回復可能とし、空のデータセット作成モーダルへのフォールバックを提供する。

### エラーカテゴリと対応

**ユーザーエラー（入力検証）**:
- 空のラベル → 「フィールド {連番}」で自動補完
- 重複ラベル → 連番付与で解決

**システムエラー**:
- WASM関数呼び出し失敗 → エラーメッセージ表示、空モーダルにフォールバック
- JSONパースエラー → 該当フィールドをスキップ、ログ出力

**ビジネスロジックエラー**:
- 全フィールドが除外対象 → 「生成可能なフィールドがありません」メッセージ表示
- 予期しないフィールド構造 → スキップして処理継続

### エラーフロー

```mermaid
flowchart TD
    A[generate_dataset_fields呼び出し] --> B{WASM利用可能?}
    B -->|No| C[エラーログ出力]
    C --> D[空モーダルにフォールバック]
    B -->|Yes| E{JSONパース成功?}
    E -->|No| C
    E -->|Yes| F{生成フィールドあり?}
    F -->|No| G[メッセージ表示]
    G --> D
    F -->|Yes| H[プレビューモーダル表示]
```

## テスト戦略

### ユニットテスト

1. **DatasetGenerator.filter_fields**: hidden/systemフィールドの正確な除外
2. **LabelExtractor.extract**: 優先順位に従ったラベル抽出
3. **LabelExtractor.autocomplete_to_label**: autocomplete値の正確なマッピング
4. **LabelExtractor.resolve_duplicates**: 重複ラベルへの連番付与
5. **MappingService.input_type_to_field_type**: 拡張タイプ（month/week）のマッピング

### 統合テスト

1. **WASM-JS連携**: generate_dataset_fields関数の正常動作
2. **多言語対応**: ja/en両言語でのラベル生成
3. **エラー伝播**: Rustエラーの適切なJS側への伝達
4. **大量フィールド**: 100フィールドの処理パフォーマンス

### E2Eテスト

1. **基本フロー**: フィールド検出 → 自動生成 → 編集 → 保存
2. **空フィールド検出**: ボタン非表示の確認
3. **全除外ケース**: 適切なメッセージ表示
4. **混合フィールド**: 自動生成 + 手動追加フィールドの共存
5. **言語切り替え**: 設定変更後のラベル生成

## セキュリティ考慮事項

### XSS対策

- 生成されたラベルはHTML表示前にエスケープ
- `escapeHtml()`関数で処理

### データ検証

- 入力DetectedFieldのJSONスキーマ検証
- 予期しないプロパティの無視（寛容なパース）

## i18n翻訳キー追加

以下の翻訳キーを`ja.json`/`en.json`に追加:

```json
{
  "popup": {
    "dataset": {
      "create_from_detected": "検出フィールドからデータセットを作成",
      "create_from_detected_button": "検出フィールドから作成",
      "excluded_message": "{count}件のシステムフィールドを除外しました",
      "no_generatable_fields": "生成可能なフィールドがありません",
      "auto_generated_indicator": "自動生成",
      "original_name_tooltip": "元のフィールド名: {name}"
    }
  },
  "autocomplete": {
    "email": "メールアドレス",
    "tel": "電話番号",
    "name": "氏名",
    "given-name": "名",
    "family-name": "姓",
    "username": "ユーザー名",
    "current-password": "パスワード",
    "new-password": "新しいパスワード",
    "postal-code": "郵便番号",
    "address-line1": "住所1",
    "address-line2": "住所2",
    "street-address": "番地",
    "bday": "生年月日",
    "organization": "会社名",
    "cc-name": "カード名義",
    "cc-number": "カード番号"
  }
}
```
