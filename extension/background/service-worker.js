/**
 * Service Worker JavaScript Bridge
 *
 * This module provides the background service worker for the Chrome extension,
 * handling storage operations, message routing, and keyboard shortcuts.
 */

// WASM module reference
let wasmModule = null;
let isInitialized = false;

// In-memory cache for app data
let appData = null;

/**
 * Initialize the WASM module
 */
async function initWasm() {
  if (isInitialized) return true;

  try {
    const wasm = await import('./wasm/worker_wasm.js');
    await wasm.default();
    wasmModule = wasm;
    isInitialized = true;
    console.log('[QA Form Filler] Service Worker WASM initialized');
    return true;
  } catch (error) {
    console.error('[QA Form Filler] Failed to initialize WASM:', error);
    return false;
  }
}

/**
 * Load data from storage
 */
async function loadStorage() {
  return new Promise((resolve) => {
    chrome.storage.local.get(['app_data', 'settings', 'version'], (result) => {
      resolve(result);
    });
  });
}

/**
 * Save data to storage
 */
async function saveStorage(data) {
  return new Promise((resolve, reject) => {
    chrome.storage.local.set(data, () => {
      if (chrome.runtime.lastError) {
        reject(new Error(chrome.runtime.lastError.message));
      } else {
        resolve();
      }
    });
  });
}

/**
 * Get or initialize app data
 */
async function getAppData() {
  if (appData) return appData;

  const stored = await loadStorage();

  if (stored.app_data) {
    appData = stored.app_data;
  } else {
    // Initialize with default data
    appData = {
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
        onboarding_completed: false
      },
      sequence_states: {}
    };
    await saveStorage({ app_data: appData, version: '1.0' });
  }

  return appData;
}

/**
 * Save app data
 */
async function saveAppData() {
  if (!appData) return;
  await saveStorage({ app_data: appData, version: appData.version });
}

/**
 * Handle messages from popup and content scripts
 */
async function handleMessage(message, sender) {
  await initWasm();
  const data = await getAppData();

  switch (message.action) {
    case 'get_datasets':
      return { datasets: data.datasets };

    case 'get_dataset':
      const dataset = data.datasets.find(d => d.id === message.datasetId);
      return { dataset };

    case 'save_dataset':
      const existingIndex = data.datasets.findIndex(d => d.id === message.dataset.id);
      if (existingIndex >= 0) {
        data.datasets[existingIndex] = message.dataset;
      } else {
        data.datasets.push(message.dataset);
      }
      await saveAppData();
      return { success: true };

    case 'delete_dataset':
      data.datasets = data.datasets.filter(d => d.id !== message.datasetId);
      await saveAppData();
      return { success: true };

    case 'get_mappings':
      const mappings = data.site_mappings.filter(m =>
        matchUrlPattern(sender.tab?.url || '', m.url_pattern)
      );
      return { mappings };

    case 'save_mapping':
      const existingMappingIndex = data.site_mappings.findIndex(m => m.id === message.mapping.id);
      if (existingMappingIndex >= 0) {
        data.site_mappings[existingMappingIndex] = message.mapping;
      } else {
        data.site_mappings.push(message.mapping);
      }
      await saveAppData();
      return { success: true };

    case 'detect_fields':
      // Forward to content script
      if (sender.tab?.id) {
        try {
          const response = await chrome.tabs.sendMessage(sender.tab.id, { action: 'scan_fields' });
          return response;
        } catch (error) {
          // Content script might not be injected
          return { fields: [], error: 'Content script not available' };
        }
      }
      return { fields: [] };

    case 'fill_form':
      if (!sender.tab?.id) {
        return { success: false, error: 'No active tab' };
      }

      // Get dataset and mapping
      const fillDataset = data.datasets.find(d => d.id === message.datasetId);
      if (!fillDataset) {
        return { success: false, error: 'Dataset not found' };
      }

      // Build fill instructions
      // TODO: Use WASM for this processing
      const instructions = fillDataset.fields.map(field => ({
        selector: `[name="${field.label}"], #${field.label}`,
        action: getActionForFieldType(field.field_type),
        value: field.value.type === 'static' ? field.value.value : generateDynamicValue(field.value.rule),
        delay_ms: data.settings.default_delay_ms
      }));

      try {
        const result = await chrome.tabs.sendMessage(sender.tab.id, {
          action: 'fill_form',
          instructions,
          delayMs: data.settings.default_delay_ms
        });
        return { success: true, ...result };
      } catch (error) {
        return { success: false, error: error.message };
      }

    case 'get_settings':
      return { settings: data.settings };

    case 'save_settings':
      data.settings = { ...data.settings, ...message.settings };
      await saveAppData();
      return { success: true };

    case 'get_history':
      return { history: data.history.slice(0, message.limit || 100) };

    case 'add_history':
      data.history.unshift(message.entry);
      // Enforce max count
      if (data.history.length > data.settings.history_max_count) {
        data.history = data.history.slice(0, data.settings.history_max_count);
      }
      await saveAppData();
      return { success: true };

    case 'clear_history':
      data.history = [];
      await saveAppData();
      return { success: true };

    default:
      return { error: `Unknown action: ${message.action}` };
  }
}

/**
 * Match URL against pattern
 */
function matchUrlPattern(url, pattern) {
  if (!url || !pattern) return false;

  // Exact match
  if (url === pattern) return true;

  // Wildcard pattern
  const regex = new RegExp(
    '^' + pattern.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
      .replace(/\\\*/g, '.*') + '$'
  );

  return regex.test(url);
}

/**
 * Get fill action based on field type
 */
function getActionForFieldType(fieldType) {
  switch (fieldType) {
    case 'checkbox':
      return 'set_checked';
    case 'select':
      return 'select_option';
    case 'radio':
      return 'click_radio';
    default:
      return 'set_value';
  }
}

/**
 * Generate a dynamic value (placeholder implementation)
 */
function generateDynamicValue(rule) {
  // TODO: Use WASM for proper implementation
  switch (rule.type) {
    case 'uuid':
      return crypto.randomUUID();
    case 'timestamp':
      return new Date().toISOString();
    case 'random_number':
      return String(Math.floor(Math.random() * (rule.max - rule.min + 1)) + rule.min);
    case 'sequence':
      return `${rule.prefix}${rule.current}${rule.suffix}`;
    default:
      return '';
  }
}

/**
 * Handle keyboard shortcuts
 */
chrome.commands.onCommand.addListener(async (command) => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });

  if (!tab?.id) return;

  switch (command) {
    case 'fill_form':
      // Quick fill with last used dataset
      const data = await getAppData();
      if (data.datasets.length > 0) {
        // TODO: Remember last used dataset
        const lastDataset = data.datasets[0];
        await handleMessage({ action: 'fill_form', datasetId: lastDataset.id }, { tab });
      }
      break;

    case 'open_mapping':
      // Open popup
      await chrome.action.openPopup();
      break;
  }
});

/**
 * Handle extension installation/update
 */
chrome.runtime.onInstalled.addListener(async (details) => {
  if (details.reason === 'install') {
    console.log('[QA Form Filler] Extension installed');

    // Initialize with default data and preset templates
    const data = await getAppData();

    // Add preset templates
    data.templates = [
      {
        id: crypto.randomUUID(),
        name: 'ユーザー登録フォーム',
        description: '一般的なユーザー登録フォーム用のテストデータ',
        is_template: true,
        tags: ['登録', '基本'],
        fields: [
          {
            id: crypto.randomUUID(),
            label: 'メールアドレス',
            field_type: 'email',
            value: { type: 'dynamic', rule: { type: 'sequence', prefix: 'test+', suffix: '@example.com', start: 1, increment: 1, current: 1 } }
          },
          {
            id: crypto.randomUUID(),
            label: 'パスワード',
            field_type: 'password',
            value: { type: 'static', value: 'Test1234!' }
          }
        ],
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString()
      },
      {
        id: crypto.randomUUID(),
        name: 'ログインフォーム',
        description: 'シンプルなログインフォーム用',
        is_template: true,
        tags: ['ログイン', '基本'],
        fields: [
          {
            id: crypto.randomUUID(),
            label: 'メールアドレス',
            field_type: 'email',
            value: { type: 'static', value: 'test@example.com' }
          },
          {
            id: crypto.randomUUID(),
            label: 'パスワード',
            field_type: 'password',
            value: { type: 'static', value: 'password123' }
          }
        ],
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString()
      }
    ];

    await saveAppData();
  } else if (details.reason === 'update') {
    console.log('[QA Form Filler] Extension updated');
    // TODO: Run migrations if needed
  }
});

/**
 * Message listener
 */
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  handleMessage(message, sender).then(sendResponse);
  return true; // Keep channel open for async response
});

// Initialize WASM on service worker start
initWasm().catch(console.error);

console.log('[QA Form Filler] Service Worker loaded');
