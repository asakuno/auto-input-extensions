# QA Form Filler - リリースチェックリスト

## バージョン: 1.0.0

リリース前に以下の項目をすべて確認してください。

---

## 1. ビルド確認

- [ ] `make build` または `./scripts/build.sh` が正常に完了する
- [ ] WASMファイルが生成されている
  - [ ] `extension/wasm/popup_wasm.js`
  - [ ] `extension/wasm/popup_wasm_bg.wasm`
  - [ ] `extension/wasm/content_wasm.js`
  - [ ] `extension/wasm/content_wasm_bg.wasm`
  - [ ] `extension/wasm/worker_wasm.js`
  - [ ] `extension/wasm/worker_wasm_bg.wasm`
- [ ] WASMファイルサイズが適切である（popup/worker: 500KB以下目標）

## 2. 必須ファイル確認

- [ ] `manifest.json` が正しい形式である
- [ ] バージョン番号が正しい（1.0.0）
- [ ] アイコンファイルが存在する
  - [ ] `icons/icon16.png`
  - [ ] `icons/icon32.png`
  - [ ] `icons/icon48.png`
  - [ ] `icons/icon128.png`
- [ ] 多言語ファイルが存在する
  - [ ] `_locales/ja/messages.json`
  - [ ] `_locales/en/messages.json`

## 3. 機能テスト

### 基本機能
- [ ] Popup画面が正常に表示される
- [ ] データセットの作成・編集・削除が動作する
- [ ] フィールドの追加・編集・削除が動作する
- [ ] データセットの複製が動作する

### フィールド検出
- [ ] フォームフィールドが正しく検出される
- [ ] 再検出ボタンが動作する
- [ ] hidden フィールドの表示/非表示が切り替わる

### マッピング
- [ ] マッピング画面が表示される
- [ ] フィールドの紐付けが保存される
- [ ] 自動マッピング候補が表示される

### 入力実行
- [ ] 一括入力が正常に動作する
- [ ] 動的値（シーケンス、ランダム等）が生成される
- [ ] 入力結果が正しく表示される

### インポート/エクスポート
- [ ] JSONエクスポートが動作する
- [ ] JSONインポートが動作する
- [ ] CSVエクスポートが動作する
- [ ] CSVインポートが動作する

### 設定
- [ ] 言語切り替えが動作する（日本語/英語）
- [ ] 暗号化設定が動作する
- [ ] マスターパスワード設定が動作する

### キーボードショートカット
- [ ] Ctrl+Shift+F で一括入力が動作する
- [ ] Ctrl+Shift+M でマッピング画面が開く

## 4. E2Eテスト

- [ ] `make e2e` または `npx playwright test` が全パスする
- [ ] 主要シナリオがテストされている

## 5. パフォーマンス確認

- [ ] Popup起動が200ms以内
- [ ] フィールド検出が500ms以内
- [ ] 100フィールド入力が1秒以内（遅延無効時）

## 6. セキュリティ確認

- [ ] パスワードフィールドがマスク表示される
- [ ] 暗号化有効時にデータが暗号化される
- [ ] ロックアウト機能が動作する（3回失敗で5分）

## 7. ドキュメント

- [ ] README.md が更新されている
- [ ] CHANGELOG.md が作成されている
- [ ] プライバシーポリシーが作成されている
- [ ] Chrome Web Store説明文が準備されている

## 8. パッケージ作成

- [ ] `npm run package` または `make package` が正常に完了する
- [ ] `dist/qa-form-filler-v1.0.0.zip` が生成される
- [ ] ZIPファイルに不要なファイルが含まれていない

## 9. 最終確認

- [ ] Chrome拡張機能としてZIPをインストールできる
- [ ] 全機能がZIPからのインストールでも動作する
- [ ] エラーがコンソールに出力されない

---

## Chrome Web Store 公開手順

1. [Chrome Web Store Developer Dashboard](https://chrome.google.com/webstore/devconsole) にアクセス
2. 「New Item」をクリック
3. `dist/qa-form-filler-v1.0.0.zip` をアップロード
4. Store Listing を入力
   - 説明文: `docs/store/description_ja.md` / `description_en.md` を参照
   - スクリーンショット: 5枚推奨
   - プロモーション画像: `docs/store/promotional_assets.md` を参照
5. プライバシーポリシーURLを設定
6. 「Submit for Review」をクリック

---

## 既知の問題

<!-- 既知の問題があればここに記載 -->

- content_wasm のファイルサイズが1.1MBと大きい（chrono/rand/regex依存による）
  - 将来的に機能分割を検討

---

*チェック実施日: ____年__月__日*
*チェック実施者: ________________*
