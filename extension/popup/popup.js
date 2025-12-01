/**
 * Popup UI JavaScript Bridge
 *
 * This module provides the thin JavaScript bridge between the Popup UI
 * and the popup-wasm module.
 *
 * Responsibilities (JavaScript only):
 * - DOM manipulation and event listeners
 * - Chrome API calls (tabs, runtime messaging)
 * - WASM module initialization and bridging
 *
 * Business logic is delegated to popup-wasm:
 * - i18n (translation)
 * - Dataset validation
 * - Filtering/sorting
 * - Import/export processing
 */

// WASM module reference
let wasmModule = null;
let currentLocale = 'ja';

// Current datasets state
let allDatasets = [];
let currentSearchQuery = '';
let currentSortOption = 'updated_at_desc';

// Error types for categorization
const ErrorType = {
  WASM_LOAD: 'wasm_load',
  STORAGE: 'storage',
  CONTENT_SCRIPT: 'content_script',
  DOM_OPERATION: 'dom_operation',
  UNEXPECTED: 'unexpected'
};

// Error messages mapping (i18n keys)
const ERROR_MESSAGES = {
  [ErrorType.WASM_LOAD]: 'error.wasm.load_failed',
  [ErrorType.STORAGE]: 'error.storage.access_denied',
  [ErrorType.CONTENT_SCRIPT]: 'error.page.not_supported',
  [ErrorType.DOM_OPERATION]: 'error.fill.dom_error',
  [ErrorType.UNEXPECTED]: 'error.unexpected'
};

// Fallback error messages (when i18n is not available)
const FALLBACK_ERROR_MESSAGES = {
  [ErrorType.WASM_LOAD]: '拡張機能の読み込みに失敗しました。ページを再読み込みしてください。',
  [ErrorType.STORAGE]: 'ストレージへのアクセスが拒否されました。',
  [ErrorType.CONTENT_SCRIPT]: 'このページでは拡張機能を使用できません',
  [ErrorType.DOM_OPERATION]: 'DOM操作に失敗しました',
  [ErrorType.UNEXPECTED]: '予期せぬエラーが発生しました。開発者ツールで詳細を確認できます。'
};

/**
 * Get localized error message
 * @param {string} errorType - Error type from ErrorType enum
 * @param {Object} params - Optional parameters for message interpolation
 * @returns {string} Localized error message
 */
function getErrorMessage(errorType, params = {}) {
  // Try to use i18n translation if WASM is available
  const i18nKey = ERROR_MESSAGES[errorType] || ERROR_MESSAGES[ErrorType.UNEXPECTED];
  const translated = translate(i18nKey, params);

  // If translation returns the key itself, use fallback
  if (translated === i18nKey) {
    return FALLBACK_ERROR_MESSAGES[errorType] || FALLBACK_ERROR_MESSAGES[ErrorType.UNEXPECTED];
  }

  return translated;
}

/**
 * Log error with context for debugging
 * @param {string} errorType - Error type from ErrorType enum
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

  console.error('[QA Form Filler] Error:', errorInfo);

  // Also log to console for user reference
  console.warn('[QA Form Filler] エラーが発生しました。詳細は上記のエラー情報をご確認ください。');
}

/**
 * Initialize the WASM module with retry logic
 * @param {number} maxRetries - Maximum number of retry attempts
 * @param {number} retryDelay - Delay between retries in ms
 */
async function initWasm(maxRetries = 3, retryDelay = 500) {
  for (let attempt = 1; attempt <= maxRetries; attempt++) {
    try {
      // Import the WASM module
      const wasm = await import('../wasm/popup_wasm.js');
      await wasm.default();
      wasmModule = wasm;
      console.log('[QA Form Filler] WASM initialized successfully');
      return true;
    } catch (error) {
      logError(ErrorType.WASM_LOAD, error, { attempt, maxRetries });

      if (attempt < maxRetries) {
        console.log(`[QA Form Filler] Retrying WASM initialization (${attempt}/${maxRetries})...`);
        await new Promise(resolve => setTimeout(resolve, retryDelay));
      }
    }
  }

  console.error('[QA Form Filler] Failed to initialize WASM after all retries');
  return false;
}

/**
 * Send a message to the Service Worker with error handling
 * @param {string} action - The action to perform
 * @param {Object} payload - Additional payload data
 * @param {Object} options - Options for message sending
 * @returns {Promise} Response from the service worker
 */
async function sendMessage(action, payload = {}, options = {}) {
  const { timeout = 30000, retries = 1 } = options;

  for (let attempt = 1; attempt <= retries; attempt++) {
    try {
      const response = await new Promise((resolve, reject) => {
        // Set up timeout
        const timeoutId = setTimeout(() => {
          reject(new Error(`Request timeout after ${timeout}ms`));
        }, timeout);

        chrome.runtime.sendMessage({ action, ...payload }, (response) => {
          clearTimeout(timeoutId);

          if (chrome.runtime.lastError) {
            reject(new Error(chrome.runtime.lastError.message));
          } else if (response?.error) {
            // Handle error responses from service worker
            reject(new Error(response.error));
          } else {
            resolve(response);
          }
        });
      });

      return response;
    } catch (error) {
      // Check if it's a storage error
      if (error.message.includes('QUOTA_BYTES') || error.message.includes('quota')) {
        logError(ErrorType.STORAGE, error, { action });
        throw new Error(getErrorMessage(ErrorType.STORAGE));
      }

      // Check if it's a content script error
      if (error.message.includes('Could not establish connection') ||
          error.message.includes('Receiving end does not exist')) {
        logError(ErrorType.CONTENT_SCRIPT, error, { action });
        throw new Error(getErrorMessage(ErrorType.CONTENT_SCRIPT));
      }

      // Log and retry if applicable
      if (attempt < retries) {
        console.log(`[QA Form Filler] Retrying message (${attempt}/${retries})...`);
        await new Promise(resolve => setTimeout(resolve, 500));
        continue;
      }

      logError(ErrorType.UNEXPECTED, error, { action, payload });
      throw error;
    }
  }
}

/**
 * Get the current tab URL
 */
async function getCurrentTabUrl() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return tab?.url || '';
}

/**
 * Update the UI with datasets
 */
function renderDatasetList(datasets, selectedId = null) {
  const listEl = document.getElementById('dataset-list');

  if (!datasets || datasets.length === 0) {
    listEl.innerHTML = `
      <div class="empty-state">
        <svg class="empty-state-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
          <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
        </svg>
        <span class="empty-state-text">データセットがありません</span>
      </div>
    `;
    return;
  }

  listEl.innerHTML = datasets.map(dataset => `
    <div class="dataset-item ${dataset.id === selectedId ? 'selected' : ''}"
         data-id="${dataset.id}"
         role="option"
         tabindex="0"
         aria-selected="${dataset.id === selectedId}">
      <div class="dataset-item-header">
        <div class="dataset-item-name">${escapeHtml(dataset.name)}</div>
        <div class="dataset-item-actions">
          <button class="icon-btn-small" data-action="edit" data-id="${dataset.id}" title="編集" aria-label="${escapeHtml(dataset.name)}を編集">
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/>
              <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>
            </svg>
          </button>
          <button class="icon-btn-small" data-action="duplicate" data-id="${dataset.id}" title="複製" aria-label="${escapeHtml(dataset.name)}を複製">
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <rect x="9" y="9" width="13" height="13" rx="2" ry="2"/>
              <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
            </svg>
          </button>
          <button class="icon-btn-small" data-action="delete" data-id="${dataset.id}" title="削除" aria-label="${escapeHtml(dataset.name)}を削除">
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <polyline points="3 6 5 6 21 6"/>
              <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
            </svg>
          </button>
        </div>
      </div>
      <div class="dataset-item-meta">
        ${dataset.fields?.length || 0}件のフィールド • ${formatDate(dataset.updated_at)}
      </div>
      ${dataset.tags?.length > 0 ? `
        <div class="dataset-item-tags">
          ${dataset.tags.map(tag => `<span class="tag">${escapeHtml(tag)}</span>`).join('')}
        </div>
      ` : ''}
    </div>
  `).join('');

  // Add click handlers for selection
  listEl.querySelectorAll('.dataset-item').forEach(item => {
    item.addEventListener('click', (e) => {
      // Don't select if clicking on action buttons
      if (e.target.closest('[data-action]')) return;
      selectDataset(item.dataset.id);
    });
  });

  // Add click handlers for action buttons
  listEl.querySelectorAll('[data-action]').forEach(btn => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const action = btn.dataset.action;
      const id = btn.dataset.id;
      handleDatasetAction(action, id);
    });
  });
}

/**
 * Select a dataset
 */
function selectDataset(datasetId) {
  const items = document.querySelectorAll('.dataset-item');
  items.forEach(item => {
    item.classList.toggle('selected', item.dataset.id === datasetId);
  });

  // Enable action buttons
  document.getElementById('fill-btn').disabled = !datasetId;
  document.getElementById('mapping-btn').disabled = !datasetId;

  // Store selected dataset ID
  window.selectedDatasetId = datasetId;
}

/**
 * Show loading state
 */
function showLoading() {
  document.getElementById('loading').classList.remove('hidden');
  document.getElementById('content').classList.add('hidden');
  document.getElementById('error-container').classList.add('hidden');
}

/**
 * Show content
 */
function showContent() {
  document.getElementById('loading').classList.add('hidden');
  document.getElementById('content').classList.remove('hidden');
  document.getElementById('error-container').classList.add('hidden');
}

/**
 * Show error with optional error type for localized messaging
 * @param {string} message - Error message or error type
 * @param {Object} options - Additional options
 */
function showError(message, options = {}) {
  const { errorType = null, params = {} } = options;

  document.getElementById('loading').classList.add('hidden');
  document.getElementById('content').classList.add('hidden');
  document.getElementById('error-container').classList.remove('hidden');

  // Get localized message if error type is provided
  const displayMessage = errorType
    ? getErrorMessage(errorType, params)
    : message;

  document.getElementById('error-message').textContent = displayMessage;

  // Log for debugging
  if (errorType) {
    console.error('[QA Form Filler] Showing error:', { errorType, message: displayMessage });
  }
}

/**
 * Show progress
 */
function showProgress(percent, text) {
  const progressEl = document.getElementById('progress');
  progressEl.classList.remove('hidden');
  document.getElementById('progress-fill').style.width = `${percent}%`;
  document.getElementById('progress-text').textContent = text || `${percent}%`;
}

/**
 * Hide progress
 */
function hideProgress() {
  document.getElementById('progress').classList.add('hidden');
}

/**
 * Show result
 */
function showResult(success, message) {
  const resultEl = document.getElementById('result');
  resultEl.classList.remove('hidden', 'success', 'error');
  resultEl.classList.add(success ? 'success' : 'error');
  document.getElementById('result-text').textContent = message;

  // Auto-hide after 5 seconds
  setTimeout(() => {
    resultEl.classList.add('hidden');
  }, 5000);
}

/**
 * Escape HTML to prevent XSS
 */
function escapeHtml(text) {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
}

/**
 * Format date for display
 */
function formatDate(dateString) {
  if (!dateString) return '';
  try {
    const date = new Date(dateString);
    return date.toLocaleDateString('ja-JP', {
      year: 'numeric',
      month: 'short',
      day: 'numeric'
    });
  } catch {
    return dateString;
  }
}

/**
 * Apply search and sort to datasets and re-render
 */
function applySearchAndSort() {
  let filteredDatasets = allDatasets;

  // Apply search filter
  if (currentSearchQuery) {
    const query = currentSearchQuery.toLowerCase();
    filteredDatasets = filteredDatasets.filter(dataset => {
      const nameMatch = dataset.name?.toLowerCase().includes(query);
      const descMatch = dataset.description?.toLowerCase().includes(query);
      const tagMatch = dataset.tags?.some(tag => tag.toLowerCase().includes(query));
      return nameMatch || descMatch || tagMatch;
    });
  }

  // Apply sort
  const [sortField, sortOrder] = currentSortOption.split('_');
  const sortFieldName = sortField === 'updated' ? 'updated_at' :
                        sortField === 'created' ? 'created_at' : 'name';

  filteredDatasets.sort((a, b) => {
    let aVal, bVal;

    if (sortFieldName === 'name') {
      aVal = a.name?.toLowerCase() || '';
      bVal = b.name?.toLowerCase() || '';
    } else {
      aVal = new Date(a[sortFieldName] || 0).getTime();
      bVal = new Date(b[sortFieldName] || 0).getTime();
    }

    if (sortOrder === 'asc') {
      return aVal < bVal ? -1 : aVal > bVal ? 1 : 0;
    } else {
      return aVal > bVal ? -1 : aVal < bVal ? 1 : 0;
    }
  });

  renderDatasetList(filteredDatasets, window.selectedDatasetId);
}

/**
 * Initialize event listeners
 */
function setupEventListeners() {
  // Retry button
  document.getElementById('retry-btn').addEventListener('click', init);

  // New dataset button
  document.getElementById('new-dataset-btn').addEventListener('click', () => {
    openDatasetModal();
  });

  // Search input
  const searchInput = document.getElementById('dataset-search');
  if (searchInput) {
    searchInput.addEventListener('input', (e) => {
      currentSearchQuery = e.target.value;
      applySearchAndSort();
    });
  }

  // Sort select
  const sortSelect = document.getElementById('dataset-sort');
  if (sortSelect) {
    sortSelect.addEventListener('change', (e) => {
      currentSortOption = e.target.value;
      applySearchAndSort();
    });
  }

  // Rescan button
  document.getElementById('rescan-btn').addEventListener('click', async () => {
    try {
      const response = await sendMessage('detect_fields');
      document.getElementById('detected-fields-count').textContent =
        response?.fields?.length || 0;
    } catch (error) {
      console.error('Failed to rescan fields:', error);
    }
  });

  // Fill button
  document.getElementById('fill-btn').addEventListener('click', async () => {
    if (!window.selectedDatasetId) return;

    try {
      showProgress(0, '入力実行中...');
      const response = await sendMessage('fill_form', {
        datasetId: window.selectedDatasetId
      });

      hideProgress();

      if (response?.success) {
        showResult(true,
          `${response.successCount}件入力、${response.skipCount}件スキップ`);
      } else {
        showResult(false, response?.error || '入力に失敗しました');
      }
    } catch (error) {
      hideProgress();
      showResult(false, error.message);
    }
  });

  // Mapping button
  document.getElementById('mapping-btn').addEventListener('click', () => {
    openMappingModal();
  });

  // Settings button
  document.getElementById('settings-btn').addEventListener('click', () => {
    openSettingsModal();
  });
}

/**
 * Main initialization with comprehensive error handling
 */
async function init() {
  showLoading();

  // Setup global error handlers first (Task 16.5)
  setupGlobalErrorHandlers();

  try {
    setupEventListeners();
    setupModalEventListeners();
    setupAdditionalEventListeners();
  } catch (error) {
    logError(ErrorType.UNEXPECTED, error, { phase: 'event_listeners' });
  }

  // Initialize WASM with retry
  const wasmLoaded = await initWasm();

  if (!wasmLoaded) {
    showError(null, { errorType: ErrorType.WASM_LOAD });
    return;
  }

  // Get version from WASM
  try {
    const version = wasmModule.get_version();
    document.getElementById('version').textContent = `v${version}`;
  } catch (e) {
    logError(ErrorType.WASM_LOAD, e, { phase: 'get_version' });
    document.getElementById('version').textContent = 'v?.?.?';
  }

  // Get current URL
  try {
    const url = await getCurrentTabUrl();
    document.getElementById('current-url').textContent = url || '(不明)';
  } catch (e) {
    logError(ErrorType.UNEXPECTED, e, { phase: 'get_current_url' });
    document.getElementById('current-url').textContent = '(取得失敗)';
  }

  // Load datasets with error handling
  try {
    const response = await sendMessage('get_datasets');
    allDatasets = response?.datasets || [];
    applySearchAndSort();
  } catch (error) {
    logError(ErrorType.STORAGE, error, { phase: 'load_datasets' });
    allDatasets = [];
    renderDatasetList([]);
    // Show a non-blocking error notification
    showResult(false, getErrorMessage(ErrorType.STORAGE));
  }

  // Detect fields with error handling
  try {
    const response = await sendMessage('detect_fields');
    document.getElementById('detected-fields-count').textContent =
      response?.fields?.length || 0;
  } catch (error) {
    logError(ErrorType.CONTENT_SCRIPT, error, { phase: 'detect_fields' });
    document.getElementById('detected-fields-count').textContent = '0';
    // Don't show error for field detection - page might just not have a content script
  }

  showContent();
}

// =============================================================================
// WASM Bridge Functions (delegating to popup-wasm)
// =============================================================================

/**
 * Translate a key using WASM i18n service
 * @param {string} key - Translation key
 * @param {Object} params - Optional parameters for interpolation
 * @returns {string} Translated string
 */
function translate(key, params = null) {
  if (!wasmModule) return key;
  try {
    const paramsJson = params ? JSON.stringify(params) : null;
    return wasmModule.t(key, paramsJson);
  } catch (e) {
    console.warn('Translation error:', e);
    return key;
  }
}

/**
 * Set the current locale
 * @param {string} locale - Locale code ('ja' or 'en')
 */
function setLocale(locale) {
  if (!wasmModule) return;
  try {
    wasmModule.set_locale(locale);
    currentLocale = locale;
    updateUITranslations();
  } catch (e) {
    console.error('Failed to set locale:', e);
  }
}

/**
 * Update all UI text with current locale translations
 */
function updateUITranslations() {
  // Update elements with data-i18n attribute
  document.querySelectorAll('[data-i18n]').forEach(el => {
    const key = el.getAttribute('data-i18n');
    el.textContent = translate(key);
  });

  // Update placeholders
  document.querySelectorAll('[data-i18n-placeholder]').forEach(el => {
    const key = el.getAttribute('data-i18n-placeholder');
    el.placeholder = translate(key);
  });

  // Update title attributes
  document.querySelectorAll('[data-i18n-title]').forEach(el => {
    const key = el.getAttribute('data-i18n-title');
    el.title = translate(key);
  });
}

/**
 * Validate a dataset using WASM validation
 * @param {Object} dataset - Dataset to validate
 * @returns {Object} Validation result {is_valid, errors}
 */
function validateDataset(dataset) {
  if (!wasmModule) return { is_valid: true, errors: [] };
  try {
    const result = wasmModule.validate_dataset(JSON.stringify(dataset));
    return JSON.parse(result);
  } catch (e) {
    console.error('Validation error:', e);
    return { is_valid: false, errors: [e.message] };
  }
}

/**
 * Filter datasets using WASM
 * @param {Array} datasets - Datasets to filter
 * @param {string} query - Search query
 * @param {Array} tags - Tags to filter by
 * @returns {Array} Filtered datasets
 */
function filterDatasets(datasets, query = '', tags = []) {
  if (!wasmModule || !datasets?.length) return datasets || [];
  try {
    const result = wasmModule.filter_datasets(
      JSON.stringify(datasets),
      query,
      JSON.stringify(tags)
    );
    return JSON.parse(result);
  } catch (e) {
    console.error('Filter error:', e);
    return datasets;
  }
}

/**
 * Sort datasets using WASM
 * @param {Array} datasets - Datasets to sort
 * @param {string} sortBy - Sort field ('name', 'updated_at', 'created_at')
 * @param {boolean} ascending - Sort order
 * @returns {Array} Sorted datasets
 */
function sortDatasets(datasets, sortBy = 'name', ascending = true) {
  if (!wasmModule || !datasets?.length) return datasets || [];
  try {
    const result = wasmModule.sort_datasets(
      JSON.stringify(datasets),
      sortBy,
      ascending
    );
    return JSON.parse(result);
  } catch (e) {
    console.error('Sort error:', e);
    return datasets;
  }
}

/**
 * Duplicate a dataset using WASM
 * @param {Object} dataset - Dataset to duplicate
 * @returns {Object} Duplicated dataset
 */
function duplicateDataset(dataset) {
  if (!wasmModule) return null;
  try {
    const result = wasmModule.duplicate_dataset(JSON.stringify(dataset));
    return JSON.parse(result);
  } catch (e) {
    console.error('Duplicate error:', e);
    return null;
  }
}

/**
 * Get mapping suggestions using WASM
 * @param {Array} detectedFields - Fields detected on the page
 * @param {Array} datasetFields - Fields from the dataset
 * @returns {Array} Mapping suggestions
 */
function getMappingSuggestions(detectedFields, datasetFields) {
  if (!wasmModule) return [];
  try {
    const result = wasmModule.get_mapping_suggestions(
      JSON.stringify(detectedFields),
      JSON.stringify(datasetFields)
    );
    return JSON.parse(result);
  } catch (e) {
    console.error('Mapping suggestions error:', e);
    return [];
  }
}

/**
 * Parse import file using WASM
 * @param {string} content - File content
 * @param {string} format - 'json' or 'csv'
 * @returns {Object} Import result
 */
function parseImportFile(content, format) {
  if (!wasmModule) return { error: 'WASM not loaded' };
  try {
    const result = wasmModule.parse_import_file(content, format);
    return JSON.parse(result);
  } catch (e) {
    console.error('Import parse error:', e);
    return { error: e.message };
  }
}

/**
 * Export datasets using WASM
 * @param {Array} datasets - Datasets to export
 * @param {string} format - 'json' or 'csv'
 * @param {Object} options - Export options
 * @returns {string} Exported content
 */
function exportDatasets(datasets, format, options = {}) {
  if (!wasmModule) return '';
  try {
    return wasmModule.export_datasets(
      JSON.stringify(datasets),
      format,
      JSON.stringify(options)
    );
  } catch (e) {
    console.error('Export error:', e);
    return '';
  }
}

/**
 * Get onboarding steps using WASM
 * @returns {Array} Onboarding steps
 */
function getOnboardingSteps() {
  if (!wasmModule) return [];
  try {
    const result = wasmModule.get_onboarding_steps();
    return JSON.parse(result);
  } catch (e) {
    console.error('Onboarding error:', e);
    return [];
  }
}

/**
 * Generate dataset fields from detected form fields using WASM
 * @param {Array} detectedFields - Detected fields from the page
 * @param {string} locale - Locale for label generation ('ja' or 'en')
 * @returns {Object} GenerationResult {fields, excluded_count, errors}
 */
function generateDatasetFields(detectedFields, locale = 'ja') {
  if (!wasmModule) {
    return { fields: [], excluded_count: 0, errors: ['WASM not loaded'] };
  }
  try {
    const result = wasmModule.generate_dataset_fields(
      JSON.stringify(detectedFields),
      locale
    );
    return JSON.parse(result);
  } catch (e) {
    console.error('Generate dataset fields error:', e);
    return { fields: [], excluded_count: 0, errors: [e.message] };
  }
}

// =============================================================================
// Dataset Management Functions (Task 13.2)
// =============================================================================

// Current dataset being edited
let currentEditDataset = null;
let editFieldsData = [];

// Cache for detected fields for dataset generation
let cachedDetectedFields = [];

/**
 * Handle dataset action (edit, duplicate, delete)
 */
async function handleDatasetAction(action, datasetId) {
  const dataset = allDatasets.find(d => d.id === datasetId);
  if (!dataset && action !== 'delete') {
    console.error('Dataset not found:', datasetId);
    return;
  }

  switch (action) {
    case 'edit':
      openDatasetModal(dataset);
      break;
    case 'duplicate':
      await duplicateDatasetAction(dataset);
      break;
    case 'delete':
      showConfirmDialog(
        '削除確認',
        `「${dataset?.name || 'このデータセット'}」を削除しますか？この操作は取り消せません。`,
        async () => {
          await deleteDatasetAction(datasetId);
        }
      );
      break;
  }
}

/**
 * Open dataset modal for create/edit
 */
function openDatasetModal(dataset = null) {
  currentEditDataset = dataset;
  editFieldsData = dataset?.fields ? JSON.parse(JSON.stringify(dataset.fields)) : [];

  const modal = document.getElementById('dataset-modal');
  const title = document.getElementById('dataset-modal-title');
  const idInput = document.getElementById('dataset-id');
  const nameInput = document.getElementById('dataset-name');
  const descInput = document.getElementById('dataset-description');
  const tagsInput = document.getElementById('dataset-tags');

  // Set title
  title.textContent = dataset ? 'データセット編集' : '新規データセット';

  // Fill form
  idInput.value = dataset?.id || '';
  nameInput.value = dataset?.name || '';
  descInput.value = dataset?.description || '';
  tagsInput.value = dataset?.tags?.join(', ') || '';

  // Render fields
  renderEditFields();

  // Show modal
  modal.classList.remove('hidden');
  nameInput.focus();
}

/**
 * Close dataset modal
 */
function closeDatasetModal() {
  const modal = document.getElementById('dataset-modal');
  modal.classList.add('hidden');
  currentEditDataset = null;
  editFieldsData = [];
  clearFormErrors();
}

/**
 * Render fields in edit modal
 */
function renderEditFields() {
  const container = document.getElementById('fields-container');

  if (editFieldsData.length === 0) {
    container.innerHTML = '<div class="field-empty">フィールドがありません。「フィールド追加」で追加してください。</div>';
    return;
  }

  container.innerHTML = editFieldsData.map((field, index) => `
    <div class="field-item" data-index="${index}">
      <div class="field-item-row">
        <input type="text" class="field-label" placeholder="ラベル" value="${escapeHtml(field.label || '')}">
        <select class="field-type">
          <option value="text" ${field.field_type === 'text' ? 'selected' : ''}>テキスト</option>
          <option value="email" ${field.field_type === 'email' ? 'selected' : ''}>メール</option>
          <option value="password" ${field.field_type === 'password' ? 'selected' : ''}>パスワード</option>
          <option value="number" ${field.field_type === 'number' ? 'selected' : ''}>数値</option>
          <option value="tel" ${field.field_type === 'tel' ? 'selected' : ''}>電話番号</option>
          <option value="date" ${field.field_type === 'date' ? 'selected' : ''}>日付</option>
          <option value="select" ${field.field_type === 'select' ? 'selected' : ''}>選択</option>
          <option value="checkbox" ${field.field_type === 'checkbox' ? 'selected' : ''}>チェックボックス</option>
          <option value="radio" ${field.field_type === 'radio' ? 'selected' : ''}>ラジオ</option>
          <option value="textarea" ${field.field_type === 'textarea' ? 'selected' : ''}>テキストエリア</option>
        </select>
        <button type="button" class="field-delete-btn" data-index="${index}">&times;</button>
      </div>
      <div class="field-item-row">
        <input type="text" class="field-value" placeholder="値" value="${escapeHtml(getFieldValueDisplay(field.value))}">
      </div>
    </div>
  `).join('');

  // Add event listeners for field inputs
  container.querySelectorAll('.field-item').forEach((item, index) => {
    const labelInput = item.querySelector('.field-label');
    const typeSelect = item.querySelector('.field-type');
    const valueInput = item.querySelector('.field-value');
    const deleteBtn = item.querySelector('.field-delete-btn');

    labelInput.addEventListener('change', () => {
      editFieldsData[index].label = labelInput.value;
    });

    typeSelect.addEventListener('change', () => {
      editFieldsData[index].field_type = typeSelect.value;
    });

    valueInput.addEventListener('change', () => {
      editFieldsData[index].value = { type: 'static', value: valueInput.value };
    });

    deleteBtn.addEventListener('click', () => {
      editFieldsData.splice(index, 1);
      renderEditFields();
    });
  });
}

/**
 * Get display value for field value
 */
function getFieldValueDisplay(fieldValue) {
  if (!fieldValue) return '';
  if (fieldValue.type === 'static') {
    return fieldValue.value || '';
  }
  // For dynamic values, show a placeholder
  return `[動的: ${fieldValue.rule?.type || 'unknown'}]`;
}

/**
 * Add a new field to the edit form
 */
function addFieldToEdit() {
  editFieldsData.push({
    id: crypto.randomUUID(),
    label: '',
    field_type: 'text',
    value: { type: 'static', value: '' }
  });
  renderEditFields();
}

/**
 * Create dataset from detected fields
 * This is the main entry point for the auto-dataset-creation feature
 */
async function createDatasetFromDetectedFields() {
  // Get detected fields from the page
  try {
    const response = await sendMessage('detect_fields');
    cachedDetectedFields = response?.fields || [];
  } catch (error) {
    console.error('Failed to detect fields:', error);
    showResult(false, translate('error.page.not_supported'));
    return;
  }

  if (cachedDetectedFields.length === 0) {
    showResult(false, translate('popup.dataset.no_generatable_fields') || '生成可能なフィールドがありません');
    return;
  }

  // Generate fields using WASM
  const generationResult = generateDatasetFields(cachedDetectedFields, currentLocale);

  if (generationResult.errors?.length > 0) {
    console.warn('Generation warnings:', generationResult.errors);
  }

  if (generationResult.fields.length === 0) {
    showResult(false, translate('popup.dataset.no_generatable_fields') || '生成可能なフィールドがありません');
    return;
  }

  // Convert GeneratedField to FieldValue format for dataset
  editFieldsData = generationResult.fields.map(gf => ({
    id: crypto.randomUUID(),
    label: gf.field_value.label,
    field_type: gf.field_value.field_type,
    value: gf.field_value.value,
    // Store metadata for UI display
    _source_temp_id: gf.source_temp_id,
    _label_source: gf.label_source,
    _original_name: gf.original_name
  }));

  // Open modal for editing the generated dataset
  currentEditDataset = null; // This is a new dataset

  const modal = document.getElementById('dataset-modal');
  const title = document.getElementById('dataset-modal-title');
  const idInput = document.getElementById('dataset-id');
  const nameInput = document.getElementById('dataset-name');
  const descInput = document.getElementById('dataset-description');
  const tagsInput = document.getElementById('dataset-tags');

  // Set title
  title.textContent = translate('popup.dataset.create_from_detected') || '検出フィールドからデータセットを作成';

  // Clear form
  idInput.value = '';
  nameInput.value = '';
  descInput.value = '';
  tagsInput.value = '';

  // Render fields
  renderEditFieldsWithMetadata();

  // Show excluded count message
  if (generationResult.excluded_count > 0) {
    const params = { count: generationResult.excluded_count.toString() };
    const excludedMsg = translate('popup.dataset.excluded_message', params) ||
      `${generationResult.excluded_count}件のシステムフィールドを除外しました`;
    showResult(true, excludedMsg);
  }

  // Show modal
  modal.classList.remove('hidden');
  nameInput.focus();
}

/**
 * Render fields with metadata indicators (for auto-generated fields)
 */
function renderEditFieldsWithMetadata() {
  const container = document.getElementById('fields-container');

  if (editFieldsData.length === 0) {
    container.innerHTML = '<div class="field-empty">フィールドがありません。「フィールド追加」で追加してください。</div>';
    return;
  }

  container.innerHTML = editFieldsData.map((field, index) => {
    const isAutoGenerated = field._label_source;
    const originalNameTooltip = field._original_name
      ? (translate('popup.dataset.original_name_tooltip', { name: field._original_name }) || `元のフィールド名: ${field._original_name}`)
      : '';
    const labelSourceIndicator = isAutoGenerated
      ? `<span class="field-auto-indicator" title="${originalNameTooltip}">${translate('popup.dataset.auto_generated_indicator') || '自動生成'}</span>`
      : '';

    return `
    <div class="field-item ${isAutoGenerated ? 'field-auto-generated' : ''}" data-index="${index}">
      <div class="field-item-row">
        <input type="text" class="field-label" placeholder="ラベル" value="${escapeHtml(field.label || '')}">
        <select class="field-type">
          <option value="text" ${field.field_type === 'text' ? 'selected' : ''}>テキスト</option>
          <option value="email" ${field.field_type === 'email' ? 'selected' : ''}>メール</option>
          <option value="password" ${field.field_type === 'password' ? 'selected' : ''}>パスワード</option>
          <option value="number" ${field.field_type === 'number' ? 'selected' : ''}>数値</option>
          <option value="tel" ${field.field_type === 'tel' ? 'selected' : ''}>電話番号</option>
          <option value="date" ${field.field_type === 'date' ? 'selected' : ''}>日付</option>
          <option value="select" ${field.field_type === 'select' ? 'selected' : ''}>選択</option>
          <option value="checkbox" ${field.field_type === 'checkbox' ? 'selected' : ''}>チェックボックス</option>
          <option value="radio" ${field.field_type === 'radio' ? 'selected' : ''}>ラジオ</option>
          <option value="textarea" ${field.field_type === 'textarea' ? 'selected' : ''}>テキストエリア</option>
        </select>
        ${labelSourceIndicator}
        <button type="button" class="field-delete-btn" data-index="${index}">&times;</button>
      </div>
      <div class="field-item-row">
        <input type="text" class="field-value" placeholder="値" value="${escapeHtml(getFieldValueDisplay(field.value))}">
      </div>
    </div>
  `;
  }).join('');

  // Add event listeners for field inputs
  container.querySelectorAll('.field-item').forEach((item, index) => {
    const labelInput = item.querySelector('.field-label');
    const typeSelect = item.querySelector('.field-type');
    const valueInput = item.querySelector('.field-value');
    const deleteBtn = item.querySelector('.field-delete-btn');

    labelInput.addEventListener('change', () => {
      editFieldsData[index].label = labelInput.value;
    });

    typeSelect.addEventListener('change', () => {
      editFieldsData[index].field_type = typeSelect.value;
    });

    valueInput.addEventListener('change', () => {
      editFieldsData[index].value = { type: 'static', value: valueInput.value };
    });

    deleteBtn.addEventListener('click', () => {
      editFieldsData.splice(index, 1);
      renderEditFieldsWithMetadata();
    });
  });
}

/**
 * Save dataset from modal
 */
async function saveDatasetFromModal() {
  const idInput = document.getElementById('dataset-id');
  const nameInput = document.getElementById('dataset-name');
  const descInput = document.getElementById('dataset-description');
  const tagsInput = document.getElementById('dataset-tags');

  // Validate
  clearFormErrors();
  const name = nameInput.value.trim();
  if (!name) {
    showFormError('dataset-name', 'データセット名は必須です');
    return;
  }

  // Validate fields
  for (const field of editFieldsData) {
    if (!field.label?.trim()) {
      showResult(false, 'すべてのフィールドにラベルを入力してください');
      return;
    }
  }

  const isNew = !idInput.value;
  const now = new Date().toISOString();

  const dataset = {
    id: idInput.value || crypto.randomUUID(),
    name: name,
    description: descInput.value.trim(),
    tags: tagsInput.value.split(',').map(t => t.trim()).filter(t => t),
    fields: editFieldsData,
    is_template: false,
    created_at: currentEditDataset?.created_at || now,
    updated_at: now
  };

  try {
    await sendMessage('save_dataset', { dataset });

    // Update local data
    if (isNew) {
      allDatasets.push(dataset);
    } else {
      const index = allDatasets.findIndex(d => d.id === dataset.id);
      if (index >= 0) {
        allDatasets[index] = dataset;
      }
    }

    closeDatasetModal();
    applySearchAndSort();
    showResult(true, isNew ? 'データセットを作成しました' : 'データセットを更新しました');
  } catch (error) {
    console.error('Failed to save dataset:', error);
    showResult(false, '保存に失敗しました: ' + error.message);
  }
}

/**
 * Duplicate dataset
 */
async function duplicateDatasetAction(dataset) {
  const now = new Date().toISOString();

  const newDataset = {
    ...JSON.parse(JSON.stringify(dataset)),
    id: crypto.randomUUID(),
    name: dataset.name + ' (コピー)',
    created_at: now,
    updated_at: now
  };

  // Generate new IDs for fields
  newDataset.fields = newDataset.fields.map(f => ({
    ...f,
    id: crypto.randomUUID()
  }));

  try {
    await sendMessage('save_dataset', { dataset: newDataset });
    allDatasets.push(newDataset);
    applySearchAndSort();
    showResult(true, 'データセットを複製しました');
  } catch (error) {
    console.error('Failed to duplicate dataset:', error);
    showResult(false, '複製に失敗しました: ' + error.message);
  }
}

/**
 * Delete dataset
 */
async function deleteDatasetAction(datasetId) {
  try {
    await sendMessage('delete_dataset', { datasetId });

    // Update local data
    allDatasets = allDatasets.filter(d => d.id !== datasetId);

    // Clear selection if deleted dataset was selected
    if (window.selectedDatasetId === datasetId) {
      window.selectedDatasetId = null;
      document.getElementById('fill-btn').disabled = true;
      document.getElementById('mapping-btn').disabled = true;
    }

    applySearchAndSort();
    showResult(true, 'データセットを削除しました');
  } catch (error) {
    console.error('Failed to delete dataset:', error);
    showResult(false, '削除に失敗しました: ' + error.message);
  }
}

/**
 * Show confirmation dialog
 */
function showConfirmDialog(title, message, onConfirm) {
  const dialog = document.getElementById('confirm-dialog');
  const titleEl = document.getElementById('confirm-dialog-title');
  const messageEl = document.getElementById('confirm-dialog-message');
  const okBtn = document.getElementById('confirm-dialog-ok');
  const cancelBtn = document.getElementById('confirm-dialog-cancel');

  titleEl.textContent = title;
  messageEl.textContent = message;

  dialog.classList.remove('hidden');

  const cleanup = () => {
    dialog.classList.add('hidden');
    okBtn.removeEventListener('click', handleOk);
    cancelBtn.removeEventListener('click', handleCancel);
  };

  const handleOk = () => {
    cleanup();
    onConfirm();
  };

  const handleCancel = () => {
    cleanup();
  };

  okBtn.addEventListener('click', handleOk);
  cancelBtn.addEventListener('click', handleCancel);
}

/**
 * Show form error
 */
function showFormError(fieldId, message) {
  const errorEl = document.getElementById(fieldId + '-error');
  if (errorEl) {
    errorEl.textContent = message;
  }
  const input = document.getElementById(fieldId);
  if (input) {
    input.style.borderColor = '#c62828';
  }
}

/**
 * Clear form errors
 */
function clearFormErrors() {
  document.querySelectorAll('.error-message').forEach(el => {
    el.textContent = '';
  });
  document.querySelectorAll('.modal input, .modal textarea').forEach(el => {
    el.style.borderColor = '';
  });
}

/**
 * Setup modal event listeners
 */
function setupModalEventListeners() {
  // Dataset modal
  document.getElementById('dataset-modal-close')?.addEventListener('click', closeDatasetModal);
  document.getElementById('dataset-modal-cancel')?.addEventListener('click', closeDatasetModal);
  document.getElementById('dataset-modal-save')?.addEventListener('click', saveDatasetFromModal);
  document.getElementById('add-field-btn')?.addEventListener('click', addFieldToEdit);
  document.getElementById('create-from-detected-btn')?.addEventListener('click', createDatasetFromDetectedFields);

  // Mapping modal
  document.getElementById('mapping-modal-close')?.addEventListener('click', closeMappingModal);
  document.getElementById('mapping-modal-cancel')?.addEventListener('click', closeMappingModal);
  document.getElementById('mapping-modal-save')?.addEventListener('click', saveMappingFromModal);
  document.getElementById('mapping-auto-suggest')?.addEventListener('click', autoSuggestMappings);
  document.getElementById('mapping-clear-all')?.addEventListener('click', clearAllMappings);

  // Settings modal
  document.getElementById('settings-modal-close')?.addEventListener('click', closeSettingsModal);
  document.getElementById('settings-modal-cancel')?.addEventListener('click', closeSettingsModal);
  document.getElementById('settings-modal-save')?.addEventListener('click', saveSettingsFromModal);
  document.getElementById('settings-clear-history')?.addEventListener('click', clearHistory);

  // Close modals on backdrop click
  document.querySelectorAll('.modal-backdrop').forEach(backdrop => {
    backdrop.addEventListener('click', () => {
      backdrop.closest('.modal')?.classList.add('hidden');
    });
  });

  // Confirm dialog
  const confirmBackdrop = document.querySelector('#confirm-dialog .modal-backdrop');
  if (confirmBackdrop) {
    confirmBackdrop.addEventListener('click', () => {
      document.getElementById('confirm-dialog').classList.add('hidden');
    });
  }
}

// =============================================================================
// Mapping Functions (Task 13.3)
// =============================================================================

// Current mapping state
let detectedFields = [];
let currentMappingDataset = null;
let currentMappings = [];
let existingMappingId = null;

/**
 * Open mapping modal
 */
async function openMappingModal() {
  if (!window.selectedDatasetId) {
    showResult(false, 'データセットを選択してください');
    return;
  }

  currentMappingDataset = allDatasets.find(d => d.id === window.selectedDatasetId);
  if (!currentMappingDataset) {
    showResult(false, 'データセットが見つかりません');
    return;
  }

  // Get current URL
  const currentUrl = await getCurrentTabUrl();

  // Detect fields on current page
  try {
    const response = await sendMessage('detect_fields');
    detectedFields = response?.fields || [];
  } catch (error) {
    console.error('Failed to detect fields:', error);
    detectedFields = [];
  }

  // Check for existing mapping
  try {
    const response = await sendMessage('get_mappings');
    const existingMapping = response?.mappings?.find(m =>
      m.dataset_id === currentMappingDataset.id
    );
    if (existingMapping) {
      existingMappingId = existingMapping.id;
      currentMappings = existingMapping.field_mappings || [];
      document.getElementById('mapping-url').value = existingMapping.url_pattern || currentUrl;
    } else {
      existingMappingId = null;
      currentMappings = [];
      document.getElementById('mapping-url').value = currentUrl;
    }
  } catch (error) {
    console.error('Failed to get mappings:', error);
    existingMappingId = null;
    currentMappings = [];
    document.getElementById('mapping-url').value = currentUrl;
  }

  // Update modal info
  document.getElementById('mapping-dataset-name').textContent = currentMappingDataset.name;
  document.getElementById('mapping-detected-count').textContent = detectedFields.length;

  // Render mapping table
  renderMappingTable();

  // Show modal
  document.getElementById('mapping-modal').classList.remove('hidden');
}

/**
 * Close mapping modal
 */
function closeMappingModal() {
  document.getElementById('mapping-modal').classList.add('hidden');
  currentMappingDataset = null;
  detectedFields = [];
  currentMappings = [];
  existingMappingId = null;
}

/**
 * Render mapping table
 */
function renderMappingTable() {
  const tbody = document.getElementById('mapping-table-body');

  if (detectedFields.length === 0) {
    tbody.innerHTML = `
      <tr>
        <td colspan="3" style="text-align: center; color: #888; padding: 20px;">
          ページ上にフィールドが検出されませんでした
        </td>
      </tr>
    `;
    return;
  }

  const datasetFields = currentMappingDataset?.fields || [];

  tbody.innerHTML = detectedFields.map((field, index) => {
    const fieldName = field.label_text || field.name || field.id || `フィールド ${index + 1}`;
    const fieldMeta = [field.input_type, field.tag_name].filter(Boolean).join(' / ');
    const currentMapping = currentMappings.find(m =>
      m.page_field_selector === field.css_selector
    );
    const selectedFieldId = currentMapping?.dataset_field_id || '';

    return `
      <tr data-field-index="${index}">
        <td>
          <div class="field-info">
            <span class="field-name">${escapeHtml(fieldName)}</span>
            <span class="field-meta">${escapeHtml(fieldMeta)}</span>
          </div>
        </td>
        <td>→</td>
        <td>
          <select class="mapping-select" data-selector="${escapeHtml(field.css_selector)}">
            <option value="">-- マッピングなし --</option>
            ${datasetFields.map(df => `
              <option value="${df.id}" ${df.id === selectedFieldId ? 'selected' : ''}>
                ${escapeHtml(df.label)}
              </option>
            `).join('')}
          </select>
        </td>
      </tr>
    `;
  }).join('');

  // Add change listeners
  tbody.querySelectorAll('.mapping-select').forEach(select => {
    select.addEventListener('change', (e) => {
      const selector = e.target.dataset.selector;
      const fieldId = e.target.value;

      // Update current mappings
      const existingIndex = currentMappings.findIndex(m => m.page_field_selector === selector);
      if (fieldId) {
        const mapping = {
          page_field_selector: selector,
          dataset_field_id: fieldId
        };
        if (existingIndex >= 0) {
          currentMappings[existingIndex] = mapping;
        } else {
          currentMappings.push(mapping);
        }
      } else {
        if (existingIndex >= 0) {
          currentMappings.splice(existingIndex, 1);
        }
      }
    });
  });
}

/**
 * Auto-suggest mappings using WASM
 */
function autoSuggestMappings() {
  if (!currentMappingDataset || detectedFields.length === 0) return;

  const suggestions = getMappingSuggestions(detectedFields, currentMappingDataset.fields);

  // Apply suggestions
  currentMappings = suggestions.map(s => ({
    page_field_selector: s.detected_field_selector,
    dataset_field_id: s.dataset_field_id
  }));

  // Re-render table
  renderMappingTable();
  showResult(true, `${suggestions.length}件のマッピングを提案しました`);
}

/**
 * Clear all mappings
 */
function clearAllMappings() {
  currentMappings = [];
  renderMappingTable();
}

/**
 * Save mapping from modal
 */
async function saveMappingFromModal() {
  const urlPattern = document.getElementById('mapping-url').value.trim();

  if (!urlPattern) {
    showResult(false, 'URLパターンを入力してください');
    return;
  }

  const now = new Date().toISOString();

  const mapping = {
    id: existingMappingId || crypto.randomUUID(),
    name: `${currentMappingDataset.name} マッピング`,
    url_pattern: urlPattern,
    dataset_id: currentMappingDataset.id,
    field_mappings: currentMappings,
    created_at: existingMappingId ? undefined : now,
    updated_at: now
  };

  try {
    await sendMessage('save_mapping', { mapping });
    closeMappingModal();
    showResult(true, 'マッピングを保存しました');
  } catch (error) {
    console.error('Failed to save mapping:', error);
    showResult(false, '保存に失敗しました: ' + error.message);
  }
}

// =============================================================================
// Settings Functions (Task 13.5)
// =============================================================================

// Current settings state
let currentSettings = null;

/**
 * Open settings modal
 */
async function openSettingsModal() {
  // Load current settings
  try {
    const response = await sendMessage('get_settings');
    currentSettings = response?.settings || {};
  } catch (error) {
    console.error('Failed to load settings:', error);
    currentSettings = {};
  }

  // Populate form
  document.getElementById('settings-language').value = currentSettings.language || 'ja';
  document.getElementById('settings-delay').value = currentSettings.default_delay_ms || 0;
  document.getElementById('settings-history-max').value = currentSettings.history_max_count || 100;
  document.getElementById('settings-encryption').checked = currentSettings.encryption_enabled || false;
  document.getElementById('settings-show-hidden').checked = currentSettings.show_hidden_fields || false;
  document.getElementById('settings-auto-detect').checked = currentSettings.auto_detect_fields !== false;

  // Show modal
  document.getElementById('settings-modal').classList.remove('hidden');
}

/**
 * Close settings modal
 */
function closeSettingsModal() {
  document.getElementById('settings-modal').classList.add('hidden');
  currentSettings = null;
}

/**
 * Save settings from modal
 */
async function saveSettingsFromModal() {
  const settings = {
    language: document.getElementById('settings-language').value,
    default_delay_ms: parseInt(document.getElementById('settings-delay').value, 10) || 0,
    history_max_count: parseInt(document.getElementById('settings-history-max').value, 10) || 100,
    encryption_enabled: document.getElementById('settings-encryption').checked,
    show_hidden_fields: document.getElementById('settings-show-hidden').checked,
    auto_detect_fields: document.getElementById('settings-auto-detect').checked
  };

  try {
    await sendMessage('save_settings', { settings });

    // Update locale if changed
    if (settings.language !== currentLocale) {
      setLocale(settings.language);
    }

    closeSettingsModal();
    showResult(true, '設定を保存しました');
  } catch (error) {
    console.error('Failed to save settings:', error);
    showResult(false, '保存に失敗しました: ' + error.message);
  }
}

/**
 * Clear history
 */
async function clearHistory() {
  showConfirmDialog(
    '履歴クリア',
    'すべての入力履歴を削除しますか？この操作は取り消せません。',
    async () => {
      try {
        await sendMessage('clear_history');
        showResult(true, '履歴をクリアしました');
      } catch (error) {
        console.error('Failed to clear history:', error);
        showResult(false, 'クリアに失敗しました: ' + error.message);
      }
    }
  );
}

// =============================================================================
// Templates Functions (Task 13.6)
// =============================================================================

/**
 * Open templates modal
 */
async function openTemplatesModal() {
  try {
    const response = await sendMessage('get_templates');
    const templates = response?.templates || [];
    renderTemplatesList(templates);
  } catch (error) {
    console.error('Failed to load templates:', error);
    renderTemplatesList([]);
  }

  document.getElementById('templates-modal').classList.remove('hidden');
}

/**
 * Close templates modal
 */
function closeTemplatesModal() {
  document.getElementById('templates-modal').classList.add('hidden');
}

/**
 * Render templates list
 */
function renderTemplatesList(templates) {
  const listEl = document.getElementById('templates-list');

  if (!templates || templates.length === 0) {
    listEl.innerHTML = '<div class="history-empty">テンプレートがありません</div>';
    return;
  }

  listEl.innerHTML = templates.map(template => `
    <div class="template-item" data-id="${template.id}">
      <div class="template-item-name">${escapeHtml(template.name)}</div>
      <div class="template-item-desc">${escapeHtml(template.description || '')}</div>
    </div>
  `).join('');

  listEl.querySelectorAll('.template-item').forEach(item => {
    item.addEventListener('click', () => createFromTemplate(item.dataset.id));
  });
}

/**
 * Create dataset from template
 */
async function createFromTemplate(templateId) {
  const name = prompt('新しいデータセットの名前を入力してください:');
  if (!name) return;

  try {
    const response = await sendMessage('create_from_template', {
      templateId,
      name
    });

    if (response?.success) {
      allDatasets.push(response.dataset);
      applySearchAndSort();
      closeTemplatesModal();
      showResult(true, 'テンプレートからデータセットを作成しました');
    } else {
      showResult(false, response?.error || '作成に失敗しました');
    }
  } catch (error) {
    console.error('Failed to create from template:', error);
    showResult(false, '作成に失敗しました: ' + error.message);
  }
}

// =============================================================================
// History Functions (Task 13.7)
// =============================================================================

/**
 * Open history modal
 */
async function openHistoryModal() {
  try {
    const response = await sendMessage('get_history', { limit: 50 });
    renderHistoryList(response?.history || []);
  } catch (error) {
    console.error('Failed to load history:', error);
    renderHistoryList([]);
  }

  document.getElementById('history-modal').classList.remove('hidden');
}

/**
 * Close history modal
 */
function closeHistoryModal() {
  document.getElementById('history-modal').classList.add('hidden');
}

/**
 * Render history list
 */
function renderHistoryList(history) {
  const listEl = document.getElementById('history-list');

  if (!history || history.length === 0) {
    listEl.innerHTML = '<div class="history-empty">履歴がありません</div>';
    return;
  }

  listEl.innerHTML = history.map(item => {
    const date = new Date(item.timestamp);
    const timeStr = date.toLocaleString('ja-JP');

    return `
      <div class="history-item">
        <div class="history-item-header">
          <span class="history-item-url">${escapeHtml(item.url || '(URL不明)')}</span>
          <span class="history-item-time">${timeStr}</span>
        </div>
        <div class="history-item-details">
          ${item.success_count || 0}件入力、${item.skip_count || 0}件スキップ
        </div>
      </div>
    `;
  }).join('');
}

// =============================================================================
// Import/Export Functions (Task 13.10)
// =============================================================================

let importData = null;

/**
 * Open import/export modal
 */
function openImportExportModal() {
  importData = null;
  document.getElementById('import-preview').classList.add('hidden');
  document.getElementById('import-export-modal').classList.remove('hidden');
}

/**
 * Close import/export modal
 */
function closeImportExportModal() {
  document.getElementById('import-export-modal').classList.add('hidden');
  importData = null;
}

/**
 * Export data
 */
function exportData() {
  const format = document.querySelector('input[name="export-format"]:checked')?.value || 'json';
  const content = exportDatasets(allDatasets, format);

  if (!content) {
    showResult(false, 'エクスポートに失敗しました');
    return;
  }

  // Download file
  const blob = new Blob([content], { type: format === 'json' ? 'application/json' : 'text/csv' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `qa-form-filler-data.${format}`;
  a.click();
  URL.revokeObjectURL(url);

  showResult(true, 'エクスポートしました');
}

/**
 * Handle file import
 */
function handleImportFile(file) {
  const reader = new FileReader();
  reader.onload = (e) => {
    const content = e.target?.result;
    if (typeof content !== 'string') return;

    const format = file.name.endsWith('.csv') ? 'csv' : 'json';
    const result = parseImportFile(content, format);

    if (result.error) {
      showResult(false, 'インポートファイルの解析に失敗しました: ' + result.error);
      return;
    }

    importData = result;
    const previewText = document.getElementById('import-preview-text');
    previewText.textContent = `${result.datasets?.length || 0}件のデータセットを検出しました`;
    document.getElementById('import-preview').classList.remove('hidden');
  };
  reader.readAsText(file);
}

/**
 * Confirm import
 */
async function confirmImport() {
  if (!importData?.datasets) return;

  for (const dataset of importData.datasets) {
    try {
      await sendMessage('save_dataset', { dataset });
      allDatasets.push(dataset);
    } catch (error) {
      console.error('Failed to import dataset:', error);
    }
  }

  applySearchAndSort();
  closeImportExportModal();
  showResult(true, `${importData.datasets.length}件のデータセットをインポートしました`);
}

// =============================================================================
// Onboarding Functions (Task 13.8)
// =============================================================================

let onboardingSteps = [];
let currentOnboardingStep = 0;

/**
 * Show onboarding if needed
 */
async function checkOnboarding() {
  try {
    const response = await sendMessage('get_settings');
    if (!response?.settings?.onboarding_completed) {
      showOnboarding();
    }
  } catch (error) {
    console.error('Failed to check onboarding:', error);
  }
}

/**
 * Show onboarding modal
 */
function showOnboarding() {
  onboardingSteps = getOnboardingSteps();
  currentOnboardingStep = 0;
  renderOnboardingStep();
  document.getElementById('onboarding-modal').classList.remove('hidden');
}

/**
 * Render current onboarding step
 */
function renderOnboardingStep() {
  const step = onboardingSteps[currentOnboardingStep];
  if (!step) return;

  const stepEl = document.getElementById('onboarding-step');
  stepEl.innerHTML = `
    <div class="icon-large">${step.icon || '📋'}</div>
    <h4>${escapeHtml(step.title)}</h4>
    <p>${escapeHtml(step.description)}</p>
  `;

  // Update indicators
  const indicatorsEl = document.getElementById('onboarding-indicators');
  indicatorsEl.innerHTML = onboardingSteps.map((_, i) =>
    `<div class="onboarding-indicator ${i === currentOnboardingStep ? 'active' : ''}"></div>`
  ).join('');

  // Update button text
  const nextBtn = document.getElementById('onboarding-next');
  nextBtn.textContent = currentOnboardingStep === onboardingSteps.length - 1 ? '始める' : '次へ';
}

/**
 * Next onboarding step
 */
function nextOnboardingStep() {
  if (currentOnboardingStep < onboardingSteps.length - 1) {
    currentOnboardingStep++;
    renderOnboardingStep();
  } else {
    completeOnboarding();
  }
}

/**
 * Skip/complete onboarding
 */
async function completeOnboarding() {
  try {
    await sendMessage('save_settings', {
      settings: { onboarding_completed: true }
    });
  } catch (error) {
    console.error('Failed to save onboarding state:', error);
  }

  document.getElementById('onboarding-modal').classList.add('hidden');
}

// =============================================================================
// Password Functions (Task 13.9)
// =============================================================================

let passwordCallback = null;
let passwordMode = 'unlock'; // 'unlock', 'setup', 'change'

/**
 * Show password modal
 */
function showPasswordModal(mode, callback) {
  passwordMode = mode;
  passwordCallback = callback;

  const title = document.getElementById('password-modal-title');
  const confirmGroup = document.getElementById('password-confirm-group');

  switch (mode) {
    case 'setup':
      title.textContent = 'パスワード設定';
      confirmGroup.classList.remove('hidden');
      break;
    case 'change':
      title.textContent = 'パスワード変更';
      confirmGroup.classList.remove('hidden');
      break;
    default:
      title.textContent = 'パスワード入力';
      confirmGroup.classList.add('hidden');
  }

  document.getElementById('password-input').value = '';
  document.getElementById('password-confirm').value = '';
  document.getElementById('password-error').textContent = '';
  document.getElementById('password-modal').classList.remove('hidden');
  document.getElementById('password-input').focus();
}

/**
 * Close password modal
 */
function closePasswordModal() {
  document.getElementById('password-modal').classList.add('hidden');
  passwordCallback = null;
}

/**
 * Submit password
 */
function submitPassword() {
  const password = document.getElementById('password-input').value;
  const confirm = document.getElementById('password-confirm').value;
  const errorEl = document.getElementById('password-error');

  if (!password) {
    errorEl.textContent = 'パスワードを入力してください';
    return;
  }

  if ((passwordMode === 'setup' || passwordMode === 'change') && password !== confirm) {
    errorEl.textContent = 'パスワードが一致しません';
    return;
  }

  if (passwordCallback) {
    passwordCallback(password);
  }

  closePasswordModal();
}

// =============================================================================
// Additional Event Listeners Setup
// =============================================================================

/**
 * Setup additional modal event listeners
 */
function setupAdditionalEventListeners() {
  // Header buttons
  document.getElementById('history-btn')?.addEventListener('click', openHistoryModal);
  document.getElementById('templates-btn')?.addEventListener('click', openTemplatesModal);
  document.getElementById('import-export-btn')?.addEventListener('click', openImportExportModal);

  // Templates modal
  document.getElementById('templates-modal-close')?.addEventListener('click', closeTemplatesModal);
  document.getElementById('templates-modal-close-btn')?.addEventListener('click', closeTemplatesModal);

  // History modal
  document.getElementById('history-modal-close')?.addEventListener('click', closeHistoryModal);
  document.getElementById('history-modal-close-btn')?.addEventListener('click', closeHistoryModal);
  document.getElementById('history-clear-btn')?.addEventListener('click', clearHistory);

  // Import/Export modal
  document.getElementById('import-export-modal-close')?.addEventListener('click', closeImportExportModal);
  document.getElementById('import-export-modal-close-btn')?.addEventListener('click', closeImportExportModal);
  document.getElementById('export-btn')?.addEventListener('click', exportData);
  document.getElementById('import-file-btn')?.addEventListener('click', () => {
    document.getElementById('import-file-input')?.click();
  });
  document.getElementById('import-file-input')?.addEventListener('change', (e) => {
    const file = e.target?.files?.[0];
    if (file) handleImportFile(file);
  });
  document.getElementById('import-confirm-btn')?.addEventListener('click', confirmImport);

  // Dropzone
  const dropzone = document.getElementById('import-dropzone');
  if (dropzone) {
    dropzone.addEventListener('dragover', (e) => {
      e.preventDefault();
      dropzone.classList.add('dragover');
    });
    dropzone.addEventListener('dragleave', () => {
      dropzone.classList.remove('dragover');
    });
    dropzone.addEventListener('drop', (e) => {
      e.preventDefault();
      dropzone.classList.remove('dragover');
      const file = e.dataTransfer?.files?.[0];
      if (file) handleImportFile(file);
    });
  }

  // Onboarding modal
  document.getElementById('onboarding-skip')?.addEventListener('click', completeOnboarding);
  document.getElementById('onboarding-next')?.addEventListener('click', nextOnboardingStep);

  // Password modal
  document.getElementById('password-cancel')?.addEventListener('click', closePasswordModal);
  document.getElementById('password-submit')?.addEventListener('click', submitPassword);
}

// =============================================================================
// Global Error Handling (Task 16.5)
// =============================================================================

/**
 * Setup global error handlers for unexpected errors
 */
function setupGlobalErrorHandlers() {
  // Handle uncaught exceptions
  window.addEventListener('error', (event) => {
    logError(ErrorType.UNEXPECTED, event.error || event.message, {
      filename: event.filename,
      lineno: event.lineno,
      colno: event.colno
    });

    // Don't show error UI for recoverable errors
    console.warn('[QA Form Filler] Uncaught error occurred. Check console for details.');

    // Prevent default browser error handling (but still log)
    event.preventDefault();
  });

  // Handle unhandled promise rejections
  window.addEventListener('unhandledrejection', (event) => {
    logError(ErrorType.UNEXPECTED, event.reason || 'Unhandled promise rejection', {
      type: 'unhandledrejection'
    });

    console.warn('[QA Form Filler] Unhandled promise rejection. Check console for details.');

    // Prevent default browser error handling
    event.preventDefault();
  });

  console.log('[QA Form Filler] Global error handlers initialized');
}

/**
 * Safely execute an async function with error handling
 * @param {Function} fn - The async function to execute
 * @param {string} context - Context description for error logging
 * @param {any} defaultValue - Default value to return on error
 * @returns {Promise<any>} Result of the function or default value
 */
async function safeExecute(fn, context, defaultValue = null) {
  try {
    return await fn();
  } catch (error) {
    logError(ErrorType.UNEXPECTED, error, { context });
    return defaultValue;
  }
}

/**
 * Safely execute a synchronous function with error handling
 * @param {Function} fn - The function to execute
 * @param {string} context - Context description for error logging
 * @param {any} defaultValue - Default value to return on error
 * @returns {any} Result of the function or default value
 */
function safeExecuteSync(fn, context, defaultValue = null) {
  try {
    return fn();
  } catch (error) {
    logError(ErrorType.UNEXPECTED, error, { context });
    return defaultValue;
  }
}

// Start initialization when DOM is ready
document.addEventListener('DOMContentLoaded', init);
