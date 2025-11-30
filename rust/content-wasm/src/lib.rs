//! Content Script WASM Module
//!
//! This module provides the WASM interface for the Content Script.
//! It handles DOM field analysis and form filling operations.

use qa_form_filler_core::{
    generator::DynamicValueGenerator,
    models::{DetectedField, FieldMapping, FieldType, FieldValue, FieldValueType},
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

/// Initialize the WASM module
#[wasm_bindgen]
pub fn init() -> Result<(), JsValue> {
    Ok(())
}

/// Get the module version
#[wasm_bindgen]
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// Thread-local storage for sequence updates during fill operation
thread_local! {
    static SEQUENCE_UPDATES: RefCell<Vec<SequenceUpdate>> = RefCell::new(Vec::new());
}

/// Information about element from JavaScript DOM
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementInfo {
    pub temp_id: String,
    pub tag_name: String,
    pub input_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autocomplete: Option<String>,
    #[serde(default)]
    pub is_hidden: bool,
    pub css_selector: String,
}

/// Data required for filling a form
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FillData {
    pub mappings: Vec<FieldMapping>,
    pub fields: Vec<FieldValue>,
    pub sequence_states: HashMap<String, i64>,
    pub delay_ms: u32,
}

/// Instructions for filling a single field
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FillInstruction {
    pub selector: String,
    pub action: FillAction,
    pub value: String,
    pub delay_ms: u32,
}

/// Types of actions for filling fields
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FillAction {
    SetValue,
    SetChecked,
    SelectOption,
    ClickRadio,
}

/// Sequence state update information
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SequenceUpdate {
    pub field_id: String,
    pub new_value: i64,
}

/// Analyze DOM elements and classify their field types
///
/// # Arguments
/// * `elements_info_json` - JSON array of ElementInfo objects
///
/// # Returns
/// JSON array of DetectedField objects
#[wasm_bindgen]
pub fn analyze_fields(elements_info_json: &str) -> Result<String, JsValue> {
    let elements: Vec<ElementInfo> = serde_json::from_str(elements_info_json)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse elements: {}", e)))?;

    let detected_fields: Vec<DetectedField> = elements
        .into_iter()
        .map(|elem| {
            // Field type classification is available for potential future use
            let _field_type = classify_field_type_internal(
                &elem.tag_name,
                &elem.input_type,
                elem.autocomplete.as_deref(),
            );

            DetectedField {
                temp_id: elem.temp_id,
                tag_name: elem.tag_name,
                input_type: elem.input_type,
                name: elem.name,
                id: elem.id,
                placeholder: elem.placeholder,
                label_text: elem.label_text,
                autocomplete: elem.autocomplete,
                is_hidden: elem.is_hidden,
                css_selector: elem.css_selector,
            }
        })
        .collect();

    serde_json::to_string(&detected_fields)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {}", e)))
}

/// Classify field type based on element attributes
///
/// Classification priority:
/// 1. autocomplete attribute (highest priority)
/// 2. input type attribute
/// 3. tag_name
#[wasm_bindgen]
pub fn classify_field_type(
    tag_name: &str,
    input_type: &str,
    autocomplete: Option<String>,
) -> String {
    let field_type = classify_field_type_internal(tag_name, input_type, autocomplete.as_deref());
    serde_json::to_string(&field_type).unwrap_or_else(|_| "\"text\"".to_string())
}

/// Internal field type classification
fn classify_field_type_internal(
    tag_name: &str,
    input_type: &str,
    autocomplete: Option<&str>,
) -> FieldType {
    // Priority 1: autocomplete attribute (highest priority)
    if let Some(ac) = autocomplete {
        match ac.to_lowercase().as_str() {
            "email" => return FieldType::Email,
            "tel" | "tel-national" => return FieldType::Tel,
            "current-password" | "new-password" => return FieldType::Password,
            "bday" | "bday-day" | "bday-month" | "bday-year" => return FieldType::Date,
            _ => {}
        }
    }

    // Priority 2: tag_name
    match tag_name.to_lowercase().as_str() {
        "select" => FieldType::Select,
        "textarea" => FieldType::Textarea,
        "input" => {
            // Priority 3: input type
            match input_type.to_lowercase().as_str() {
                "email" => FieldType::Email,
                "password" => FieldType::Password,
                "number" => FieldType::Number,
                "tel" => FieldType::Tel,
                "date" | "datetime-local" => FieldType::Date,
                "checkbox" => FieldType::Checkbox,
                "radio" => FieldType::Radio,
                _ => FieldType::Text,
            }
        }
        _ => FieldType::Text,
    }
}

/// Process fill data and generate fill instructions
///
/// # Arguments
/// * `fill_data_json` - JSON string of FillData
/// * `detected_fields_json` - JSON array of DetectedField
///
/// # Returns
/// JSON array of FillInstruction
#[wasm_bindgen]
pub fn process_fill(fill_data_json: &str, detected_fields_json: &str) -> Result<String, JsValue> {
    let fill_data: FillData = serde_json::from_str(fill_data_json)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse fill data: {}", e)))?;

    let detected_fields: Vec<DetectedField> = serde_json::from_str(detected_fields_json)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse detected fields: {}", e)))?;

    // Clear previous sequence updates
    SEQUENCE_UPDATES.with(|updates| {
        updates.borrow_mut().clear();
    });

    let mut instructions = Vec::new();

    for mapping in &fill_data.mappings {
        // Find the field value for this mapping
        let field = fill_data
            .fields
            .iter()
            .find(|f| f.id == mapping.field_value_id);

        if let Some(field) = field {
            // Find the detected field for this mapping's selector (for validation)
            let _detected = detected_fields.iter().find(|d| {
                match &mapping.selector {
                    qa_form_filler_core::models::FieldSelector::Css { value } => {
                        d.css_selector == *value
                    }
                    qa_form_filler_core::models::FieldSelector::Xpath { .. } => {
                        // XPath comparison would be done in JS
                        false
                    }
                    qa_form_filler_core::models::FieldSelector::Attributes {
                        name,
                        id,
                        placeholder,
                        label_text,
                    } => {
                        (name.is_none() || name == &d.name)
                            && (id.is_none() || id == &d.id)
                            && (placeholder.is_none() || placeholder == &d.placeholder)
                            && (label_text.is_none() || label_text == &d.label_text)
                    }
                }
            });

            // Generate the value
            let value = match &field.value {
                FieldValueType::Static { value } => value.clone(),
                FieldValueType::Dynamic { rule } => {
                    let seq_state = fill_data.sequence_states.get(&field.id).copied();
                    match DynamicValueGenerator::generate(rule, seq_state) {
                        Ok(result) => {
                            // Record sequence update if applicable
                            if let Some(new_state) = result.new_sequence_state {
                                SEQUENCE_UPDATES.with(|updates| {
                                    updates.borrow_mut().push(SequenceUpdate {
                                        field_id: field.id.clone(),
                                        new_value: new_state,
                                    });
                                });
                            }
                            result.value
                        }
                        Err(_) => continue, // Skip this field on generation error
                    }
                }
            };

            // Determine the selector string
            let selector = qa_form_filler_core::mapping::MappingService::build_selector_query(
                &mapping.selector,
            );

            if selector.is_empty() {
                continue;
            }

            // Determine the action based on field type
            let action = determine_fill_action(&field.field_type);

            instructions.push(FillInstruction {
                selector,
                action,
                value,
                delay_ms: fill_data.delay_ms,
            });
        }
    }

    serde_json::to_string(&instructions)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize instructions: {}", e)))
}

/// Determine the fill action based on field type
fn determine_fill_action(field_type: &FieldType) -> FillAction {
    match field_type {
        FieldType::Checkbox => FillAction::SetChecked,
        FieldType::Radio => FillAction::ClickRadio,
        FieldType::Select => FillAction::SelectOption,
        _ => FillAction::SetValue,
    }
}

/// Get sequence updates from the last fill operation
///
/// # Returns
/// JSON array of SequenceUpdate
#[wasm_bindgen]
pub fn get_used_sequences() -> String {
    SEQUENCE_UPDATES.with(|updates| {
        let updates = updates.borrow();
        serde_json::to_string(&*updates).unwrap_or_else(|_| "[]".to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use qa_form_filler_core::models::{DynamicRule, FieldSelector};

    #[test]
    fn test_get_version() {
        let version = get_version();
        assert!(!version.is_empty());
        assert!(version.starts_with("1."));
    }

    // ==================== Task 10.1: Field analysis tests ====================

    #[test]
    fn test_classify_field_type_autocomplete_email() {
        let result = classify_field_type_internal("input", "text", Some("email"));
        assert_eq!(result, FieldType::Email);
    }

    #[test]
    fn test_classify_field_type_autocomplete_tel() {
        let result = classify_field_type_internal("input", "text", Some("tel"));
        assert_eq!(result, FieldType::Tel);
    }

    #[test]
    fn test_classify_field_type_autocomplete_password() {
        let result = classify_field_type_internal("input", "text", Some("current-password"));
        assert_eq!(result, FieldType::Password);

        let result = classify_field_type_internal("input", "text", Some("new-password"));
        assert_eq!(result, FieldType::Password);
    }

    #[test]
    fn test_classify_field_type_autocomplete_bday() {
        let result = classify_field_type_internal("input", "text", Some("bday"));
        assert_eq!(result, FieldType::Date);
    }

    #[test]
    fn test_classify_field_type_by_input_type() {
        assert_eq!(
            classify_field_type_internal("input", "email", None),
            FieldType::Email
        );
        assert_eq!(
            classify_field_type_internal("input", "password", None),
            FieldType::Password
        );
        assert_eq!(
            classify_field_type_internal("input", "number", None),
            FieldType::Number
        );
        assert_eq!(
            classify_field_type_internal("input", "tel", None),
            FieldType::Tel
        );
        assert_eq!(
            classify_field_type_internal("input", "date", None),
            FieldType::Date
        );
        assert_eq!(
            classify_field_type_internal("input", "checkbox", None),
            FieldType::Checkbox
        );
        assert_eq!(
            classify_field_type_internal("input", "radio", None),
            FieldType::Radio
        );
    }

    #[test]
    fn test_classify_field_type_by_tag_name() {
        assert_eq!(
            classify_field_type_internal("select", "", None),
            FieldType::Select
        );
        assert_eq!(
            classify_field_type_internal("textarea", "", None),
            FieldType::Textarea
        );
    }

    #[test]
    fn test_classify_field_type_default_text() {
        assert_eq!(
            classify_field_type_internal("input", "text", None),
            FieldType::Text
        );
        assert_eq!(
            classify_field_type_internal("input", "unknown", None),
            FieldType::Text
        );
    }

    #[test]
    fn test_classify_field_type_autocomplete_takes_priority() {
        // autocomplete="email" should override input type="text"
        let result = classify_field_type_internal("input", "text", Some("email"));
        assert_eq!(result, FieldType::Email);

        // autocomplete="tel" should override input type="text"
        let result = classify_field_type_internal("input", "text", Some("tel"));
        assert_eq!(result, FieldType::Tel);
    }

    #[test]
    fn test_analyze_fields_basic() {
        let elements = vec![ElementInfo {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email-field".to_string()),
            placeholder: Some("Enter email".to_string()),
            label_text: Some("Email Address".to_string()),
            autocomplete: Some("email".to_string()),
            is_hidden: false,
            css_selector: "#email-field".to_string(),
        }];

        let json = serde_json::to_string(&elements).unwrap();
        let result = analyze_fields(&json).unwrap();
        let detected: Vec<DetectedField> = serde_json::from_str(&result).unwrap();

        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0].temp_id, "temp-1");
        assert_eq!(detected[0].tag_name, "input");
        assert_eq!(detected[0].autocomplete, Some("email".to_string()));
    }

    #[test]
    fn test_analyze_fields_multiple() {
        let elements = vec![
            ElementInfo {
                temp_id: "temp-1".to_string(),
                tag_name: "input".to_string(),
                input_type: "email".to_string(),
                name: Some("email".to_string()),
                id: None,
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "[name='email']".to_string(),
            },
            ElementInfo {
                temp_id: "temp-2".to_string(),
                tag_name: "input".to_string(),
                input_type: "password".to_string(),
                name: Some("password".to_string()),
                id: None,
                placeholder: None,
                label_text: None,
                autocomplete: Some("current-password".to_string()),
                is_hidden: false,
                css_selector: "[name='password']".to_string(),
            },
            ElementInfo {
                temp_id: "temp-3".to_string(),
                tag_name: "select".to_string(),
                input_type: "".to_string(),
                name: Some("country".to_string()),
                id: None,
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "[name='country']".to_string(),
            },
        ];

        let json = serde_json::to_string(&elements).unwrap();
        let result = analyze_fields(&json).unwrap();
        let detected: Vec<DetectedField> = serde_json::from_str(&result).unwrap();

        assert_eq!(detected.len(), 3);
    }

    #[test]
    fn test_analyze_fields_hidden() {
        let elements = vec![ElementInfo {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "hidden".to_string(),
            name: Some("csrf_token".to_string()),
            id: None,
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: true,
            css_selector: "[name='csrf_token']".to_string(),
        }];

        let json = serde_json::to_string(&elements).unwrap();
        let result = analyze_fields(&json).unwrap();
        let detected: Vec<DetectedField> = serde_json::from_str(&result).unwrap();

        assert_eq!(detected.len(), 1);
        assert!(detected[0].is_hidden);
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn test_analyze_fields_invalid_json() {
        let result = analyze_fields("invalid json");
        assert!(result.is_err());
    }

    // ==================== Task 10.2: Fill processing tests ====================

    #[test]
    fn test_determine_fill_action_text() {
        assert_eq!(determine_fill_action(&FieldType::Text), FillAction::SetValue);
        assert_eq!(
            determine_fill_action(&FieldType::Email),
            FillAction::SetValue
        );
        assert_eq!(
            determine_fill_action(&FieldType::Password),
            FillAction::SetValue
        );
        assert_eq!(
            determine_fill_action(&FieldType::Number),
            FillAction::SetValue
        );
        assert_eq!(determine_fill_action(&FieldType::Tel), FillAction::SetValue);
        assert_eq!(
            determine_fill_action(&FieldType::Date),
            FillAction::SetValue
        );
        assert_eq!(
            determine_fill_action(&FieldType::Textarea),
            FillAction::SetValue
        );
    }

    #[test]
    fn test_determine_fill_action_checkbox() {
        assert_eq!(
            determine_fill_action(&FieldType::Checkbox),
            FillAction::SetChecked
        );
    }

    #[test]
    fn test_determine_fill_action_radio() {
        assert_eq!(
            determine_fill_action(&FieldType::Radio),
            FillAction::ClickRadio
        );
    }

    #[test]
    fn test_determine_fill_action_select() {
        assert_eq!(
            determine_fill_action(&FieldType::Select),
            FillAction::SelectOption
        );
    }

    #[test]
    fn test_process_fill_static_value() {
        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#email".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Static {
                    value: "test@example.com".to_string(),
                },
                field_type: FieldType::Email,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 50,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#email".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].selector, "#email");
        assert_eq!(instructions[0].value, "test@example.com");
        assert_eq!(instructions[0].action, FillAction::SetValue);
        assert_eq!(instructions[0].delay_ms, 50);
    }

    #[test]
    fn test_process_fill_dynamic_sequence() {
        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#email".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::Sequence {
                        prefix: "test+".to_string(),
                        suffix: "@example.com".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    },
                },
                field_type: FieldType::Email,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#email".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].value, "test+1@example.com");
    }

    #[test]
    fn test_process_fill_with_existing_sequence_state() {
        let mut sequence_states = HashMap::new();
        sequence_states.insert("field-1".to_string(), 10i64);

        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#email".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::Sequence {
                        prefix: "user".to_string(),
                        suffix: "".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    },
                },
                field_type: FieldType::Email,
            }],
            sequence_states,
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#email".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].value, "user10");
    }

    #[test]
    fn test_process_fill_checkbox() {
        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#agree".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Agree".to_string(),
                value: FieldValueType::Static {
                    value: "true".to_string(),
                },
                field_type: FieldType::Checkbox,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "checkbox".to_string(),
            name: Some("agree".to_string()),
            id: Some("agree".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#agree".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].action, FillAction::SetChecked);
    }

    #[test]
    fn test_process_fill_select() {
        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#country".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Country".to_string(),
                value: FieldValueType::Static {
                    value: "JP".to_string(),
                },
                field_type: FieldType::Select,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "select".to_string(),
            input_type: "".to_string(),
            name: Some("country".to_string()),
            id: Some("country".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#country".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].action, FillAction::SelectOption);
    }

    #[test]
    fn test_process_fill_radio() {
        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "[name='gender']".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Gender".to_string(),
                value: FieldValueType::Static {
                    value: "male".to_string(),
                },
                field_type: FieldType::Radio,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "radio".to_string(),
            name: Some("gender".to_string()),
            id: None,
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "[name='gender']".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 1);
        assert_eq!(instructions[0].action, FillAction::ClickRadio);
    }

    #[test]
    fn test_process_fill_multiple_fields() {
        let fill_data = FillData {
            mappings: vec![
                FieldMapping {
                    field_value_id: "field-1".to_string(),
                    selector: FieldSelector::Css {
                        value: "#email".to_string(),
                    },
                },
                FieldMapping {
                    field_value_id: "field-2".to_string(),
                    selector: FieldSelector::Css {
                        value: "#password".to_string(),
                    },
                },
            ],
            fields: vec![
                FieldValue {
                    id: "field-1".to_string(),
                    label: "Email".to_string(),
                    value: FieldValueType::Static {
                        value: "test@example.com".to_string(),
                    },
                    field_type: FieldType::Email,
                },
                FieldValue {
                    id: "field-2".to_string(),
                    label: "Password".to_string(),
                    value: FieldValueType::Static {
                        value: "secret123".to_string(),
                    },
                    field_type: FieldType::Password,
                },
            ],
            sequence_states: HashMap::new(),
            delay_ms: 100,
        };

        let detected_fields = vec![
            DetectedField {
                temp_id: "temp-1".to_string(),
                tag_name: "input".to_string(),
                input_type: "email".to_string(),
                name: Some("email".to_string()),
                id: Some("email".to_string()),
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "#email".to_string(),
            },
            DetectedField {
                temp_id: "temp-2".to_string(),
                tag_name: "input".to_string(),
                input_type: "password".to_string(),
                name: Some("password".to_string()),
                id: Some("password".to_string()),
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "#password".to_string(),
            },
        ];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        let result = process_fill(&fill_data_json, &detected_json).unwrap();
        let instructions: Vec<FillInstruction> = serde_json::from_str(&result).unwrap();

        assert_eq!(instructions.len(), 2);
        assert_eq!(instructions[0].value, "test@example.com");
        assert_eq!(instructions[1].value, "secret123");
        assert!(instructions.iter().all(|i| i.delay_ms == 100));
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn test_process_fill_invalid_json() {
        let result = process_fill("invalid", "[]");
        assert!(result.is_err());
    }

    // ==================== Task 10.3: Sequence update tests ====================

    #[test]
    fn test_get_used_sequences_after_fill() {
        // Clear any previous state
        SEQUENCE_UPDATES.with(|updates| {
            updates.borrow_mut().clear();
        });

        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#email".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::Sequence {
                        prefix: "test+".to_string(),
                        suffix: "@example.com".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    },
                },
                field_type: FieldType::Email,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#email".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        // Execute fill
        process_fill(&fill_data_json, &detected_json).unwrap();

        // Get sequence updates
        let updates_json = get_used_sequences();
        let updates: Vec<SequenceUpdate> = serde_json::from_str(&updates_json).unwrap();

        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].field_id, "field-1");
        assert_eq!(updates[0].new_value, 2);
    }

    #[test]
    fn test_get_used_sequences_multiple_sequences() {
        // Clear any previous state
        SEQUENCE_UPDATES.with(|updates| {
            updates.borrow_mut().clear();
        });

        let fill_data = FillData {
            mappings: vec![
                FieldMapping {
                    field_value_id: "field-1".to_string(),
                    selector: FieldSelector::Css {
                        value: "#email".to_string(),
                    },
                },
                FieldMapping {
                    field_value_id: "field-2".to_string(),
                    selector: FieldSelector::Css {
                        value: "#username".to_string(),
                    },
                },
            ],
            fields: vec![
                FieldValue {
                    id: "field-1".to_string(),
                    label: "Email".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Sequence {
                            prefix: "email".to_string(),
                            suffix: "@test.com".to_string(),
                            start: 1,
                            increment: 1,
                            current: 1,
                        },
                    },
                    field_type: FieldType::Email,
                },
                FieldValue {
                    id: "field-2".to_string(),
                    label: "Username".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Sequence {
                            prefix: "user".to_string(),
                            suffix: "".to_string(),
                            start: 100,
                            increment: 10,
                            current: 100,
                        },
                    },
                    field_type: FieldType::Text,
                },
            ],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![
            DetectedField {
                temp_id: "temp-1".to_string(),
                tag_name: "input".to_string(),
                input_type: "email".to_string(),
                name: Some("email".to_string()),
                id: Some("email".to_string()),
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "#email".to_string(),
            },
            DetectedField {
                temp_id: "temp-2".to_string(),
                tag_name: "input".to_string(),
                input_type: "text".to_string(),
                name: Some("username".to_string()),
                id: Some("username".to_string()),
                placeholder: None,
                label_text: None,
                autocomplete: None,
                is_hidden: false,
                css_selector: "#username".to_string(),
            },
        ];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        // Execute fill
        process_fill(&fill_data_json, &detected_json).unwrap();

        // Get sequence updates
        let updates_json = get_used_sequences();
        let updates: Vec<SequenceUpdate> = serde_json::from_str(&updates_json).unwrap();

        assert_eq!(updates.len(), 2);

        let email_update = updates.iter().find(|u| u.field_id == "field-1").unwrap();
        assert_eq!(email_update.new_value, 2);

        let username_update = updates.iter().find(|u| u.field_id == "field-2").unwrap();
        assert_eq!(username_update.new_value, 110);
    }

    #[test]
    fn test_get_used_sequences_no_sequences() {
        // Clear any previous state
        SEQUENCE_UPDATES.with(|updates| {
            updates.borrow_mut().clear();
        });

        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#name".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Name".to_string(),
                value: FieldValueType::Static {
                    value: "John Doe".to_string(),
                },
                field_type: FieldType::Text,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "text".to_string(),
            name: Some("name".to_string()),
            id: Some("name".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#name".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        // Execute fill
        process_fill(&fill_data_json, &detected_json).unwrap();

        // Get sequence updates
        let updates_json = get_used_sequences();
        let updates: Vec<SequenceUpdate> = serde_json::from_str(&updates_json).unwrap();

        assert_eq!(updates.len(), 0);
    }

    #[test]
    fn test_sequence_updates_cleared_on_new_fill() {
        // First fill with sequence
        SEQUENCE_UPDATES.with(|updates| {
            updates.borrow_mut().clear();
        });

        let fill_data = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-1".to_string(),
                selector: FieldSelector::Css {
                    value: "#email".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::Sequence {
                        prefix: "test".to_string(),
                        suffix: "".to_string(),
                        start: 1,
                        increment: 1,
                        current: 1,
                    },
                },
                field_type: FieldType::Email,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields = vec![DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#email".to_string(),
        }];

        let fill_data_json = serde_json::to_string(&fill_data).unwrap();
        let detected_json = serde_json::to_string(&detected_fields).unwrap();

        // First fill
        process_fill(&fill_data_json, &detected_json).unwrap();
        let updates1_json = get_used_sequences();
        let updates1: Vec<SequenceUpdate> = serde_json::from_str(&updates1_json).unwrap();
        assert_eq!(updates1.len(), 1);

        // Second fill with static value (should clear previous updates)
        let fill_data2 = FillData {
            mappings: vec![FieldMapping {
                field_value_id: "field-2".to_string(),
                selector: FieldSelector::Css {
                    value: "#name".to_string(),
                },
            }],
            fields: vec![FieldValue {
                id: "field-2".to_string(),
                label: "Name".to_string(),
                value: FieldValueType::Static {
                    value: "Test".to_string(),
                },
                field_type: FieldType::Text,
            }],
            sequence_states: HashMap::new(),
            delay_ms: 0,
        };

        let detected_fields2 = vec![DetectedField {
            temp_id: "temp-2".to_string(),
            tag_name: "input".to_string(),
            input_type: "text".to_string(),
            name: Some("name".to_string()),
            id: Some("name".to_string()),
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: "#name".to_string(),
        }];

        let fill_data2_json = serde_json::to_string(&fill_data2).unwrap();
        let detected2_json = serde_json::to_string(&detected_fields2).unwrap();

        // Second fill
        process_fill(&fill_data2_json, &detected2_json).unwrap();
        let updates2_json = get_used_sequences();
        let updates2: Vec<SequenceUpdate> = serde_json::from_str(&updates2_json).unwrap();

        // Should be empty because static values don't generate sequence updates
        assert_eq!(updates2.len(), 0);
    }
}
