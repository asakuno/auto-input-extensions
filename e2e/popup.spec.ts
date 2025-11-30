import { test, expect, chromium, BrowserContext, Page } from '@playwright/test';
import * as path from 'path';

/**
 * E2E Tests for Popup UI (Task 13)
 *
 * These tests verify the Popup UI functionality including:
 * - 13.1: Main screen (dataset list, URL display, field count, dataset selection)
 * - 13.4: Fill execution UI (button states, progress, results)
 */

// Extension ID will be dynamically determined
let extensionId: string;
let context: BrowserContext;
let popupPage: Page;

test.describe('Task 13.1: メイン画面', () => {
  test.beforeAll(async () => {
    // Launch browser with extension loaded
    const pathToExtension = path.join(__dirname, '..', 'extension');
    context = await chromium.launchPersistentContext('', {
      headless: false, // Extensions require non-headless mode
      args: [
        `--disable-extensions-except=${pathToExtension}`,
        `--load-extension=${pathToExtension}`,
      ],
    });

    // Wait for service worker to be ready
    let [background] = context.serviceWorkers();
    if (!background) {
      background = await context.waitForEvent('serviceworker');
    }

    // Get extension ID from service worker URL
    extensionId = background.url().split('/')[2];
  });

  test.afterAll(async () => {
    await context?.close();
  });

  test.beforeEach(async () => {
    // Open the popup page directly
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    // Wait for content to be visible (WASM loaded)
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {
      // Content might already be visible or still loading
    });
  });

  test.afterEach(async () => {
    await popupPage?.close();
  });

  test('ヘッダーにタイトルが表示される', async () => {
    const title = await popupPage.locator('.title').textContent();
    expect(title).toBe('QA Form Filler');
  });

  test('設定ボタンが存在する', async () => {
    const settingsBtn = popupPage.locator('#settings-btn');
    await expect(settingsBtn).toBeVisible();
  });

  test('現在のページURL表示エリアが存在する', async () => {
    const urlElement = popupPage.locator('#current-url');
    await expect(urlElement).toBeVisible();
  });

  test('検出フィールド数が表示される', async () => {
    const fieldCount = popupPage.locator('#detected-fields-count');
    await expect(fieldCount).toBeVisible();
  });

  test('再検出ボタンが存在する', async () => {
    const rescanBtn = popupPage.locator('#rescan-btn');
    await expect(rescanBtn).toBeVisible();
    await expect(rescanBtn).toHaveText('再検出');
  });

  test('データセットセクションが存在する', async () => {
    const sectionHeader = popupPage.locator('.section-header h2');
    await expect(sectionHeader.first()).toHaveText('データセット');
  });

  test('新規作成ボタンが存在する', async () => {
    const newBtn = popupPage.locator('#new-dataset-btn');
    await expect(newBtn).toBeVisible();
    await expect(newBtn).toHaveText('新規作成');
  });

  test('データセット一覧エリアが存在する', async () => {
    const datasetList = popupPage.locator('#dataset-list');
    await expect(datasetList).toBeVisible();
  });

  test('データセットがない場合、空状態メッセージが表示される', async () => {
    // Clear any existing datasets first via storage
    await popupPage.evaluate(async () => {
      return new Promise<void>((resolve) => {
        chrome.storage.local.set({
          app_data: {
            version: '1.0',
            datasets: [],
            site_mappings: [],
            templates: [],
            history: [],
            settings: {
              encryption_enabled: false,
              auto_detect_fields: true,
              default_delay_ms: 0,
              language: 'ja',
              history_max_count: 100,
              show_hidden_fields: false,
              onboarding_completed: true
            },
            sequence_states: {}
          }
        }, () => {
          resolve();
        });
      });
    });

    // Reload to reflect changes
    await popupPage.reload();
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const emptyState = popupPage.locator('.empty-state');
    await expect(emptyState).toBeVisible();
    await expect(emptyState).toContainText('データセットがありません');
  });

  test('データセットがある場合、一覧に表示される', async () => {
    // Add test dataset via storage
    await popupPage.evaluate(async () => {
      return new Promise<void>((resolve) => {
        chrome.storage.local.set({
          app_data: {
            version: '1.0',
            datasets: [
              {
                id: 'test-dataset-1',
                name: 'テストデータセット',
                description: 'テスト用',
                fields: [
                  { id: 'field-1', label: 'メール', field_type: 'email', value: { type: 'static', value: 'test@example.com' } }
                ],
                tags: ['テスト'],
                is_template: false,
                created_at: new Date().toISOString(),
                updated_at: new Date().toISOString()
              }
            ],
            site_mappings: [],
            templates: [],
            history: [],
            settings: {
              encryption_enabled: false,
              auto_detect_fields: true,
              default_delay_ms: 0,
              language: 'ja',
              history_max_count: 100,
              show_hidden_fields: false,
              onboarding_completed: true
            },
            sequence_states: {}
          }
        }, () => {
          resolve();
        });
      });
    });

    // Reload to reflect changes
    await popupPage.reload();
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const datasetItem = popupPage.locator('.dataset-item');
    await expect(datasetItem).toBeVisible();

    const datasetName = popupPage.locator('.dataset-item-name');
    await expect(datasetName).toHaveText('テストデータセット');
  });

  test('データセットのフィールド数とタグが表示される', async () => {
    // Add test dataset with tags
    await popupPage.evaluate(async () => {
      return new Promise<void>((resolve) => {
        chrome.storage.local.set({
          app_data: {
            version: '1.0',
            datasets: [
              {
                id: 'test-dataset-2',
                name: 'タグ付きデータセット',
                description: 'テスト用',
                fields: [
                  { id: 'field-1', label: 'メール', field_type: 'email', value: { type: 'static', value: 'test@example.com' } },
                  { id: 'field-2', label: 'パスワード', field_type: 'password', value: { type: 'static', value: 'password123' } }
                ],
                tags: ['登録', 'テスト'],
                is_template: false,
                created_at: new Date().toISOString(),
                updated_at: new Date().toISOString()
              }
            ],
            site_mappings: [],
            templates: [],
            history: [],
            settings: {
              encryption_enabled: false,
              auto_detect_fields: true,
              default_delay_ms: 0,
              language: 'ja',
              history_max_count: 100,
              show_hidden_fields: false,
              onboarding_completed: true
            },
            sequence_states: {}
          }
        }, () => {
          resolve();
        });
      });
    });

    await popupPage.reload();
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    // Check field count in meta
    const meta = popupPage.locator('.dataset-item-meta');
    await expect(meta).toContainText('2件のフィールド');

    // Check tags
    const tags = popupPage.locator('.tag');
    await expect(tags).toHaveCount(2);
  });

  test('データセットをクリックすると選択状態になる', async () => {
    // Add test dataset
    await popupPage.evaluate(async () => {
      return new Promise<void>((resolve) => {
        chrome.storage.local.set({
          app_data: {
            version: '1.0',
            datasets: [
              {
                id: 'test-dataset-3',
                name: '選択テスト',
                description: 'テスト用',
                fields: [],
                tags: [],
                is_template: false,
                created_at: new Date().toISOString(),
                updated_at: new Date().toISOString()
              }
            ],
            site_mappings: [],
            templates: [],
            history: [],
            settings: {
              encryption_enabled: false,
              auto_detect_fields: true,
              default_delay_ms: 0,
              language: 'ja',
              history_max_count: 100,
              show_hidden_fields: false,
              onboarding_completed: true
            },
            sequence_states: {}
          }
        }, () => {
          resolve();
        });
      });
    });

    await popupPage.reload();
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const datasetItem = popupPage.locator('.dataset-item');

    // Initially not selected
    await expect(datasetItem).not.toHaveClass(/selected/);

    // Click to select
    await datasetItem.click();

    // Should now be selected
    await expect(datasetItem).toHaveClass(/selected/);
  });

  test('データセット選択前は入力実行ボタンが無効', async () => {
    const fillBtn = popupPage.locator('#fill-btn');
    await expect(fillBtn).toBeDisabled();
  });

  test('データセット選択後は入力実行ボタンが有効になる', async () => {
    // Add test dataset
    await popupPage.evaluate(async () => {
      return new Promise<void>((resolve) => {
        chrome.storage.local.set({
          app_data: {
            version: '1.0',
            datasets: [
              {
                id: 'test-dataset-4',
                name: 'ボタン有効化テスト',
                description: 'テスト用',
                fields: [],
                tags: [],
                is_template: false,
                created_at: new Date().toISOString(),
                updated_at: new Date().toISOString()
              }
            ],
            site_mappings: [],
            templates: [],
            history: [],
            settings: {
              encryption_enabled: false,
              auto_detect_fields: true,
              default_delay_ms: 0,
              language: 'ja',
              history_max_count: 100,
              show_hidden_fields: false,
              onboarding_completed: true
            },
            sequence_states: {}
          }
        }, () => {
          resolve();
        });
      });
    });

    await popupPage.reload();
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const fillBtn = popupPage.locator('#fill-btn');
    const mappingBtn = popupPage.locator('#mapping-btn');

    // Initially disabled
    await expect(fillBtn).toBeDisabled();
    await expect(mappingBtn).toBeDisabled();

    // Click dataset to select
    await popupPage.locator('.dataset-item').click();

    // Should be enabled now
    await expect(fillBtn).toBeEnabled();
    await expect(mappingBtn).toBeEnabled();
  });

  test('進捗表示エリアは初期状態で非表示', async () => {
    const progress = popupPage.locator('#progress');
    await expect(progress).toHaveClass(/hidden/);
  });

  test('結果表示エリアは初期状態で非表示', async () => {
    const result = popupPage.locator('#result');
    await expect(result).toHaveClass(/hidden/);
  });

  test('バージョン番号がフッターに表示される', async () => {
    const version = popupPage.locator('#version');
    await expect(version).toBeVisible();
    // Version format: v1.x.x
    await expect(version).toContainText('v');
  });
});

test.describe('Task 13.4: 入力実行UI', () => {
  test.beforeAll(async () => {
    const pathToExtension = path.join(__dirname, '..', 'extension');
    context = await chromium.launchPersistentContext('', {
      headless: false,
      args: [
        `--disable-extensions-except=${pathToExtension}`,
        `--load-extension=${pathToExtension}`,
      ],
    });

    let [background] = context.serviceWorkers();
    if (!background) {
      background = await context.waitForEvent('serviceworker');
    }

    extensionId = background.url().split('/')[2];
  });

  test.afterAll(async () => {
    await context?.close();
  });

  test('入力実行ボタンのラベルが正しい', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const fillBtn = popupPage.locator('#fill-btn');
    await expect(fillBtn).toHaveText('入力実行');
    await popupPage.close();
  });

  test('マッピング設定ボタンのラベルが正しい', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const mappingBtn = popupPage.locator('#mapping-btn');
    await expect(mappingBtn).toHaveText('マッピング設定');
    await popupPage.close();
  });
});
