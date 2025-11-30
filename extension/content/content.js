/**
 * Content Script JavaScript Bridge
 *
 * This module provides the thin JavaScript bridge for DOM operations
 * and communicating with the content-wasm module.
 *
 * Responsibilities (JavaScript only):
 * - DOM element scanning and selection
 * - DOM value setting and event dispatching
 * - Message handling with Service Worker
 *
 * Business logic delegated to content-wasm:
 * - Field type classification
 * - Fill instruction processing
 * - Sequence state management
 */

// WASM module reference
let wasmModule = null;
let isInitialized = false;

/**
 * Initialize the WASM module
 */
async function initWasm() {
  if (isInitialized) return true;

  try {
    const wasm = await import(chrome.runtime.getURL('wasm/content_wasm.js'));
    await wasm.default(chrome.runtime.getURL('wasm/content_wasm_bg.wasm'));
    wasmModule = wasm;
    isInitialized = true;
    console.log('[QA Form Filler] Content Script WASM initialized');
    return true;
  } catch (error) {
    console.error('[QA Form Filler] Failed to initialize WASM:', error);
    return false;
  }
}

/**
 * Scan form fields in the current page
 */
function scanFormFields() {
  const elements = document.querySelectorAll('input, select, textarea');
  const fields = [];

  elements.forEach((element, index) => {
    // Skip if inside shadow DOM we can't access
    if (!element.isConnected) return;

    const field = {
      temp_id: `field-${index}`,
      tag_name: element.tagName.toLowerCase(),
      input_type: element.type || '',
      name: element.name || null,
      id: element.id || null,
      placeholder: element.placeholder || null,
      label_text: getLabelText(element),
      autocomplete: element.autocomplete || null,
      is_hidden: isElementHidden(element),
      css_selector: generateSelector(element)
    };

    fields.push(field);
  });

  return fields;
}

/**
 * Get the label text for an element
 */
function getLabelText(element) {
  // Try to find label by 'for' attribute
  if (element.id) {
    const label = document.querySelector(`label[for="${element.id}"]`);
    if (label) return label.textContent.trim();
  }

  // Try to find parent label
  const parentLabel = element.closest('label');
  if (parentLabel) {
    // Get text content excluding the input element's text
    const clone = parentLabel.cloneNode(true);
    const inputs = clone.querySelectorAll('input, select, textarea');
    inputs.forEach(input => input.remove());
    return clone.textContent.trim();
  }

  // Try to find preceding sibling label
  const prevSibling = element.previousElementSibling;
  if (prevSibling?.tagName === 'LABEL') {
    return prevSibling.textContent.trim();
  }

  return null;
}

/**
 * Check if an element is hidden
 */
function isElementHidden(element) {
  if (element.type === 'hidden') return true;
  if (element.hidden) return true;

  const style = window.getComputedStyle(element);
  return style.display === 'none' || style.visibility === 'hidden';
}

/**
 * Generate a CSS selector for an element
 */
function generateSelector(element) {
  // Prefer ID
  if (element.id) {
    return `#${CSS.escape(element.id)}`;
  }

  // Try name attribute
  if (element.name) {
    const selector = `${element.tagName.toLowerCase()}[name="${CSS.escape(element.name)}"]`;
    if (document.querySelectorAll(selector).length === 1) {
      return selector;
    }
  }

  // Build path selector
  const path = [];
  let current = element;

  while (current && current !== document.body) {
    let selector = current.tagName.toLowerCase();

    if (current.id) {
      selector = `#${CSS.escape(current.id)}`;
      path.unshift(selector);
      break;
    }

    // Add nth-child if needed
    const siblings = Array.from(current.parentNode?.children || []);
    const sameTagSiblings = siblings.filter(s => s.tagName === current.tagName);

    if (sameTagSiblings.length > 1) {
      const index = sameTagSiblings.indexOf(current) + 1;
      selector += `:nth-of-type(${index})`;
    }

    path.unshift(selector);
    current = current.parentNode;
  }

  return path.join(' > ');
}

/**
 * Dispatch DOM events for form input (React/Vue/Angular compatible)
 */
function dispatchEvents(element, value) {
  // Focus
  element.dispatchEvent(new FocusEvent('focus', { bubbles: true }));

  // Set value based on element type
  if (element.tagName === 'SELECT') {
    element.value = value;
  } else if (element.type === 'checkbox' || element.type === 'radio') {
    const shouldCheck = value === 'true' || value === 'on' || value === '1' || value === true;
    element.checked = shouldCheck;
  } else {
    // For React, we need to use the native setter
    const nativeInputValueSetter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype, 'value'
    )?.set;
    const nativeTextareaValueSetter = Object.getOwnPropertyDescriptor(
      window.HTMLTextAreaElement.prototype, 'value'
    )?.set;

    if (element.tagName === 'TEXTAREA' && nativeTextareaValueSetter) {
      nativeTextareaValueSetter.call(element, value);
    } else if (nativeInputValueSetter) {
      nativeInputValueSetter.call(element, value);
    } else {
      element.value = value;
    }
  }

  // Input event
  element.dispatchEvent(new InputEvent('input', {
    bubbles: true,
    cancelable: true,
    data: value
  }));

  // Change event
  element.dispatchEvent(new Event('change', { bubbles: true }));

  // Blur
  element.dispatchEvent(new FocusEvent('blur', { bubbles: true }));
}

/**
 * Fill a single field
 */
async function fillField(instruction, delayMs = 0) {
  const { selector, value, action } = instruction;

  try {
    const element = document.querySelector(selector);

    if (!element) {
      return { success: false, reason: 'Element not found' };
    }

    // Add delay if specified
    if (delayMs > 0) {
      await new Promise(resolve => setTimeout(resolve, delayMs));
    }

    switch (action) {
      case 'set_value':
        dispatchEvents(element, value);
        break;

      case 'set_checked':
        dispatchEvents(element, value);
        break;

      case 'select_option':
        // Try to find option by value or text
        let found = false;
        for (const option of element.options) {
          if (option.value === value || option.textContent.trim() === value) {
            element.value = option.value;
            found = true;
            break;
          }
        }
        if (found) {
          element.dispatchEvent(new Event('change', { bubbles: true }));
        } else {
          return { success: false, reason: 'Option not found' };
        }
        break;

      case 'click_radio':
        const radioGroup = document.querySelectorAll(`input[type="radio"][name="${element.name}"]`);
        let radioFound = false;
        for (const radio of radioGroup) {
          if (radio.value === value) {
            radio.checked = true;
            radio.dispatchEvent(new Event('change', { bubbles: true }));
            radioFound = true;
            break;
          }
        }
        if (!radioFound) {
          return { success: false, reason: 'Radio option not found' };
        }
        break;

      default:
        return { success: false, reason: `Unknown action: ${action}` };
    }

    return { success: true };
  } catch (error) {
    console.error('[QA Form Filler] Fill error:', error);
    return { success: false, reason: error.message };
  }
}

/**
 * Fill multiple fields
 * @param {Array} instructions - Fill instructions
 * @param {number} defaultDelayMs - Default delay between fields (0 for maximum speed)
 * @returns {Object} Fill result with success/skip counts and results array
 */
async function fillForm(instructions, defaultDelayMs = 0) {
  let successCount = 0;
  let skipCount = 0;
  const results = [];

  for (let i = 0; i < instructions.length; i++) {
    const instruction = instructions[i];

    // Apply delay between fields (not before the first field)
    if (i > 0 && defaultDelayMs > 0) {
      await new Promise(resolve => setTimeout(resolve, defaultDelayMs));
    }

    const result = await fillField(instruction, 0); // Individual delay already applied above
    results.push({
      selector: instruction.selector,
      field_id: instruction.field_id,
      field_label: instruction.field_label,
      value: instruction.value,
      ...result
    });

    if (result.success) {
      successCount++;
    } else {
      skipCount++;
      console.warn(`[QA Form Filler] Skipped field ${instruction.selector}: ${result.reason}`);
    }
  }

  return { successCount, skipCount, results };
}

/**
 * Message handler
 */
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  const handleMessage = async () => {
    switch (message.action) {
      case 'scan_fields':
        // Use WASM-enhanced field analysis
        const { fields, raw } = await scanFormFieldsWithAnalysis();
        return { fields, raw };

      case 'scan_fields_raw':
        // Return raw fields without WASM analysis (for compatibility)
        const rawFields = scanFormFields();
        return { fields: rawFields };

      case 'fill_form':
        if (!message.instructions) {
          return { error: 'No instructions provided' };
        }
        const fillResult = await fillForm(message.instructions, message.delayMs || 0);
        return fillResult;

      case 'fill_form_wasm':
        // Use WASM-processed fill (preferred method)
        if (!message.fillData) {
          return { error: 'No fill data provided' };
        }
        const wasmFillResult = await executeFillWithWasm(message.fillData, message.delayMs || 0);
        return wasmFillResult;

      case 'ping':
        return { status: 'ok', initialized: isInitialized, wasmLoaded: !!wasmModule };

      case 'get_version':
        if (!wasmModule) {
          await initWasm();
        }
        return { version: wasmModule?.get_version?.() || 'unknown' };

      default:
        return { error: `Unknown action: ${message.action}` };
    }
  };

  handleMessage().then(sendResponse);
  return true; // Keep the message channel open for async response
});

// =============================================================================
// WASM Bridge Functions (delegating to content-wasm)
// =============================================================================

/**
 * Analyze DOM fields using WASM classification
 * @param {Array} elementsInfo - Raw element info from DOM
 * @returns {Array} Analyzed detected fields
 */
async function analyzeFieldsWithWasm(elementsInfo) {
  if (!wasmModule) {
    await initWasm();
  }
  if (!wasmModule) {
    console.warn('[QA Form Filler] WASM not available, returning raw elements');
    return elementsInfo;
  }
  try {
    const result = wasmModule.analyze_fields(JSON.stringify(elementsInfo));
    return JSON.parse(result);
  } catch (e) {
    console.error('[QA Form Filler] Field analysis error:', e);
    return elementsInfo;
  }
}

/**
 * Process fill data using WASM to generate fill instructions
 * @param {Object} fillData - Fill data with mappings and fields
 * @param {Array} detectedFields - Detected fields on page
 * @returns {Array} Fill instructions
 */
async function processFillWithWasm(fillData, detectedFields) {
  if (!wasmModule) {
    await initWasm();
  }
  if (!wasmModule) {
    console.error('[QA Form Filler] WASM required for fill processing');
    return [];
  }
  try {
    const result = wasmModule.process_fill(
      JSON.stringify(fillData),
      JSON.stringify(detectedFields)
    );
    return JSON.parse(result);
  } catch (e) {
    console.error('[QA Form Filler] Fill processing error:', e);
    return [];
  }
}

/**
 * Get sequence updates from last fill operation
 * @returns {Array} Sequence updates
 */
function getSequenceUpdates() {
  if (!wasmModule) return [];
  try {
    const result = wasmModule.get_used_sequences();
    return JSON.parse(result);
  } catch (e) {
    console.error('[QA Form Filler] Sequence updates error:', e);
    return [];
  }
}

/**
 * Scan form fields with WASM analysis
 * @returns {Object} Object containing detected fields
 */
async function scanFormFieldsWithAnalysis() {
  const rawFields = scanFormFields();
  const analyzedFields = await analyzeFieldsWithWasm(rawFields);
  return { fields: analyzedFields, raw: rawFields };
}

/**
 * Execute fill with WASM-processed instructions
 * @param {Object} fillData - Fill data from service worker
 * @param {number} defaultDelayMs - Default delay between fields
 * @returns {Object} Fill result
 */
async function executeFillWithWasm(fillData, defaultDelayMs = 0) {
  // First scan the page for current fields
  const { fields: detectedFields } = await scanFormFieldsWithAnalysis();

  // Process fill data to get instructions
  const instructions = await processFillWithWasm(fillData, detectedFields);

  if (!instructions || instructions.length === 0) {
    return { successCount: 0, skipCount: 0, results: [], error: 'No fill instructions generated' };
  }

  // Execute the fill
  const result = await fillForm(
    instructions.map(inst => ({
      selector: inst.selector,
      value: inst.value,
      action: inst.action,
      delay_ms: inst.delay_ms || defaultDelayMs
    })),
    defaultDelayMs
  );

  // Get sequence updates for storage
  const sequenceUpdates = getSequenceUpdates();

  return {
    ...result,
    sequenceUpdates
  };
}

// Initialize on load
initWasm().catch(console.error);

console.log('[QA Form Filler] Content Script loaded');
