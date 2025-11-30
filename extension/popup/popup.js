/**
 * Popup UI JavaScript Bridge
 *
 * This module provides the thin JavaScript bridge between the Popup UI
 * and the popup-wasm module.
 */

// WASM module reference
let wasmModule = null;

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

// Start initialization when DOM is ready
document.addEventListener('DOMContentLoaded', init);
