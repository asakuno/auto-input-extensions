/**
 * Service Worker JavaScript Bridge
 *
 * This module provides the background service worker for the Chrome extension,
 * handling storage operations, message routing, and keyboard shortcuts.
 *
 * Responsibilities (JavaScript only):
 * - Chrome storage API access
 * - Message routing between popup and content scripts
 * - Keyboard shortcut handling
 * - Extension lifecycle events (install, update)
 * - Content script injection
 *
 * Business logic delegated to worker-wasm:
 * - Data encryption/decryption
 * - Authentication and lockout management
 * - Data migration
 * - Fill data preparation
 */

// WASM module reference
let wasmModule = null;
let isInitialized = false;

// In-memory cache for app data
let appData = null;

// Last used dataset ID for quick fill
let lastUsedDatasetId = null;

// Error types for categorization
const ErrorType = {
  WASM_LOAD: 'wasm_load',
  STORAGE: 'storage',
  STORAGE_QUOTA: 'storage_quota',
  CONTENT_SCRIPT: 'content_script',
  DOM_OPERATION: 'dom_operation',
  UNEXPECTED: 'unexpected'
};

/**
 * Log error with context for debugging
 * @param {string} errorType - Error type
 * @param {Error|string} error - The error object or message
 * @param {Object} context - Additional context information
 */
function logError(errorType, error, context = {}) {
  const errorInfo = {
    type: errorType,
    message: error instanceof Error ? error.message : error,
    stack: error instanceof Error ? error.stack : undefined,
    context,
    timestamp: new Date().toISOString()
  };

  console.error('[QA Form Filler] Service Worker Error:', errorInfo);
}

/**
 * Check if error is a storage quota exceeded error
 * @param {Error} error - The error to check
 * @returns {boolean} True if quota exceeded
 */
function isQuotaExceededError(error) {
  if (!error) return false;
  const message = error.message || '';
  return message.includes('QUOTA_BYTES') ||
         message.includes('quota') ||
         message.includes('QuotaExceededError');
}

/**
 * Initialize the WASM module
 *
 * Note: Service Workers cannot use dynamic import() due to HTML spec restrictions.
 * (See W3C ServiceWorker spec issue #1356)
 *
 * For now, we implement core functionality in pure JavaScript within the service worker.
 * WASM is only used in popup and content scripts where dynamic import is supported.
 */
async function initWasm() {
  if (isInitialized) return true;

  // Service Workers cannot use dynamic import() for WASM modules
  // Mark as initialized and use JavaScript fallbacks for all operations
  isInitialized = true;
  wasmModule = null;
  console.log('[QA Form Filler] Service Worker initialized (JS mode - WASM not available in Service Workers)');
  return true;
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
 * Save data to storage with error handling
 * @param {Object} data - Data to save
 * @returns {Promise} Resolves when data is saved
 */
async function saveStorage(data) {
  return new Promise((resolve, reject) => {
    chrome.storage.local.set(data, () => {
      if (chrome.runtime.lastError) {
        const error = new Error(chrome.runtime.lastError.message);

        // Check for quota exceeded error
        if (isQuotaExceededError(error)) {
          logError(ErrorType.STORAGE_QUOTA, error, { dataKeys: Object.keys(data) });
          reject(new Error('ストレージ容量が不足しています。不要なデータを削除してください。'));
        } else {
          logError(ErrorType.STORAGE, error, { dataKeys: Object.keys(data) });
          reject(new Error('保存に失敗しました'));
        }
      } else {
        resolve();
      }
    });
  });
}

/**
 * Get current storage usage information
 * @returns {Promise<Object>} Storage usage info
 */
async function getStorageInfo() {
  return new Promise((resolve) => {
    chrome.storage.local.getBytesInUse(null, (bytesInUse) => {
      // chrome.storage.local has a 10MB limit
      const maxBytes = 10 * 1024 * 1024; // 10MB
      resolve({
        bytesInUse,
        maxBytes,
        percentUsed: (bytesInUse / maxBytes * 100).toFixed(1),
        remainingBytes: maxBytes - bytesInUse
      });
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
      // Get tab ID - either from sender (content script) or message (popup)
      let tabId = message.tabId || sender.tab?.id;

      // If no tab ID provided, get active tab (for popup)
      if (!tabId) {
        try {
          const [activeTab] = await chrome.tabs.query({ active: true, currentWindow: true });
          tabId = activeTab?.id;
        } catch (error) {
          logError(ErrorType.UNEXPECTED, error, { action: 'detect_fields' });
          return { fields: [], error: 'アクティブなタブの取得に失敗しました' };
        }
      }

      if (!tabId) {
        return { fields: [], error: 'タブ情報が取得できません' };
      }

      // First ensure content script is injected
      const injectionResult = await ensureContentScriptInjected(tabId);
      if (!injectionResult.success) {
        return { fields: [], error: injectionResult.error };
      }

      try {
        const response = await chrome.tabs.sendMessage(tabId, { action: 'scan_fields' });
        return response;
      } catch (error) {
        const errorMsg = getContentScriptErrorMessage(error);
        logError(ErrorType.CONTENT_SCRIPT, error, { action: 'detect_fields', tabId });
        return { fields: [], error: errorMsg };
      }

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
      const instructions = fillDataset.fields.map(field => {
        let value;
        if (field.value.type === 'static') {
          value = field.value.value;
        } else {
          // For dynamic values, use stored sequence state if available
          const rule = field.value.rule;
          if (rule.type === 'sequence') {
            const currentState = data.sequence_states[field.id];
            value = generateDynamicValue({
              ...rule,
              current: currentState !== undefined ? currentState : rule.current
            });
          } else {
            value = generateDynamicValue(rule);
          }
        }

        return {
          selector: `[name="${field.label}"], #${field.label}`,
          action: getActionForFieldType(field.field_type),
          value,
          delay_ms: data.settings.default_delay_ms,
          field_id: field.id,
          field_label: field.label
        };
      });

      try {
        const result = await chrome.tabs.sendMessage(sender.tab.id, {
          action: 'fill_form',
          instructions,
          delayMs: data.settings.default_delay_ms
        });

        // Update sequence states from result
        if (result.sequenceUpdates && result.sequenceUpdates.length > 0) {
          for (const update of result.sequenceUpdates) {
            data.sequence_states[update.field_id] = update.new_value;
          }
        } else {
          // If no sequenceUpdates from content script, update locally for sequence rules
          for (const field of fillDataset.fields) {
            if (field.value.type === 'dynamic' && field.value.rule.type === 'sequence') {
              const currentState = data.sequence_states[field.id];
              const rule = field.value.rule;
              const nextValue = (currentState !== undefined ? currentState : rule.current) + rule.increment;
              data.sequence_states[field.id] = nextValue;
            }
          }
        }

        // Create and save history entry (Task 15.4)
        const historyEntry = {
          id: crypto.randomUUID(),
          url: sender.tab.url || '',
          dataset_id: fillDataset.id,
          dataset_name: fillDataset.name,
          filled_values: instructions.map((inst, index) => ({
            field_label: inst.field_label || `Field ${index + 1}`,
            value: inst.value,
            selector: inst.selector,
            success: result.results?.[index]?.success !== false
          })),
          success_count: result.successCount || 0,
          skip_count: result.skipCount || 0,
          executed_at: new Date().toISOString()
        };

        // Add to history
        data.history.unshift(historyEntry);
        // Enforce max count
        if (data.history.length > data.settings.history_max_count) {
          data.history = data.history.slice(0, data.settings.history_max_count);
        }

        // Save updated data
        await saveAppData();

        // Update last used dataset
        lastUsedDatasetId = fillDataset.id;

        return { success: true, ...result, historyId: historyEntry.id };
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

    // Task 12.6: Mapping auto-load
    case 'get_mapping_for_url':
      const urlMapping = await loadMappingForUrl(message.url);
      return { mapping: urlMapping };

    case 'get_current_tab_mapping':
      if (sender.tab?.id) {
        try {
          const sessionData = await chrome.storage.session.get([`tab_mapping_${sender.tab.id}`]);
          const mappingId = sessionData[`tab_mapping_${sender.tab.id}`];
          if (mappingId) {
            const tabMapping = data.site_mappings.find(m => m.id === mappingId);
            return { mapping: tabMapping || null };
          }
        } catch (e) {
          // Session storage not available
        }
      }
      return { mapping: null };

    // Task 12.5: Templates
    case 'get_templates':
      return { templates: data.templates || [] };

    case 'create_from_template':
      if (!message.templateId || !message.name) {
        return { success: false, error: 'Template ID and name required' };
      }
      const template = data.templates.find(t => t.id === message.templateId);
      if (!template) {
        return { success: false, error: 'Template not found' };
      }
      // Create new dataset from template
      const newDataset = {
        ...JSON.parse(JSON.stringify(template)),
        id: crypto.randomUUID(),
        name: message.name,
        is_template: false,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString()
      };
      // Generate new IDs for fields
      newDataset.fields = newDataset.fields.map(f => ({
        ...f,
        id: crypto.randomUUID()
      }));
      data.datasets.push(newDataset);
      await saveAppData();
      return { success: true, dataset: newDataset };

    // Store last used dataset
    case 'set_last_used_dataset':
      lastUsedDatasetId = message.datasetId;
      return { success: true };

    case 'get_last_used_dataset':
      return { datasetId: lastUsedDatasetId };

    // Version info
    case 'get_version':
      return { version: wasmModule?.get_version?.() || 'unknown' };

    // Storage info (Task 16.2)
    case 'get_storage_info':
      try {
        const storageInfo = await getStorageInfo();
        return { success: true, ...storageInfo };
      } catch (error) {
        logError(ErrorType.STORAGE, error, { action: 'get_storage_info' });
        return { success: false, error: error.message };
      }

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
 * Handle keyboard shortcuts (Task 12.4)
 *
 * Keyboard shortcuts defined in manifest.json:
 * - fill_form: Ctrl+Shift+F - Quick fill with last used dataset
 * - open_mapping: Ctrl+Shift+M - Open mapping view
 */
chrome.commands.onCommand.addListener(async (command) => {
  console.log('[QA Form Filler] Keyboard shortcut received:', command);

  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });

  if (!tab?.id) {
    console.warn('[QA Form Filler] No active tab found for keyboard shortcut');
    return;
  }

  // Check if page is accessible (not chrome://, about:, etc.)
  if (!isAccessibleUrl(tab.url)) {
    console.log('[QA Form Filler] Page is not accessible:', tab.url);
    return;
  }

  switch (command) {
    case 'fill_form':
      // Quick fill with last used dataset
      try {
        const data = await getAppData();
        let datasetId = lastUsedDatasetId;

        // If no last used dataset, use the first one
        if (!datasetId && data.datasets.length > 0) {
          datasetId = data.datasets[0].id;
        }

        if (datasetId) {
          await ensureContentScriptInjected(tab.id);
          await handleMessage({ action: 'fill_form', datasetId }, { tab });
          lastUsedDatasetId = datasetId;
        } else {
          console.log('[QA Form Filler] No datasets available for quick fill');
        }
      } catch (error) {
        console.error('[QA Form Filler] Quick fill error:', error);
      }
      break;

    case 'open_mapping':
      // Open popup - note: chrome.action.openPopup() may not work in all contexts
      try {
        await chrome.action.openPopup();
      } catch (e) {
        // Fallback: Try to focus extension popup window if exists
        console.log('[QA Form Filler] Could not open popup programmatically');
      }
      break;

    default:
      console.log('[QA Form Filler] Unknown command:', command);
  }
});

/**
 * Check if a URL is accessible by content scripts
 * @param {string} url - URL to check
 * @returns {boolean} Whether the URL is accessible
 */
function isAccessibleUrl(url) {
  if (!url) return false;
  const inaccessiblePrefixes = [
    'chrome://',
    'chrome-extension://',
    'about:',
    'edge://',
    'brave://',
    'opera://',
    'vivaldi://'
  ];
  return !inaccessiblePrefixes.some(prefix => url.startsWith(prefix));
}

/**
 * Ensure content script is injected in the tab (Task 12.7, Task 16.3)
 * @param {number} tabId - Tab ID
 * @returns {Promise<{success: boolean, error?: string}>} Result with success status and optional error
 */
async function ensureContentScriptInjected(tabId) {
  try {
    // First, try to ping the content script
    const response = await chrome.tabs.sendMessage(tabId, { action: 'ping' });
    if (response?.status === 'ok') {
      return { success: true };
    }
  } catch (e) {
    // Content script not injected, need to inject it
    console.log('[QA Form Filler] Content script not found, injecting...');
  }

  try {
    // Get tab info to check if it's accessible
    const tab = await chrome.tabs.get(tabId);

    // Check if the URL is accessible
    if (!isAccessibleUrl(tab.url)) {
      const errorMsg = getInaccessibleUrlMessage(tab.url);
      logError(ErrorType.CONTENT_SCRIPT, errorMsg, { tabId, url: tab.url });
      return { success: false, error: errorMsg };
    }

    // Inject the content script dynamically
    await chrome.scripting.executeScript({
      target: { tabId },
      files: ['content/content.js']
    });

    console.log('[QA Form Filler] Content script injected successfully');

    // Wait a bit for the script to initialize
    await new Promise(resolve => setTimeout(resolve, 100));

    return { success: true };
  } catch (error) {
    const errorMsg = getContentScriptErrorMessage(error);
    logError(ErrorType.CONTENT_SCRIPT, error, { tabId });
    return { success: false, error: errorMsg };
  }
}

/**
 * Get a user-friendly error message for content script injection failure
 * @param {Error} error - The error that occurred
 * @returns {string} User-friendly error message
 */
function getContentScriptErrorMessage(error) {
  const message = error?.message || '';

  if (message.includes('Cannot access')) {
    return 'このページではスクリプトを実行できません';
  }

  if (message.includes('No tab with id')) {
    return 'タブが見つかりません';
  }

  if (message.includes('Extension context invalidated')) {
    return '拡張機能がリロードされました。ページを再読み込みしてください。';
  }

  return 'Content Scriptの注入に失敗しました';
}

/**
 * Get a user-friendly message for inaccessible URLs
 * @param {string} url - The URL that is inaccessible
 * @returns {string} User-friendly message
 */
function getInaccessibleUrlMessage(url) {
  if (!url) return 'このページでは拡張機能を使用できません';

  if (url.startsWith('chrome://')) {
    return 'Chrome内部ページでは拡張機能を使用できません';
  }

  if (url.startsWith('chrome-extension://')) {
    return '拡張機能ページでは入力支援を使用できません';
  }

  if (url.startsWith('about:')) {
    return 'このブラウザページでは拡張機能を使用できません';
  }

  if (url.startsWith('file://')) {
    // file:// URLs can be accessible with permission
    return 'ローカルファイルへのアクセス許可が必要です';
  }

  return 'このページでは拡張機能を使用できません';
}

/**
 * Handle extension installation/update (Task 12.5)
 */
chrome.runtime.onInstalled.addListener(async (details) => {
  console.log('[QA Form Filler] onInstalled event:', details.reason);

  if (details.reason === 'install') {
    console.log('[QA Form Filler] Extension installed');

    // Initialize with default data and preset templates
    const data = await getAppData();

    // Add preset templates using WASM if available
    await initWasm();
    if (wasmModule?.get_preset_templates) {
      try {
        const templatesJson = wasmModule.get_preset_templates();
        const presetTemplates = JSON.parse(templatesJson);
        if (presetTemplates && !presetTemplates.error) {
          data.templates = presetTemplates;
        }
      } catch (e) {
        console.warn('[QA Form Filler] Failed to get preset templates from WASM:', e);
      }
    }

    // Fallback: Create templates manually if WASM not available
    if (!data.templates || data.templates.length === 0) {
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
    }

    // Mark onboarding as not completed for new installs
    data.settings.onboarding_completed = false;

    await saveAppData();
    console.log('[QA Form Filler] Initial data saved');

  } else if (details.reason === 'update') {
    console.log('[QA Form Filler] Extension updated from', details.previousVersion);

    // Run migrations if needed using WASM
    await initWasm();
    if (wasmModule?.migrate_if_needed) {
      try {
        const stored = await loadStorage();
        if (stored.app_data) {
          const dataJson = JSON.stringify(stored.app_data);
          const migratedJson = wasmModule.migrate_if_needed(dataJson);
          const migrated = JSON.parse(migratedJson);

          if (!migrated.error) {
            appData = migrated;
            await saveAppData();
            console.log('[QA Form Filler] Migration completed');
          } else if (migrated.error !== 'No migration needed') {
            console.warn('[QA Form Filler] Migration warning:', migrated.error);
          }
        }
      } catch (e) {
        console.error('[QA Form Filler] Migration error:', e);
      }
    }
  }
});

/**
 * Load saved mapping for current URL (Task 12.6)
 * @param {string} url - Current page URL
 * @returns {Object|null} Matching mapping or null
 */
async function loadMappingForUrl(url) {
  if (!url) return null;

  const data = await getAppData();
  if (!data.site_mappings || data.site_mappings.length === 0) {
    return null;
  }

  // Find best matching mapping
  let bestMatch = null;
  let bestScore = 0;

  for (const mapping of data.site_mappings) {
    if (matchUrlPattern(url, mapping.url_pattern)) {
      // Prefer more specific patterns (longer patterns score higher)
      const score = mapping.url_pattern.length;
      if (score > bestScore) {
        bestScore = score;
        bestMatch = mapping;
      }
    }
  }

  if (bestMatch) {
    console.log('[QA Form Filler] Found mapping for URL:', url);
    return bestMatch;
  }

  return null;
}

/**
 * Auto-apply mapping when navigating to a page with saved mapping
 * @param {number} tabId - Tab ID
 * @param {string} url - Page URL
 */
async function autoApplyMapping(tabId, url) {
  const mapping = await loadMappingForUrl(url);
  if (!mapping) return;

  // Store the mapping for this tab
  try {
    await chrome.storage.session.set({
      [`tab_mapping_${tabId}`]: mapping.id
    });
    console.log('[QA Form Filler] Mapping auto-loaded for tab:', tabId);
  } catch (e) {
    // session storage may not be available, use local storage
    console.log('[QA Form Filler] Session storage not available');
  }
}

/**
 * Tab update listener for auto-mapping (Task 12.6)
 */
chrome.tabs.onUpdated.addListener(async (tabId, changeInfo, tab) => {
  // Only process when page load is complete
  if (changeInfo.status !== 'complete') return;
  if (!tab.url || !isAccessibleUrl(tab.url)) return;

  // Auto-apply mapping for the new URL
  await autoApplyMapping(tabId, tab.url);
});

/**
 * Message listener with error handling
 */
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  handleMessage(message, sender)
    .then(sendResponse)
    .catch((error) => {
      logError(ErrorType.UNEXPECTED, error, { action: message?.action });
      sendResponse({ error: '予期せぬエラーが発生しました' });
    });
  return true; // Keep channel open for async response
});

// =============================================================================
// Global Error Handling (Task 16.5)
// =============================================================================

/**
 * Handle uncaught errors in Service Worker
 */
self.addEventListener('error', (event) => {
  logError(ErrorType.UNEXPECTED, event.error || event.message, {
    filename: event.filename,
    lineno: event.lineno,
    colno: event.colno,
    context: 'service_worker_error'
  });
});

/**
 * Handle unhandled promise rejections in Service Worker
 */
self.addEventListener('unhandledrejection', (event) => {
  logError(ErrorType.UNEXPECTED, event.reason || 'Unhandled rejection', {
    context: 'service_worker_unhandledrejection'
  });
});

// Initialize WASM on service worker start
initWasm().catch((error) => {
  logError(ErrorType.WASM_LOAD, error, { context: 'service_worker_init' });
});

console.log('[QA Form Filler] Service Worker loaded');
