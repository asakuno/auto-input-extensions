# QA Form Filler

[![Chrome Web Store](https://img.shields.io/badge/Chrome-Extension-green.svg)](https://chrome.google.com/webstore)
[![Manifest V3](https://img.shields.io/badge/Manifest-V3-blue.svg)](https://developer.chrome.com/docs/extensions/mv3/)
[![Rust](https://img.shields.io/badge/Rust-WASM-orange.svg)](https://www.rust-lang.org/)

QA業務のWebフォーム入力を効率化するChrome拡張機能です。テストデータを保存し、ワンクリックでフォームに一括入力できます。

A Chrome extension that streamlines web form filling for QA tasks. Save test data and auto-fill forms with one click.

## Features / 機能

- **データセット管理**: テストデータのセットを作成・保存・編集
- **フィールド自動検出**: Webページのフォームフィールドを自動検出
- **スマートマッピング**: フィールドとデータの紐付けを保存
- **一括入力**: ワンクリックで全フィールドに入力
- **動的値生成**: シーケンス、ランダム文字列、タイムスタンプ、UUID
- **インポート/エクスポート**: JSON/CSV形式でデータを共有
- **セキュリティ**: AES-256-GCM暗号化、マスターパスワード保護
- **多言語対応**: 日本語・英語

## Technology / 技術

- **Core**: Rust + WebAssembly
- **Extension**: Chrome Extension Manifest V3
- **Storage**: chrome.storage.local (local only)
- **Encryption**: AES-256-GCM, Argon2id

## Installation / インストール

### From Chrome Web Store

1. [Chrome Web Store](https://chrome.google.com/webstore) でQA Form Fillerを検索
2. 「Chromeに追加」をクリック

### From Source / ソースからビルド

#### Prerequisites / 前提条件

- Rust (stable)
- wasm-pack
- Node.js 18+
- Docker (optional)

#### Build / ビルド

```bash
# Clone repository
git clone https://github.com/[your-username]/qa-form-filler.git
cd qa-form-filler

# Install dependencies
npm install

# Build WASM modules
make build-local
# or with Docker
make build

# Generate icons
npm run icons

# Create package
npm run package
```

#### Load in Chrome / Chromeで読み込み

1. Chrome で `chrome://extensions` を開く
2. 「デベロッパーモード」を有効化
3. 「パッケージ化されていない拡張機能を読み込む」をクリック
4. `extension` ディレクトリを選択

## Usage / 使い方

### Quick Start / クイックスタート

1. 拡張機能アイコンをクリックしてPopupを開く
2. 「新規作成」でデータセットを作成
3. テスト用のフィールド（名前、メール等）を追加
4. Webフォームで「マッピング」を設定
5. 「入力実行」をクリック

### Keyboard Shortcuts / キーボードショートカット

| Shortcut | Action |
|----------|--------|
| Ctrl+Shift+F | フォームに一括入力 |
| Ctrl+Shift+M | マッピング画面を開く |

### Dynamic Values / 動的値

| Type | Format | Example |
|------|--------|---------|
| Sequence | prefix + number + suffix | test+1@example.com |
| Random String | configurable charset | aB3xY9... |
| Random Number | min-max range | 42 |
| Timestamp | date/time format | 2025-01-15 |
| UUID | v4 format | 550e8400-e29b-41d4-a716... |

## Development / 開発

### Commands / コマンド

```bash
# Build
make build-local      # Local build
make build            # Docker build
make dev              # Development build (no optimization)

# Test
make test-local       # Rust unit tests
make e2e              # E2E tests (Playwright)
make e2e-ui           # E2E tests with UI

# Code Quality
make lint             # Clippy
make fmt              # Format code
make check            # All checks

# Release
make package          # Create ZIP package
make release-package  # Full release build + package
```

### Project Structure / プロジェクト構成

```
qa-form-filler/
├── rust/
│   ├── core/           # Shared business logic
│   ├── popup-wasm/     # Popup WASM module
│   ├── content-wasm/   # Content script WASM module
│   └── worker-wasm/    # Service worker WASM module
├── extension/
│   ├── popup/          # Popup UI
│   ├── content/        # Content script
│   ├── background/     # Service worker
│   ├── wasm/           # Built WASM files
│   └── icons/          # Extension icons
├── e2e/                # E2E tests
└── docs/               # Documentation
```

## Security / セキュリティ

- All data is stored locally only
- Optional AES-256-GCM encryption
- Master password with Argon2id hashing
- No external data transmission

See [Privacy Policy](docs/PRIVACY_POLICY.md) for details.

## Contributing / 貢献

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests: `make check`
5. Submit a pull request

## License / ライセンス

MIT License

## Changelog / 変更履歴

See [CHANGELOG.md](CHANGELOG.md) for version history.
