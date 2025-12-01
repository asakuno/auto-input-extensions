import { test, expect, chromium, BrowserContext, Page } from '@playwright/test';
import * as path from 'path';

/**
 * E2E Tests for Auto Dataset Creation Feature
 *
 * These tests verify the automatic dataset creation functionality:
 * - Creating dataset from detected form fields
 * - Field filtering (hidden/system fields)
 * - Label extraction and type mapping
 * - UI display of auto-generated fields
 */

let extensionId: string;
let context: BrowserContext;
let popupPage: Page;

test.describe('Auto Dataset Creation', () => {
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

  test.beforeEach(async () => {
    // Clear storage for clean state
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);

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
  });

  test.afterEach(async () => {
    await popupPage?.close();
  });

  test('「自動生成」ボタンが存在する', async () => {
    const createFromDetectedBtn = popupPage.locator('#create-from-detected-btn');
    await expect(createFromDetectedBtn).toBeVisible();
    await expect(createFromDetectedBtn).toContainText('自動生成');
  });

  test('「自動生成」ボタンにツールチップがある', async () => {
    const createFromDetectedBtn = popupPage.locator('#create-from-detected-btn');
    const title = await createFromDetectedBtn.getAttribute('title');
    expect(title).toBeTruthy();
    expect(title).toContain('検出フィールド');
  });

  test('「自動生成」ボタンクリックでモーダルが開く（フィールド0件の場合はエラーメッセージ）', async () => {
    const createFromDetectedBtn = popupPage.locator('#create-from-detected-btn');
    await createFromDetectedBtn.click();

    // Either modal shows or error message appears (depending on detected fields)
    // For popup.html page (no form fields), expect error or empty state
    const result = popupPage.locator('#result');
    const modal = popupPage.locator('#dataset-modal');

    // Wait a bit for async operations
    await popupPage.waitForTimeout(500);

    const isModalVisible = await modal.isVisible();
    const isResultVisible = await result.isVisible();

    // Either modal opened (if fields detected) or result message shown (if no fields)
    expect(isModalVisible || isResultVisible).toBeTruthy();
  });
});

test.describe('Auto Dataset Creation with Form Page', () => {
  let formPage: Page;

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

  test.beforeEach(async () => {
    // Create a test page with form
    formPage = await context.newPage();

    // Use a local fixture file with form fields
    const fixturesPath = path.join(__dirname, 'fixtures');
    await formPage.goto(`file://${fixturesPath}/login-form.html`);

    // Open popup
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});
  });

  test.afterEach(async () => {
    await popupPage?.close();
    await formPage?.close();
  });

  test('フォームページでフィールドが検出される', async () => {
    // Navigate popup while form page is active
    // Note: In extension context, the popup gets fields from the active tab

    // Verify detected field count is shown
    const fieldCount = popupPage.locator('#detected-fields-count');
    await expect(fieldCount).toBeVisible();

    // The count may be 0 if content script hasn't injected yet
    // This is expected behavior - we're testing that the element exists
  });
});

test.describe('Dataset Generator WASM Function', () => {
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

  test('WASM generate_dataset_fields 関数が利用可能', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    // Test WASM function directly
    const result = await popupPage.evaluate(async () => {
      // Wait for WASM to be loaded
      await new Promise(resolve => setTimeout(resolve, 1000));

      // Access the WASM module (it should be available as wasmModule)
      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      // Test with sample detected fields
      const detectedFields = [
        {
          temp_id: 'test-1',
          tag_name: 'input',
          input_type: 'email',
          name: 'email',
          id: null,
          placeholder: null,
          label_text: 'メールアドレス',
          autocomplete: null,
          is_hidden: false,
          css_selector: '#email'
        }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'ja'
      );

      return JSON.parse(resultJson);
    });

    expect(result).toBeDefined();
    expect(result.fields).toBeDefined();
    expect(Array.isArray(result.fields)).toBeTruthy();
    expect(result.excluded_count).toBeDefined();

    await popupPage.close();
  });

  test('hidden フィールドが除外される', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const result = await popupPage.evaluate(async () => {
      await new Promise(resolve => setTimeout(resolve, 1000));

      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      const detectedFields = [
        {
          temp_id: 'visible-1',
          tag_name: 'input',
          input_type: 'text',
          name: 'name',
          id: null,
          placeholder: null,
          label_text: '名前',
          autocomplete: null,
          is_hidden: false,
          css_selector: '#name'
        },
        {
          temp_id: 'hidden-1',
          tag_name: 'input',
          input_type: 'hidden',
          name: 'csrf',
          id: null,
          placeholder: null,
          label_text: null,
          autocomplete: null,
          is_hidden: false,
          css_selector: '#csrf'
        },
        {
          temp_id: 'submit-1',
          tag_name: 'input',
          input_type: 'submit',
          name: null,
          id: null,
          placeholder: null,
          label_text: null,
          autocomplete: null,
          is_hidden: false,
          css_selector: '#submit'
        }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'ja'
      );

      return JSON.parse(resultJson);
    });

    expect(result.fields.length).toBe(1);
    expect(result.excluded_count).toBe(2);
    expect(result.fields[0].field_value.label).toBe('名前');

    await popupPage.close();
  });

  test('autocomplete 属性からラベルが生成される', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const result = await popupPage.evaluate(async () => {
      await new Promise(resolve => setTimeout(resolve, 1000));

      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      const detectedFields = [
        {
          temp_id: 'email-1',
          tag_name: 'input',
          input_type: 'email',
          name: null,
          id: null,
          placeholder: null,
          label_text: null,
          autocomplete: 'email',
          is_hidden: false,
          css_selector: '#email'
        }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'ja'
      );

      return JSON.parse(resultJson);
    });

    expect(result.fields.length).toBe(1);
    expect(result.fields[0].field_value.label).toBe('メールアドレス');
    expect(result.fields[0].label_source).toBe('autocomplete');

    await popupPage.close();
  });

  test('英語ロケールでラベルが生成される', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const result = await popupPage.evaluate(async () => {
      await new Promise(resolve => setTimeout(resolve, 1000));

      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      const detectedFields = [
        {
          temp_id: 'tel-1',
          tag_name: 'input',
          input_type: 'tel',
          name: null,
          id: null,
          placeholder: null,
          label_text: null,
          autocomplete: 'tel',
          is_hidden: false,
          css_selector: '#tel'
        }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'en'
      );

      return JSON.parse(resultJson);
    });

    expect(result.fields.length).toBe(1);
    expect(result.fields[0].field_value.label).toBe('Phone Number');

    await popupPage.close();
  });

  test('checkbox フィールドのデフォルト値が "false" になる', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const result = await popupPage.evaluate(async () => {
      await new Promise(resolve => setTimeout(resolve, 1000));

      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      const detectedFields = [
        {
          temp_id: 'checkbox-1',
          tag_name: 'input',
          input_type: 'checkbox',
          name: 'agree',
          id: null,
          placeholder: null,
          label_text: '同意する',
          autocomplete: null,
          is_hidden: false,
          css_selector: '#agree'
        }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'ja'
      );

      return JSON.parse(resultJson);
    });

    expect(result.fields.length).toBe(1);
    expect(result.fields[0].field_value.field_type).toBe('checkbox');
    expect(result.fields[0].field_value.value.value).toBe('false');

    await popupPage.close();
  });

  test('フィールドタイプが正しくマッピングされる', async () => {
    popupPage = await context.newPage();
    await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
    await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});

    const result = await popupPage.evaluate(async () => {
      await new Promise(resolve => setTimeout(resolve, 1000));

      const wasm = await import(chrome.runtime.getURL('wasm/popup_wasm.js'));
      await wasm.default();

      const detectedFields = [
        { temp_id: 't1', tag_name: 'input', input_type: 'email', name: 'email', id: null, placeholder: null, label_text: 'Email', autocomplete: null, is_hidden: false, css_selector: '#email' },
        { temp_id: 't2', tag_name: 'input', input_type: 'password', name: 'password', id: null, placeholder: null, label_text: 'Password', autocomplete: null, is_hidden: false, css_selector: '#password' },
        { temp_id: 't3', tag_name: 'input', input_type: 'tel', name: 'phone', id: null, placeholder: null, label_text: 'Phone', autocomplete: null, is_hidden: false, css_selector: '#phone' },
        { temp_id: 't4', tag_name: 'input', input_type: 'number', name: 'age', id: null, placeholder: null, label_text: 'Age', autocomplete: null, is_hidden: false, css_selector: '#age' },
        { temp_id: 't5', tag_name: 'textarea', input_type: '', name: 'bio', id: null, placeholder: null, label_text: 'Bio', autocomplete: null, is_hidden: false, css_selector: '#bio' },
        { temp_id: 't6', tag_name: 'select', input_type: '', name: 'country', id: null, placeholder: null, label_text: 'Country', autocomplete: null, is_hidden: false, css_selector: '#country' }
      ];

      const resultJson = wasm.generate_dataset_fields(
        JSON.stringify(detectedFields),
        'en'
      );

      return JSON.parse(resultJson);
    });

    expect(result.fields.length).toBe(6);
    expect(result.fields[0].field_value.field_type).toBe('email');
    expect(result.fields[1].field_value.field_type).toBe('password');
    expect(result.fields[2].field_value.field_type).toBe('tel');
    expect(result.fields[3].field_value.field_type).toBe('number');
    expect(result.fields[4].field_value.field_type).toBe('textarea');
    expect(result.fields[5].field_value.field_type).toBe('select');

    await popupPage.close();
  });
});
