# QA Form Filler - Makefile
# Chrome拡張機能のビルド・テスト用コマンド集

.PHONY: all build test clean dev watch lint fmt check help

# デフォルトターゲット
all: build

# ヘルプ表示
help:
	@echo "QA Form Filler - 利用可能なコマンド"
	@echo ""
	@echo "ビルド:"
	@echo "  make build      - WASMモジュールをビルド（Docker使用）"
	@echo "  make build-local- WASMモジュールをビルド（ローカル）"
	@echo ""
	@echo "テスト:"
	@echo "  make test       - 全テストを実行（Docker使用）"
	@echo "  make test-local - 全テストを実行（ローカル）"
	@echo "  make e2e        - E2Eテストを実行（Playwright）"
	@echo ""
	@echo "開発:"
	@echo "  make dev        - 開発モードでビルド（最適化なし）"
	@echo "  make watch      - ファイル変更を監視して自動ビルド"
	@echo "  make lint       - Rustコードの静的解析"
	@echo "  make fmt        - Rustコードのフォーマット"
	@echo "  make check      - フォーマット・lint・テストを一括実行"
	@echo ""
	@echo "クリーンアップ:"
	@echo "  make clean      - ビルド成果物を削除"
	@echo "  make clean-all  - Docker含む全キャッシュを削除"
	@echo ""
	@echo "Docker:"
	@echo "  make docker-build - Dockerイメージをビルド"
	@echo "  make docker-shell - Dockerコンテナでシェルを起動"
	@echo ""
	@echo "リリース:"
	@echo "  make release        - リリースビルド"
	@echo "  make package        - 拡張機能をZIPにパッケージ"
	@echo "  make release-package- リリースビルド＋パッケージ"
	@echo "  make icons          - アイコン画像を生成"

# =============================================================================
# ビルド
# =============================================================================

# Docker経由でビルド（推奨）
build:
	docker-compose run --rm builder

# ローカル環境でビルド
build-local:
	./scripts/build.sh

# 開発モード（最適化なし、高速ビルド）
dev:
	@echo "開発モードでビルド中..."
	cd rust/popup-wasm && wasm-pack build --target web --dev --out-dir ../../extension/wasm/popup
	cd rust/content-wasm && wasm-pack build --target web --dev --out-dir ../../extension/wasm/content
	cd rust/worker-wasm && wasm-pack build --target web --dev --out-dir ../../extension/wasm/worker
	@echo "開発ビルド完了"

# ファイル監視（cargo-watchが必要）
watch:
	@echo "ファイル変更を監視中... (Ctrl+Cで終了)"
	cargo watch -w rust -s "make dev"

# =============================================================================
# テスト
# =============================================================================

# Docker経由でテスト（推奨）
test:
	docker-compose run --rm test

# ローカル環境でテスト
test-local:
	./scripts/test.sh

# E2Eテスト（Playwright）
e2e:
	npx playwright test

# E2Eテスト（UIモード）
e2e-ui:
	npx playwright test --ui

# =============================================================================
# コード品質
# =============================================================================

# Rustコードの静的解析
lint:
	cargo clippy --workspace --all-targets -- -D warnings

# Rustコードのフォーマット
fmt:
	cargo fmt --all

# フォーマットチェック（CIで使用）
fmt-check:
	cargo fmt --all -- --check

# 一括チェック（CI用）
check: fmt-check lint test-local
	@echo "全チェック完了"

# =============================================================================
# クリーンアップ
# =============================================================================

# ビルド成果物を削除
clean:
	cargo clean
	rm -rf extension/wasm/*/
	rm -rf target/

# Docker含む全キャッシュを削除
clean-all: clean
	docker-compose down -v --rmi local
	@echo "全キャッシュを削除しました"

# =============================================================================
# Docker
# =============================================================================

# Dockerイメージをビルド
docker-build:
	docker-compose build

# Dockerコンテナでシェルを起動（デバッグ用）
docker-shell:
	docker-compose run --rm builder bash

# =============================================================================
# リリース
# =============================================================================

# リリースビルド（最適化済み）
release: clean build
	@echo "リリースビルド完了"
	@echo "extension/ ディレクトリをChromeにロードしてください"

# 拡張機能をZIPにパッケージ（ビルドなし）
package:
	node scripts/package.js

# 完全なリリースパッケージ（クリーン＋ビルド＋パッケージ）
release-package: release package
	@echo "リリースパッケージ完了"

# アイコン生成
icons:
	node scripts/generate-icons.js
