/**
 * Content Script JavaScript Bridge
 *
 * This module provides the thin JavaScript bridge for DOM operations
 * and communicating with the content-wasm module.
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
 */
async function fillForm(instructions, defaultDelayMs = 0) {
  let successCount = 0;
  let skipCount = 0;
  const results = [];

  for (const instruction of instructions) {
    const result = await fillField(instruction, instruction.delay_ms || defaultDelayMs);
    results.push({
      selector: instruction.selector,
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
        const fields = scanFormFields();
        return { fields };

      case 'fill_form':
        if (!message.instructions) {
          return { error: 'No instructions provided' };
        }
        const fillResult = await fillForm(message.instructions, message.delayMs || 0);
        return fillResult;

      case 'ping':
        return { status: 'ok', initialized: isInitialized };

      default:
        return { error: `Unknown action: ${message.action}` };
    }
  };

  handleMessage().then(sendResponse);
  return true; // Keep the message channel open for async response
});

// Initialize on load
initWasm().catch(console.error);

console.log('[QA Form Filler] Content Script loaded');
