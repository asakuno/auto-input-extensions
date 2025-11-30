# QA用フォーム自動入力 Chrome拡張機能
## 仕様書・要件定義書

---

## 1. プロジェクト概要

### 1.1 プロジェクト名
**QA Form Filler** (仮称)

### 1.2 目的
QA業務において、Webフォームへのテストデータ入力作業を効率化する。保存したテストデータセットを任意のWebサイトのフォームに一括入力できるChrome拡張機能を開発する。

### 1.3 技術方針
- **Rust/WebAssembly (WASM)** を最大限活用
- フロントエンド連携部分のみ最小限のJavaScriptを使用

---

## 2. 機能要件

### 2.1 コア機能

| ID | 機能名 | 説明 | 優先度 |
|----|--------|------|--------|
| F-001 | データセット作成 | フォーム入力値のセット（名前、メール、住所等）を作成・保存 | 必須 |
| F-002 | データセット管理 | 保存したデータセットの編集・削除・複製 | 必須 |
| F-003 | フィールドマッピング | Webページのフォームフィールドと保存データを紐付け | 必須 |
| F-004 | 一括入力 | マッピングに基づき、フォームへデータを一括反映 | 必須 |
| F-005 | フィールド自動検出 | ページ内のinput/select/textarea要素を自動検出 | 必須 |
| F-006 | マッピングルール保存 | URL/ドメイン単位でマッピング設定を保存 | 必須 |
| F-007 | データインポート/エクスポート | JSON/CSV形式でのデータ入出力 | 高 |
| F-008 | テンプレート機能 | よく使うデータパターンのテンプレート化 | 中 |
| F-009 | 乱数/シーケンス生成 | メールアドレスに連番を付与する等の動的値生成 | 中 |

### 2.2 将来機能（Phase 2）

| ID | 機能名 | 説明 |
|----|--------|------|
| F-101 | クラウド同期 | ユーザーアカウントによるデータ同期 |
| F-102 | チーム共有 | チームメンバー間でのデータセット共有 |
| F-103 | 履歴管理 | 入力履歴の記録と再利用 |

---

## 3. 非機能要件

### 3.1 パフォーマンス
- フォーム検出: 500ms以内
- データ入力処理: 100フィールドを1秒以内に入力完了
- 拡張機能起動: 200ms以内

### 3.2 セキュリティ
- ローカル保存データは暗号化（AES-256-GCM）
- マスターパスワードによる保護（オプション）
- センシティブデータ（パスワード等）のマスク表示

### 3.3 対応環境
- Chrome バージョン 110以上
- Manifest V3 準拠

### 3.4 データ容量
- ローカルストレージ: chrome.storage.local（最大10MB）
- 1データセットあたり最大100フィールド

---

## 4. システムアーキテクチャ

### 4.1 技術スタック

```
┌─────────────────────────────────────────────────────────┐
│                    Chrome Extension                      │
├─────────────────────────────────────────────────────────┤
│  ┌─────────────────┐    ┌─────────────────────────────┐ │
│  │   Popup UI      │    │      Content Script         │ │
│  │   (HTML/CSS)    │    │  ┌─────────────────────┐    │ │
│  │        │        │    │  │  JS Bridge (薄い)   │    │ │
│  │        ▼        │    │  │        │            │    │ │
│  │  ┌──────────┐   │    │  │        ▼            │    │ │
│  │  │   WASM   │   │    │  │  ┌──────────────┐  │    │ │
│  │  │  Module  │◄──┼────┼──┼─►│  WASM Module │  │    │ │
│  │  │          │   │    │  │  │              │  │    │ │
│  │  │ ・UI Logic│   │    │  │  │・DOM解析     │  │    │ │
│  │  │ ・データ管理│  │    │  │  │・マッピング  │  │    │ │
│  │  │ ・暗号化  │   │    │  │  │・入力処理    │  │    │ │
│  │  └──────────┘   │    │  │  └──────────────┘  │    │ │
│  └─────────────────┘    │  └─────────────────────┘    │ │
│                         └─────────────────────────────┘ │
├─────────────────────────────────────────────────────────┤
│                   Service Worker                         │
│  ┌──────────────────────────────────────────────────┐   │
│  │  WASM Module                                      │   │
│  │  ・ストレージ管理  ・暗号化/復号  ・データ検証    │   │
│  └──────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────┘
```

### 4.2 Rust/WASM 担当領域（最大化）

| コンポーネント | Rust/WASM | JavaScript | 備考 |
|---------------|-----------|------------|------|
| データモデル定義 | ✅ | - | 構造体定義、バリデーション |
| データ暗号化/復号 | ✅ | - | AES-256-GCM |
| シリアライズ/デシリアライズ | ✅ | - | serde使用 |
| マッピングロジック | ✅ | - | フィールド照合アルゴリズム |
| 動的値生成 | ✅ | - | 乱数、シーケンス、日付等 |
| インポート/エクスポート処理 | ✅ | - | JSON/CSV パース |
| DOM要素取得 | - | ✅ | Web API呼び出し |
| DOM操作（値設定） | - | ✅ | input.value設定等 |
| Chrome API呼び出し | - | ✅ | storage, tabs等 |
| イベントリスナー | - | ✅ | click, input等 |

### 4.3 ディレクトリ構成

```
qa-form-filler/
├── Cargo.toml
├── rust/
│   ├── core/                 # コアロジック（WASM共通）
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── models/       # データモデル
│   │   │   ├── crypto/       # 暗号化
│   │   │   ├── mapping/      # マッピングエンジン
│   │   │   ├── generator/    # 動的値生成
│   │   │   └── parser/       # インポート/エクスポート
│   │   └── Cargo.toml
│   ├── popup-wasm/           # Popup用WASMモジュール
│   │   ├── src/lib.rs
│   │   └── Cargo.toml
│   ├── content-wasm/         # ContentScript用WASMモジュール
│   │   ├── src/lib.rs
│   │   └── Cargo.toml
│   └── worker-wasm/          # ServiceWorker用WASMモジュール
│       ├── src/lib.rs
│       └── Cargo.toml
├── extension/
│   ├── manifest.json
│   ├── popup/
│   │   ├── popup.html
│   │   ├── popup.css
│   │   └── popup.js          # 薄いJSブリッジ
│   ├── content/
│   │   └── content.js        # 薄いJSブリッジ
│   ├── background/
│   │   └── service-worker.js
│   └── wasm/                 # ビルド成果物
│       ├── popup_wasm.js
│       ├── popup_wasm_bg.wasm
│       ├── content_wasm.js
│       ├── content_wasm_bg.wasm
│       ├── worker_wasm.js
│       └── worker_wasm_bg.wasm
├── scripts/
│   └── build.sh              # ビルドスクリプト
└── README.md
```

---

## 5. データモデル

### 5.1 データセット (DataSet)

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct DataSet {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub fields: Vec<FieldValue>,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FieldValue {
    pub id: Uuid,
    pub label: String,           // 表示名（例: "メールアドレス"）
    pub value: FieldValueType,   // 実際の値または生成ルール
    pub field_type: FieldType,   // フィールドの種類
}

#[derive(Serialize, Deserialize, Clone)]
pub enum FieldValueType {
    Static(String),              // 固定値
    Dynamic(DynamicRule),        // 動的生成
}

#[derive(Serialize, Deserialize, Clone)]
pub enum DynamicRule {
    Sequence { prefix: String, start: u32 },           // test+1@example.com
    RandomString { length: usize, charset: String },   // ランダム文字列
    RandomNumber { min: i64, max: i64 },               // ランダム数値
    Timestamp { format: String },                       // 現在日時
    Uuid,                                               // UUID生成
}

#[derive(Serialize, Deserialize, Clone)]
pub enum FieldType {
    Text,
    Email,
    Password,
    Number,
    Tel,
    Date,
    Select,
    Radio,
    Checkbox,
    Textarea,
}
```

### 5.2 マッピングルール (MappingRule)

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct SiteMapping {
    pub id: Uuid,
    pub url_pattern: String,      // URL or ドメインパターン
    pub mappings: Vec<FieldMapping>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct FieldMapping {
    pub field_value_id: Uuid,     // DataSet内のFieldValueを参照
    pub selector: FieldSelector,   // DOM要素の特定方法
}

#[derive(Serialize, Deserialize, Clone)]
pub enum FieldSelector {
    CssSelector(String),          // CSSセレクタ
    XPath(String),                // XPath
    Attributes {                  // 属性ベース
        name: Option<String>,
        id: Option<String>,
        placeholder: Option<String>,
        label_text: Option<String>,
    },
}
```

### 5.3 ストレージ構造

```rust
#[derive(Serialize, Deserialize)]
pub struct AppStorage {
    pub version: String,
    pub datasets: Vec<DataSet>,
    pub site_mappings: Vec<SiteMapping>,
    pub settings: AppSettings,
}

#[derive(Serialize, Deserialize)]
pub struct AppSettings {
    pub encryption_enabled: bool,
    pub auto_detect_fields: bool,
    pub default_delay_ms: u32,     // 入力間の遅延
    pub language: String,
}
```

---

## 6. 画面設計

### 6.1 Popup画面

```
┌────────────────────────────────────────┐
│  QA Form Filler              [⚙️] [?]  │
├────────────────────────────────────────┤
│  ┌────────────────────────────────────┐│
│  │ 🔽 データセット選択                 ││
│  │ ┌────────────────────────────────┐ ││
│  │ │ 📋 テストユーザーA              │ ││
│  │ │ 📋 テストユーザーB              │ ││
│  │ │ 📋 管理者データ                 │ ││
│  │ │ ➕ 新規作成                     │ ││
│  │ └────────────────────────────────┘ ││
│  └────────────────────────────────────┘│
├────────────────────────────────────────┤
│  現在のページ: example.com/login       │
│  検出フィールド: 3件                    │
├────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────────┐  │
│  │ 🎯 マッピング │  │ ▶️ 入力実行     │  │
│  └─────────────┘  └─────────────────┘  │
├────────────────────────────────────────┤
│  [インポート]  [エクスポート]  [設定]   │
└────────────────────────────────────────┘
```

### 6.2 マッピング画面

```
┌────────────────────────────────────────┐
│  ← フィールドマッピング                 │
├────────────────────────────────────────┤
│  URL: example.com/login                │
├────────────────────────────────────────┤
│  ページのフィールド    →    データ値    │
│  ─────────────────────────────────────  │
│  📝 username          →  🔽 [ユーザー名]│
│  🔒 password          →  🔽 [パスワード]│
│  ✉️ email             →  🔽 [メール]   │
│  ⬜ (未割当)          →  🔽 [選択...]  │
├────────────────────────────────────────┤
│  [💾 マッピング保存]  [🔄 再検出]      │
└────────────────────────────────────────┘
```

### 6.3 データセット編集画面

```
┌────────────────────────────────────────┐
│  ← データセット編集                     │
├────────────────────────────────────────┤
│  名前: [テストユーザーA            ]   │
│  説明: [ログインテスト用           ]   │
├────────────────────────────────────────┤
│  フィールド一覧                         │
│  ─────────────────────────────────────  │
│  ラベル          値           タイプ    │
│  ────────────────────────────────────   │
│  ユーザー名      test_user    テキスト  │
│  パスワード      ********     パスワード│
│  メール          🔄 動的      メール    │
│                  test+{seq}@...         │
│  [➕ フィールド追加]                    │
├────────────────────────────────────────┤
│  [キャンセル]           [保存]          │
└────────────────────────────────────────┘
```

---

## 7. 処理フロー

### 7.1 一括入力フロー

```
┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐
│  User    │    │  Popup   │    │  WASM    │    │ Content  │
│          │    │  (JS)    │    │ Module   │    │ Script   │
└────┬─────┘    └────┬─────┘    └────┬─────┘    └────┬─────┘
     │               │               │               │
     │ 入力実行クリック│               │               │
     │──────────────►│               │               │
     │               │ get_fill_data │               │
     │               │──────────────►│               │
     │               │               │               │
     │               │   FillData    │               │
     │               │◄──────────────│               │
     │               │               │               │
     │               │         fill_form(data)       │
     │               │──────────────────────────────►│
     │               │               │               │
     │               │               │ process_fill  │
     │               │               │◄──────────────│
     │               │               │               │
     │               │               │ DOM操作指示   │
     │               │               │──────────────►│
     │               │               │               │
     │               │               │   完了通知    │
     │               │◄──────────────────────────────│
     │   完了表示    │               │               │
     │◄──────────────│               │               │
     │               │               │               │
```

### 7.2 フィールド検出フロー

```
1. Content Script がページ読み込み完了を検知
2. DOM から input/select/textarea 要素を収集（JS）
3. 要素情報を WASM モジュールに送信
4. WASM でフィールド解析・分類
   - name/id/placeholder/label から推測
   - type 属性から種類判定
5. 解析結果を返却
6. Popup に表示
```

---

## 8. 使用ライブラリ（Rust）

```toml
[dependencies]
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
js-sys = "0.3"
web-sys = { version = "0.3", features = [...] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1.0", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde", "wasmbind"] }
aes-gcm = "0.10"
rand = "0.8"
csv = "1.3"
regex = "1.10"
thiserror = "1.0"
```

---

## 9. 開発フェーズ

### Phase 1: MVP（4-6週間）
- [ ] プロジェクト構成・ビルド環境構築
- [ ] 基本データモデル実装（Rust）
- [ ] ローカルストレージ管理（Rust + 薄いJS）
- [ ] フィールド検出機能
- [ ] 手動マッピング機能
- [ ] 一括入力機能
- [ ] 基本的なPopup UI

### Phase 2: 機能拡充（3-4週間）
- [ ] 動的値生成機能
- [ ] インポート/エクスポート
- [ ] マッピングルール自動保存
- [ ] データ暗号化
- [ ] 設定画面

### Phase 3: クラウド対応（将来）
- [ ] 認証機能
- [ ] クラウドAPI連携
- [ ] 同期機能
- [ ] チーム共有機能

---

## 10. 技術的考慮事項

### 10.1 WASM の制約と対策

| 制約 | 対策 |
|------|------|
| DOMに直接アクセス不可 | JS経由で要素情報を受け渡し |
| Chrome APIに直接アクセス不可 | JS薄ラッパーで呼び出し |
| 非同期処理の複雑さ | wasm-bindgen-futures使用 |
| WASMファイルサイズ | wasm-opt, LTO, codegen-units=1 |

### 10.2 Manifest V3 対応

```json
{
  "manifest_version": 3,
  "name": "QA Form Filler",
  "version": "1.0.0",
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
    "default_popup": "popup/popup.html"
  },
  "content_scripts": [{
    "matches": ["<all_urls>"],
    "js": ["content/content.js"]
  }],
  "content_security_policy": {
    "extension_pages": "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"
  }
}
```

### 10.3 セキュリティ考慮事項

- パスワードフィールドはメモリ上でSecureStringパターン適用
- エクスポート時のセンシティブデータ除外オプション
- Content Scriptの権限を最小限に
- 外部通信は将来のクラウド同期時のみ（Phase 3）

---

## 11. 作成可否判定

### ✅ 作成可能

**理由:**
1. **技術的実現性**: Rust/WASM + 薄いJSブリッジ構成で十分に実現可能
2. **Rust活用度**: ビジネスロジックの80%以上をRustで実装可能
3. **既存ツール**: wasm-bindgen、wasm-pack等の成熟したツールチェーン
4. **段階的開発**: Phase分割により、MVPから着実に機能拡張可能

**リスクと対策:**
| リスク | 対策 |
|--------|------|
| WASMのデバッグ難易度 | console_error_panic_hook導入、単体テスト充実 |
| 初期ビルド環境構築の複雑さ | 詳細なビルドスクリプト・ドキュメント作成 |
| Manifest V3でのWASM読み込み | CSP設定の検証、必要に応じてwasmモジュール分割 |

---

## 12. 次のステップ

1. **開発環境構築**: Rust, wasm-pack, Node.js環境のセットアップ
2. **プロジェクトスケルトン作成**: 上記ディレクトリ構成でひな形作成
3. **ビルドパイプライン構築**: wasm-pack + webpack/esbuild連携
4. **コアモジュール実装**: データモデル、ストレージ管理から着手

---

*Document Version: 1.0*
*Created: 2025年*
*Author: Claude*
