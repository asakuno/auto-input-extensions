# Technology Stack

## Architecture

Rust/WebAssemblyを最大限活用したChrome拡張機能アーキテクチャ。フロントエンド連携部分のみ最小限のJavaScriptブリッジを使用し、ビジネスロジックはすべてRust/WASMで実装する。

```
Chrome Extension
├── Popup UI (HTML/CSS + 薄いJS + WASM Module)
├── Content Script (薄いJS Bridge + WASM Module)
└── Service Worker (WASM Module)
```

## Core Technologies

- **Language**: Rust (WASM) + JavaScript (ブリッジのみ)
- **Build Tool**: wasm-pack
- **Extension**: Chrome Extension Manifest V3
- **Storage**: chrome.storage.local (最大10MB)

## Key Libraries (Rust)

| ライブラリ | バージョン | 用途 |
|-----------|----------|------|
| wasm-bindgen | 0.2 | WASM-JS連携 |
| wasm-bindgen-futures | 0.4 | WASM非同期処理 |
| serde / serde_json | 1.0 | シリアライズ/デシリアライズ |
| aes-gcm | 0.10 | AES-256-GCM暗号化 |
| argon2 | 0.5 | パスワードハッシュ（Argon2id） |
| uuid | 1.0 | UUID生成 |
| chrono | 0.4 | 日時処理 |
| csv | 1.3 | CSVパース |
| regex | 1.10 | 正規表現 |
| base64 | 0.22 | Base64エンコード/デコード |
| once_cell | 1.19 | 遅延初期化 |
| thiserror | 1.0 | エラー型定義 |

## Development Standards

### Rust/WASM担当領域（最大化）

| コンポーネント | Rust/WASM | JavaScript |
|---------------|-----------|------------|
| データモデル定義 | ✅ | - |
| データ暗号化/復号 | ✅ | - |
| シリアライズ/デシリアライズ | ✅ | - |
| バリデーションロジック | ✅ | - |
| マッピングロジック | ✅ | - |
| 動的値生成 | ✅ | - |
| インポート/エクスポート処理 | ✅ | - |
| DOM要素取得 | - | ✅ |
| DOM操作（値設定） | - | ✅ |
| Chrome API呼び出し | - | ✅ |
| イベントリスナー | - | ✅ |

### パフォーマンス要件

- フォーム検出: 500ms以内
- データ入力処理: 100フィールドを1秒以内
- 拡張機能起動: 200ms以内

### セキュリティ

- ローカル保存データはAES-256-GCMで暗号化
- パスワードフィールドはメモリ上でSecureStringパターン適用
- Content Scriptの権限を最小限に

## Development Environment

### Required Tools

- Rust (stable)
- wasm-pack
- Node.js (Playwright E2E テスト用)
- Chrome バージョン 110以上

### Common Commands

```bash
# ビルド
make build        # Docker経由でWASMモジュールをビルド
make build-local  # ローカル環境でビルド
make dev          # 開発モード（最適化なし、高速ビルド）

# テスト
make test         # Rustユニットテスト（Docker経由）
make test-local   # Rustユニットテスト（ローカル）
make e2e          # E2Eテスト（Playwright）
make e2e-ui       # E2EテストUIモード（デバッグ用）

# コード品質
make lint         # Clippy静的解析
make fmt          # rustfmtフォーマット
make check        # フォーマット・lint・テスト一括実行
```

### E2E Testing (Playwright)

- **設定ファイル**: `playwright.config.ts`
- **テストディレクトリ**: `e2e/`
- **実行方法**: `make e2e` または `npx playwright test`
- **UIモード**: `make e2e-ui` でブラウザでテストを確認可能
- **フィクスチャ**: `e2e/fixtures/` にテスト用HTMLページを配置

## Key Technical Decisions

### WASMの制約と対策

| 制約 | 対策 |
|------|------|
| DOMに直接アクセス不可 | JS経由で要素情報を受け渡し |
| Chrome APIに直接アクセス不可 | JS薄ラッパーで呼び出し |
| 非同期処理の複雑さ | wasm-bindgen-futures使用 |
| WASMファイルサイズ | wasm-opt, LTO, codegen-units=1 |

### Manifest V3対応

```json
{
  "content_security_policy": {
    "extension_pages": "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"
  }
}
```

---
_Document standards and patterns, not every dependency_
