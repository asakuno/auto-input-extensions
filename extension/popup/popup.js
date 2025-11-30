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

/**
 * Initialize the WASM module
 */
async function initWasm() {
  try {
    // Import the WASM module
    const wasm = await import('../wasm/popup_wasm.js');
    await wasm.default();
    wasmModule = wasm;
    return true;
  } catch (error) {
    console.error('Failed to initialize WASM:', error);
    return false;
  }
}

/**
 * Send a message to the Service Worker
 */
async function sendMessage(action, payload = {}) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendMessage({ action, ...payload }, (response) => {
      if (chrome.runtime.lastError) {
        reject(new Error(chrome.runtime.lastError.message));
      } else {
        resolve(response);
      }
    });
  });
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
    listEl.innerHTML = '<div class="empty-state">データセットがありません</div>';
    return;
  }

  listEl.innerHTML = datasets.map(dataset => `
    <div class="dataset-item ${dataset.id === selectedId ? 'selected' : ''}"
         data-id="${dataset.id}">
      <div class="dataset-item-name">${escapeHtml(dataset.name)}</div>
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

  // Add click handlers
  listEl.querySelectorAll('.dataset-item').forEach(item => {
    item.addEventListener('click', () => selectDataset(item.dataset.id));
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
 * Show error
 */
function showError(message) {
  document.getElementById('loading').classList.add('hidden');
  document.getElementById('content').classList.add('hidden');
  document.getElementById('error-container').classList.remove('hidden');
  document.getElementById('error-message').textContent = message;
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
 * Initialize event listeners
 */
function setupEventListeners() {
  // Retry button
  document.getElementById('retry-btn').addEventListener('click', init);

  // New dataset button
  document.getElementById('new-dataset-btn').addEventListener('click', () => {
    // TODO: Open dataset creation modal
    console.log('New dataset');
  });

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
    // TODO: Open mapping modal
    console.log('Open mapping');
  });

  // Settings button
  document.getElementById('settings-btn').addEventListener('click', () => {
    // TODO: Open settings modal
    console.log('Open settings');
  });
}

/**
 * Main initialization
 */
async function init() {
  showLoading();
  setupEventListeners();

  // Initialize WASM
  const wasmLoaded = await initWasm();

  if (!wasmLoaded) {
    showError('拡張機能の読み込みに失敗しました。ページを再読み込みしてください。');
    return;
  }

  // Get version from WASM
  try {
    const version = wasmModule.get_version();
    document.getElementById('version').textContent = `v${version}`;
  } catch (e) {
    console.warn('Could not get version:', e);
  }

  // Get current URL
  try {
    const url = await getCurrentTabUrl();
    document.getElementById('current-url').textContent = url || '(不明)';
  } catch (e) {
    document.getElementById('current-url').textContent = '(取得失敗)';
  }

  // Load datasets
  try {
    const response = await sendMessage('get_datasets');
    renderDatasetList(response?.datasets || []);
  } catch (error) {
    console.error('Failed to load datasets:', error);
    renderDatasetList([]);
  }

  // Detect fields
  try {
    const response = await sendMessage('detect_fields');
    document.getElementById('detected-fields-count').textContent =
      response?.fields?.length || 0;
  } catch (error) {
    console.error('Failed to detect fields:', error);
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

// Start initialization when DOM is ready
document.addEventListener('DOMContentLoaded', init);
