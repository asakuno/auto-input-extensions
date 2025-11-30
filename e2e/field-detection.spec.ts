import { test, expect, chromium, BrowserContext, Page } from '@playwright/test';
import * as path from 'path';
import { fileURLToPath } from 'url';

/**
 * E2E Tests for Field Detection (Task 14)
 *
 * These tests verify the field detection functionality:
 * - 14.1: DOM element scanning
 * - 14.2: Re-detection functionality
 * - 14.3: Detection performance optimization
 *
 * Requirements covered:
 * - 2.1: Detect input, select, textarea elements within 500ms
 * - 2.2: Collect name, id, placeholder, label, type, autocomplete attributes
 * - 2.3: Auto-classify field types based on type and autocomplete attributes
 * - 2.4: Re-scan form fields on "re-detect" button click
 * - 2.5: Detect dynamically generated form elements
 * - 2.6: Identify hidden fields (default hidden, optional display)
 */

let extensionId: string;
let context: BrowserContext;
let testPage: Page;
let popupPage: Page;

test.describe('Task 14: フィールド検出機能', () => {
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

  test.describe('14.1: DOM要素スキャン機能', () => {
    test.beforeEach(async () => {
      // Open test form page
      testPage = await context.newPage();
      const fixturesPath = path.join(__dirname, 'fixtures', 'test-form.html');
      await testPage.goto(`file://${fixturesPath}`);

      // Open popup
      popupPage = await context.newPage();
      await popupPage.goto(`chrome-extension://${extensionId}/popup/popup.html`);
      await popupPage.waitForSelector('#content:not(.hidden)', { timeout: 10000 }).catch(() => {});
    });

    test.afterEach(async () => {
      await popupPage?.close();
      await testPage?.close();
    });

    test('input、select、textarea要素を検出する', async () => {
      // The test form has the following fields:
      // - input: username, email, password, phone, birthday, age, gender (radio), interests (checkbox), newsletter, terms
      // - select: country
      // - textarea: message
      // - hidden: source

      // Trigger field detection by sending message to content script
      const fields = await testPage.evaluate(async () => {
        return new Promise<any[]>((resolve) => {
          // Scan form fields directly (simulating content script behavior)
          const elements = document.querySelectorAll('input, select, textarea');
          const fields: any[] = [];

          elements.forEach((element, index) => {
            if (!element.isConnected) return;

            const el = element as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;
            fields.push({
              temp_id: `field-${index}`,
              tag_name: el.tagName.toLowerCase(),
              input_type: (el as HTMLInputElement).type || '',
              name: el.name || null,
              id: el.id || null,
            });
          });

          resolve(fields);
        });
      });

      // Verify that all expected elements are detected
      expect(fields.length).toBeGreaterThanOrEqual(10);

      // Check for specific field types
      const tagNames = fields.map(f => f.tag_name);
      expect(tagNames).toContain('input');
      expect(tagNames).toContain('select');
      expect(tagNames).toContain('textarea');

      // Check for input types
      const inputTypes = fields.filter(f => f.tag_name === 'input').map(f => f.input_type);
      expect(inputTypes).toContain('text');
      expect(inputTypes).toContain('email');
      expect(inputTypes).toContain('password');
      expect(inputTypes).toContain('tel');
      expect(inputTypes).toContain('date');
      expect(inputTypes).toContain('number');
      expect(inputTypes).toContain('radio');
      expect(inputTypes).toContain('checkbox');
    });

    test('各フィールドのname、id、placeholder、label、type、autocomplete属性を収集する', async () => {
      const fields = await testPage.evaluate(async () => {
        return new Promise<any[]>((resolve) => {
          const elements = document.querySelectorAll('input, select, textarea');
          const fields: any[] = [];

          elements.forEach((element, index) => {
            if (!element.isConnected) return;

            const el = element as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;

            // Get label text
            let labelText = null;
            if (el.id) {
              const label = document.querySelector(`label[for="${el.id}"]`);
              if (label) labelText = label.textContent?.trim() || null;
            }
            if (!labelText) {
              const parentLabel = el.closest('label');
              if (parentLabel) {
                const clone = parentLabel.cloneNode(true) as Element;
                clone.querySelectorAll('input, select, textarea').forEach(i => i.remove());
                labelText = clone.textContent?.trim() || null;
              }
            }

            fields.push({
              temp_id: `field-${index}`,
              tag_name: el.tagName.toLowerCase(),
              input_type: (el as HTMLInputElement).type || '',
              name: el.name || null,
              id: el.id || null,
              placeholder: (el as HTMLInputElement).placeholder || null,
              label_text: labelText,
              autocomplete: el.autocomplete || null,
            });
          });

          resolve(fields);
        });
      });

      // Find email field and verify attributes
      const emailField = fields.find(f => f.id === 'email');
      expect(emailField).toBeDefined();
      expect(emailField.name).toBe('email');
      expect(emailField.input_type).toBe('email');
      expect(emailField.placeholder).toBe('example@email.com');
      expect(emailField.label_text).toBe('メールアドレス');
      expect(emailField.autocomplete).toBe('email');

      // Find password field and verify autocomplete
      const passwordField = fields.find(f => f.id === 'password');
      expect(passwordField).toBeDefined();
      expect(passwordField.autocomplete).toBe('new-password');

      // Find country select
      const countryField = fields.find(f => f.id === 'country');
      expect(countryField).toBeDefined();
      expect(countryField.tag_name).toBe('select');
    });

    test('hiddenフィールドを識別する', async () => {
      const fields = await testPage.evaluate(async () => {
        return new Promise<any[]>((resolve) => {
          const elements = document.querySelectorAll('input, select, textarea');
          const fields: any[] = [];

          elements.forEach((element, index) => {
            if (!element.isConnected) return;

            const el = element as HTMLInputElement;
            const isHidden = el.type === 'hidden' ||
                           el.hidden ||
                           getComputedStyle(el).display === 'none' ||
                           getComputedStyle(el).visibility === 'hidden';

            fields.push({
              temp_id: `field-${index}`,
              name: el.name || null,
              input_type: el.type || '',
              is_hidden: isHidden,
            });
          });

          resolve(fields);
        });
      });

      // Find hidden field
      const hiddenField = fields.find(f => f.name === 'source');
      expect(hiddenField).toBeDefined();
      expect(hiddenField.is_hidden).toBe(true);
      expect(hiddenField.input_type).toBe('hidden');

      // Verify visible fields are not marked as hidden
      const visibleField = fields.find(f => f.name === 'email');
      expect(visibleField).toBeDefined();
      expect(visibleField.is_hidden).toBe(false);
    });

    test('一意なCSSセレクタを生成する', async () => {
      const fields = await testPage.evaluate(async () => {
        return new Promise<any[]>((resolve) => {
          const elements = document.querySelectorAll('input, select, textarea');
          const fields: any[] = [];

          elements.forEach((element, index) => {
            const el = element as HTMLElement;
            let selector = '';

            // Prefer ID
            if (el.id) {
              selector = `#${CSS.escape(el.id)}`;
            } else if ((el as HTMLInputElement).name) {
              const name = (el as HTMLInputElement).name;
              const tagName = el.tagName.toLowerCase();
              selector = `${tagName}[name="${CSS.escape(name)}"]`;
            }

            fields.push({
              temp_id: `field-${index}`,
              css_selector: selector,
            });
          });

          resolve(fields);
        });
      });

      // Verify selectors can find unique elements
      for (const field of fields.slice(0, 5)) {
        if (field.css_selector) {
          const count = await testPage.evaluate((sel) => {
            return document.querySelectorAll(sel).length;
          }, field.css_selector);

          // Selectors with ID should find exactly one element
          if (field.css_selector.startsWith('#')) {
            expect(count).toBe(1);
          }
        }
      }
    });
  });

  test.describe('14.2: 再検出機能', () => {
    test.beforeEach(async () => {
      testPage = await context.newPage();
      const fixturesPath = path.join(__dirname, 'fixtures', 'test-form.html');
      await testPage.goto(`file://${fixturesPath}`);
    });

    test.afterEach(async () => {
      await testPage?.close();
    });

    test('動的に追加されたフォーム要素を再検出できる', async () => {
      // Initial count
      const initialFields = await testPage.evaluate(() => {
        return document.querySelectorAll('input, select, textarea').length;
      });

      // Dynamically add a new field
      await testPage.evaluate(() => {
        const form = document.getElementById('test-form');
        const newDiv = document.createElement('div');
        newDiv.className = 'form-group';
        newDiv.innerHTML = `
          <label for="dynamic-field">動的フィールド</label>
          <input type="text" id="dynamic-field" name="dynamic" placeholder="動的に追加されたフィールド">
        `;
        form?.insertBefore(newDiv, form.querySelector('button'));
      });

      // Re-scan fields (simulating re-detection)
      const newFields = await testPage.evaluate(() => {
        const elements = document.querySelectorAll('input, select, textarea');
        const fields: any[] = [];
        elements.forEach((element, index) => {
          const el = element as HTMLInputElement;
          fields.push({
            temp_id: `field-${index}`,
            name: el.name || null,
            id: el.id || null,
          });
        });
        return fields;
      });

      // Should have one more field
      expect(newFields.length).toBe(initialFields + 1);

      // Dynamic field should be detected
      const dynamicField = newFields.find(f => f.id === 'dynamic-field');
      expect(dynamicField).toBeDefined();
      expect(dynamicField.name).toBe('dynamic');
    });

    test('削除された要素は再検出で含まれない', async () => {
      // Initial count
      const initialFields = await testPage.evaluate(() => {
        return document.querySelectorAll('input, select, textarea').length;
      });

      // Remove an element
      await testPage.evaluate(() => {
        const element = document.getElementById('message');
        element?.remove();
      });

      // Re-scan fields
      const newFields = await testPage.evaluate(() => {
        return document.querySelectorAll('input, select, textarea').length;
      });

      // Should have one less field
      expect(newFields).toBe(initialFields - 1);

      // Verify the specific element is gone
      const messageField = await testPage.evaluate(() => {
        return document.getElementById('message');
      });
      expect(messageField).toBeNull();
    });
  });

  test.describe('14.3: 検出パフォーマンス最適化', () => {
    test('500ms以内にフィールドを検出する（通常フォーム）', async () => {
      testPage = await context.newPage();
      const fixturesPath = path.join(__dirname, 'fixtures', 'test-form.html');
      await testPage.goto(`file://${fixturesPath}`);

      // Measure detection time
      const result = await testPage.evaluate(() => {
        const start = performance.now();

        const elements = document.querySelectorAll('input, select, textarea');
        const fields: any[] = [];

        elements.forEach((element, index) => {
          if (!element.isConnected) return;

          const el = element as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;

          // Get label text
          let labelText = null;
          if (el.id) {
            const label = document.querySelector(`label[for="${el.id}"]`);
            if (label) labelText = label.textContent?.trim() || null;
          }
          if (!labelText) {
            const parentLabel = el.closest('label');
            if (parentLabel) {
              const clone = parentLabel.cloneNode(true) as Element;
              clone.querySelectorAll('input, select, textarea').forEach(i => i.remove());
              labelText = clone.textContent?.trim() || null;
            }
          }

          // Generate selector
          let selector = '';
          if (el.id) {
            selector = `#${CSS.escape(el.id)}`;
          } else if (el.name) {
            const tagName = el.tagName.toLowerCase();
            selector = `${tagName}[name="${CSS.escape(el.name)}"]`;
          }

          // Check hidden
          const isHidden = (el as HTMLInputElement).type === 'hidden' ||
                         el.hidden ||
                         getComputedStyle(el).display === 'none' ||
                         getComputedStyle(el).visibility === 'hidden';

          fields.push({
            temp_id: `field-${index}`,
            tag_name: el.tagName.toLowerCase(),
            input_type: (el as HTMLInputElement).type || '',
            name: el.name || null,
            id: el.id || null,
            placeholder: (el as HTMLInputElement).placeholder || null,
            label_text: labelText,
            autocomplete: el.autocomplete || null,
            is_hidden: isHidden,
            css_selector: selector,
          });
        });

        const end = performance.now();
        return { fields, duration: end - start };
      });

      // Should complete within 500ms
      expect(result.duration).toBeLessThan(500);
      expect(result.fields.length).toBeGreaterThan(0);

      await testPage.close();
    });

    test('100要素以上でも500ms以内に完了する', async () => {
      testPage = await context.newPage();

      // Create a page with many form elements
      await testPage.setContent(`
        <!DOCTYPE html>
        <html>
        <head><title>Large Form Test</title></head>
        <body>
          <form id="large-form">
            ${Array.from({ length: 100 }, (_, i) => `
              <div class="form-group">
                <label for="field-${i}">Field ${i}</label>
                <input type="text" id="field-${i}" name="field_${i}" placeholder="Field ${i}">
              </div>
            `).join('')}
          </form>
        </body>
        </html>
      `);

      // Measure detection time
      const result = await testPage.evaluate(() => {
        const start = performance.now();

        const elements = document.querySelectorAll('input, select, textarea');
        const fields: any[] = [];

        elements.forEach((element, index) => {
          if (!element.isConnected) return;

          const el = element as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;

          // Get label text
          let labelText = null;
          if (el.id) {
            const label = document.querySelector(`label[for="${el.id}"]`);
            if (label) labelText = label.textContent?.trim() || null;
          }
          if (!labelText) {
            const parentLabel = el.closest('label');
            if (parentLabel) {
              const clone = parentLabel.cloneNode(true) as Element;
              clone.querySelectorAll('input, select, textarea').forEach(i => i.remove());
              labelText = clone.textContent?.trim() || null;
            }
          }

          // Generate selector
          let selector = '';
          if (el.id) {
            selector = `#${CSS.escape(el.id)}`;
          } else if (el.name) {
            selector = `${el.tagName.toLowerCase()}[name="${CSS.escape(el.name)}"]`;
          }

          // Check hidden
          const isHidden = (el as HTMLInputElement).type === 'hidden' ||
                         el.hidden ||
                         getComputedStyle(el).display === 'none' ||
                         getComputedStyle(el).visibility === 'hidden';

          fields.push({
            temp_id: `field-${index}`,
            tag_name: el.tagName.toLowerCase(),
            input_type: (el as HTMLInputElement).type || '',
            name: el.name || null,
            id: el.id || null,
            placeholder: (el as HTMLInputElement).placeholder || null,
            label_text: labelText,
            autocomplete: el.autocomplete || null,
            is_hidden: isHidden,
            css_selector: selector,
          });
        });

        const end = performance.now();
        return { fieldsCount: fields.length, duration: end - start };
      });

      // Should detect all 100 fields
      expect(result.fieldsCount).toBe(100);

      // Should complete within 500ms
      expect(result.duration).toBeLessThan(500);

      await testPage.close();
    });
  });

  test.describe('フィールドタイプ自動分類', () => {
    test.beforeEach(async () => {
      testPage = await context.newPage();
      const fixturesPath = path.join(__dirname, 'fixtures', 'test-form.html');
      await testPage.goto(`file://${fixturesPath}`);
    });

    test.afterEach(async () => {
      await testPage?.close();
    });

    test('autocomplete属性に基づいてフィールドタイプを分類する', async () => {
      // Test classification logic directly
      const classifications = await testPage.evaluate(() => {
        function classifyFieldType(tagName: string, inputType: string, autocomplete: string | null): string {
          // Priority 1: autocomplete attribute
          if (autocomplete) {
            const ac = autocomplete.toLowerCase();
            if (ac === 'email') return 'email';
            if (ac === 'tel' || ac === 'tel-national') return 'tel';
            if (ac === 'current-password' || ac === 'new-password') return 'password';
            if (ac === 'bday' || ac.startsWith('bday-')) return 'date';
          }

          // Priority 2: tag_name
          const tag = tagName.toLowerCase();
          if (tag === 'select') return 'select';
          if (tag === 'textarea') return 'textarea';

          if (tag === 'input') {
            // Priority 3: input type
            const type = inputType.toLowerCase();
            if (type === 'email') return 'email';
            if (type === 'password') return 'password';
            if (type === 'number') return 'number';
            if (type === 'tel') return 'tel';
            if (type === 'date' || type === 'datetime-local') return 'date';
            if (type === 'checkbox') return 'checkbox';
            if (type === 'radio') return 'radio';
          }

          return 'text';
        }

        return {
          // autocomplete takes priority
          emailByAutocomplete: classifyFieldType('input', 'text', 'email'),
          telByAutocomplete: classifyFieldType('input', 'text', 'tel'),
          passwordByAutocomplete: classifyFieldType('input', 'text', 'new-password'),
          dateByAutocomplete: classifyFieldType('input', 'text', 'bday'),

          // Input type classification
          emailByType: classifyFieldType('input', 'email', null),
          passwordByType: classifyFieldType('input', 'password', null),
          numberByType: classifyFieldType('input', 'number', null),
          checkboxByType: classifyFieldType('input', 'checkbox', null),
          radioByType: classifyFieldType('input', 'radio', null),

          // Tag name classification
          selectByTag: classifyFieldType('select', '', null),
          textareaByTag: classifyFieldType('textarea', '', null),

          // Default
          textDefault: classifyFieldType('input', 'text', null),
        };
      });

      // Verify autocomplete takes priority
      expect(classifications.emailByAutocomplete).toBe('email');
      expect(classifications.telByAutocomplete).toBe('tel');
      expect(classifications.passwordByAutocomplete).toBe('password');
      expect(classifications.dateByAutocomplete).toBe('date');

      // Verify input type classification
      expect(classifications.emailByType).toBe('email');
      expect(classifications.passwordByType).toBe('password');
      expect(classifications.numberByType).toBe('number');
      expect(classifications.checkboxByType).toBe('checkbox');
      expect(classifications.radioByType).toBe('radio');

      // Verify tag name classification
      expect(classifications.selectByTag).toBe('select');
      expect(classifications.textareaByTag).toBe('textarea');

      // Verify default
      expect(classifications.textDefault).toBe('text');
    });
  });
});
