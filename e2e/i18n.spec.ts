import { test, expect, chromium, BrowserContext, Page } from '@playwright/test';
import * as path from 'path';

/**
 * E2E Tests for Internationalization (Task 9)
 *
 * Tests multi-language support:
 * - Japanese as default language
 * - English language support
 * - Language switching
 * - UI text localization
 *
 * Requirements covered:
 * - 8.1: Support Japanese and English languages
 * - 8.2: Display UI in selected language
 * - 8.3: Localize all user-visible text
 */

let extensionId: string;
let context: BrowserContext;
let popupPage: Page;

test.describe('Task 9: 多言語対応', () => {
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

  test.describe('9.1: 言語設定', () => {
    test.beforeEach(async () => {
      popupPage = await context.newPage();
      await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});
    });

    test.afterEach(async () => {
      await popupPage?.close();
    });

    test('デフォルトで日本語が選択されている', async () => {
      // Open settings
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });

      // Check language select value
      const languageSelect = popupPage.locator('#settings-language');
      await expect(languageSelect).toHaveValue('ja');
    });

    test('言語設定が日本語と英語を含む', async () => {
      // Open settings
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });

      // Check language options
      const options = await popupPage.locator('#settings-language option').allTextContents();

      expect(options).toContain('日本語');
      expect(options).toContain('English');
    });

    test('言語設定を切り替えられる', async () => {
      // Open settings
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });

      // Change to English
      await popupPage.selectOption('#settings-language', 'en');

      // Verify change
      const languageSelect = popupPage.locator('#settings-language');
      await expect(languageSelect).toHaveValue('en');
    });
  });

  test.describe('9.2: UI翻訳', () => {
    test.beforeEach(async () => {
      popupPage = await context.newPage();
      await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});
    });

    test.afterEach(async () => {
      await popupPage?.close();
    });

    test('日本語UIテキストが正しく表示される', async () => {
      // Set Japanese
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });
      await popupPage.selectOption('#settings-language', 'ja');
      await popupPage.click('#settings-modal-close');

      // Reload to apply
      await popupPage.reload();
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

      // Check Japanese text
      await expect(popupPage.locator('#fill-btn')).toHaveText('入力実行');
      await expect(popupPage.locator('#mapping-btn')).toHaveText('マッピング設定');
      await expect(popupPage.locator('#new-dataset-btn')).toHaveText('新規作成');
    });

    test('英語UIテキストが正しく表示される', async () => {
      // Set English
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });
      await popupPage.selectOption('#settings-language', 'en');
      await popupPage.click('#settings-modal-close');

      // Reload to apply
      await popupPage.reload();
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

      // Check English text
      await expect(popupPage.locator('#fill-btn')).toHaveText('Fill Form');
      await expect(popupPage.locator('#mapping-btn')).toHaveText('Mapping');
      await expect(popupPage.locator('#new-dataset-btn')).toHaveText('New');
    });

    test('設定モーダルのテキストがローカライズされる', async () => {
      // Open settings
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });

      // In Japanese mode, check modal title
      const modalTitle = await popupPage.locator('#settings-modal .modal-title').textContent();
      expect(modalTitle).toBe('設定');
    });

    test('空状態メッセージがローカライズされる', async () => {
      // Clear datasets to show empty state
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

      await popupPage.reload();
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

      const emptyState = popupPage.locator('.empty-state');
      await expect(emptyState).toContainText('データセットがありません');
    });
  });

  test.describe('9.3: 言語設定の永続化', () => {
    test.beforeEach(async () => {
      popupPage = await context.newPage();
      await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});
    });

    test.afterEach(async () => {
      await popupPage?.close();
    });

    test('言語設定がストレージに保存される', async () => {
      // Change language
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });
      await popupPage.selectOption('#settings-language', 'en');
      await popupPage.click('#settings-modal-close');

      // Verify storage
      const savedLanguage = await popupPage.evaluate(async () => {
        return new Promise<string>((resolve) => {
          chrome.storage.local.get(['app_data'], (result) => {
            resolve(result.app_data?.settings?.language || 'ja');
          });
        });
      });

      expect(savedLanguage).toBe('en');
    });

    test('言語設定がリロード後も維持される', async () => {
      // Set English
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });
      await popupPage.selectOption('#settings-language', 'en');
      await popupPage.click('#settings-modal-close');

      // Reload
      await popupPage.reload();
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

      // Check language is still English
      await popupPage.click('#settings-btn');
      await popupPage.waitForSelector('#settings-modal:not(.hidden)', { timeout: 5000 });

      const languageSelect = popupPage.locator('#settings-language');
      await expect(languageSelect).toHaveValue('en');

      // Reset to Japanese for other tests
      await popupPage.selectOption('#settings-language', 'ja');
    });
  });
});
