//! Popup WASM Module
//!
//! This module provides the WASM interface for the Popup UI.
//! It includes functions for:
//! - i18n (internationalization)
//! - Dataset operations (validation, duplication, template creation)
//! - Mapping suggestions
//! - Filtering and sorting
//! - Import/Export operations
//! - Onboarding

use qa_form_filler_core::generator::{DatasetGenerator, GenerationResult};
use qa_form_filler_core::i18n::{I18nService, Locale};
use qa_form_filler_core::mapping::MappingService;
use qa_form_filler_core::models::{DataSet, DetectedField, FieldValue};
use qa_form_filler_core::parser::{
    export_csv, export_json, import_csv, import_json, process_duplicates, DuplicateStrategy,
    ExportOptions,
};
#[cfg(test)]
use qa_form_filler_core::parser::ImportResult;
use qa_form_filler_core::Validate;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

thread_local! {
    static I18N_SERVICE: RefCell<I18nService> = RefCell::new(I18nService::new());
}

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

// =============================================================================
// Initialization
// =============================================================================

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

// =============================================================================
// i18n Functions
// =============================================================================

/// Set the current locale
///
/// # Arguments
/// * `locale` - The locale string ("ja" or "en")
#[wasm_bindgen]
pub fn set_locale(locale: &str) {
    if let Some(l) = Locale::from_str(locale) {
        I18N_SERVICE.with(|service| {
            service.borrow_mut().set_locale(l);
        });
    }
}

/// Get the current locale
///
/// # Returns
/// The current locale string ("ja" or "en")
#[wasm_bindgen]
pub fn get_locale() -> String {
    I18N_SERVICE.with(|service| service.borrow().get_locale().as_str().to_string())
}

/// Translate a key with optional parameters
///
/// # Arguments
/// * `key` - The translation key
/// * `params_json` - Optional JSON string with parameters (e.g., `{"name": "Test"}`)
///
/// # Returns
/// The translated string
#[wasm_bindgen]
pub fn t(key: &str, params_json: Option<String>) -> String {
    I18N_SERVICE.with(|service| {
        let params: Option<HashMap<String, String>> =
            params_json.and_then(|json| serde_json::from_str(&json).ok());
        service.borrow().t(key, params.as_ref())
    })
}

// =============================================================================
// Dataset Validation
// =============================================================================

/// Result of dataset validation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
}

/// Validate a dataset
///
/// # Arguments
/// * `dataset_json` - JSON string representing the dataset
///
/// # Returns
/// JSON string with validation result
#[wasm_bindgen]
pub fn validate_dataset(dataset_json: &str) -> String {
    let result = match serde_json::from_str::<DataSet>(dataset_json) {
        Ok(dataset) => {
            let errors = dataset.validate();
            JsValidationResult {
                is_valid: errors.is_empty(),
                errors: errors.iter().map(|e| e.to_string()).collect(),
            }
        }
        Err(e) => JsValidationResult {
            is_valid: false,
            errors: vec![format!("JSON parse error: {}", e)],
        },
    };

    serde_json::to_string(&result)
        .unwrap_or_else(|_| r#"{"is_valid":false,"errors":["Serialization error"]}"#.to_string())
}

// =============================================================================
// Dataset Operations
// =============================================================================

/// Create a new dataset from a template
///
/// # Arguments
/// * `template_json` - JSON string of the template dataset
/// * `new_name` - Name for the new dataset
///
/// # Returns
/// JSON string with the new dataset
#[wasm_bindgen]
pub fn create_dataset_from_template(template_json: &str, new_name: &str) -> String {
    match serde_json::from_str::<DataSet>(template_json) {
        Ok(template) => {
            let new_dataset = template.duplicate(new_name.to_string());
            serde_json::to_string(&new_dataset)
                .unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        Err(e) => format!(r#"{{"error":"JSON parse error: {}"}}"#, e),
    }
}

/// Duplicate an existing dataset
///
/// # Arguments
/// * `dataset_json` - JSON string of the dataset to duplicate
///
/// # Returns
/// JSON string with the duplicated dataset (name appended with " - コピー")
#[wasm_bindgen]
pub fn duplicate_dataset(dataset_json: &str) -> String {
    match serde_json::from_str::<DataSet>(dataset_json) {
        Ok(dataset) => {
            let new_name = format!("{} - コピー", dataset.name);
            let duplicated = dataset.duplicate(new_name);
            serde_json::to_string(&duplicated)
                .unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        Err(e) => format!(r#"{{"error":"JSON parse error: {}"}}"#, e),
    }
}

// =============================================================================
// Mapping Suggestions
// =============================================================================

/// Get mapping suggestions between detected fields and dataset fields
///
/// # Arguments
/// * `detected_fields_json` - JSON string of detected fields array
/// * `dataset_fields_json` - JSON string of dataset fields array
///
/// # Returns
/// JSON string with array of suggested mappings
#[wasm_bindgen]
pub fn get_mapping_suggestions(detected_fields_json: &str, dataset_fields_json: &str) -> String {
    let detected: Result<Vec<DetectedField>, _> = serde_json::from_str(detected_fields_json);
    let fields: Result<Vec<FieldValue>, _> = serde_json::from_str(dataset_fields_json);

    match (detected, fields) {
        (Ok(detected), Ok(fields)) => {
            let suggestions = MappingService::suggest_mappings(&detected, &fields);
            serde_json::to_string(&suggestions)
                .unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        (Err(e), _) => format!(r#"{{"error":"Detected fields parse error: {}"}}"#, e),
        (_, Err(e)) => format!(r#"{{"error":"Dataset fields parse error: {}"}}"#, e),
    }
}

// =============================================================================
// Filtering and Sorting
// =============================================================================

/// Filter datasets by name query and tags
///
/// # Arguments
/// * `datasets_json` - JSON string of datasets array
/// * `query` - Search query for name (case-insensitive)
/// * `tags_json` - JSON string of tags array to filter by (empty array means no tag filter)
///
/// # Returns
/// JSON string with filtered datasets array
#[wasm_bindgen]
pub fn filter_datasets(datasets_json: &str, query: &str, tags_json: &str) -> String {
    let datasets: Result<Vec<DataSet>, _> = serde_json::from_str(datasets_json);
    let tags: Result<Vec<String>, _> = serde_json::from_str(tags_json);

    match (datasets, tags) {
        (Ok(datasets), Ok(tags)) => {
            let query_lower = query.to_lowercase();
            let filtered: Vec<&DataSet> = datasets
                .iter()
                .filter(|d| {
                    let name_match =
                        query.is_empty() || d.name.to_lowercase().contains(&query_lower);
                    let tag_match = tags.is_empty() || tags.iter().all(|t| d.tags.contains(t));
                    name_match && tag_match
                })
                .collect();

            serde_json::to_string(&filtered)
                .unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        (Err(e), _) => format!(r#"{{"error":"Datasets parse error: {}"}}"#, e),
        (_, Err(e)) => format!(r#"{{"error":"Tags parse error: {}"}}"#, e),
    }
}

/// Sort order
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    Name,
    UpdatedAt,
    CreatedAt,
}

/// Sort datasets
///
/// # Arguments
/// * `datasets_json` - JSON string of datasets array
/// * `sort_by` - Sort field ("name", "updated_at", or "created_at")
/// * `ascending` - Sort order (true for ascending, false for descending)
///
/// # Returns
/// JSON string with sorted datasets array
#[wasm_bindgen]
pub fn sort_datasets(datasets_json: &str, sort_by: &str, ascending: bool) -> String {
    let datasets: Result<Vec<DataSet>, _> = serde_json::from_str(datasets_json);

    match datasets {
        Ok(mut datasets) => {
            datasets.sort_by(|a, b| {
                let cmp = match sort_by {
                    "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    "updated_at" => a.updated_at.cmp(&b.updated_at),
                    "created_at" => a.created_at.cmp(&b.created_at),
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                };

                if ascending {
                    cmp
                } else {
                    cmp.reverse()
                }
            });

            serde_json::to_string(&datasets)
                .unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        Err(e) => format!(r#"{{"error":"Datasets parse error: {}"}}"#, e),
    }
}

// =============================================================================
// Import/Export Functions
// =============================================================================

/// Export options for JS
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsExportOptions {
    #[serde(default)]
    pub exclude_sensitive: bool,
    #[serde(default)]
    pub include_mappings: bool,
}

/// Export datasets to the specified format
///
/// # Arguments
/// * `datasets_json` - JSON string of datasets array
/// * `format` - Export format ("json" or "csv")
/// * `options_json` - JSON string with export options
///
/// # Returns
/// Exported content string
#[wasm_bindgen]
pub fn export_datasets(datasets_json: &str, format: &str, options_json: &str) -> String {
    let datasets: Result<Vec<DataSet>, _> = serde_json::from_str(datasets_json);
    let options: Result<JsExportOptions, _> = serde_json::from_str(options_json);

    match (datasets, options) {
        (Ok(datasets), Ok(opts)) => {
            let export_opts = ExportOptions {
                exclude_sensitive: opts.exclude_sensitive,
                include_mappings: opts.include_mappings,
            };

            match format.to_lowercase().as_str() {
                "json" => export_json(&datasets, &export_opts),
                "csv" => export_csv(&datasets, &export_opts),
                _ => format!(r#"{{"error":"Unknown format: {}"}}"#, format),
            }
        }
        (Err(e), _) => format!(r#"{{"error":"Datasets parse error: {}"}}"#, e),
        (_, Err(e)) => format!(r#"{{"error":"Options parse error: {}"}}"#, e),
    }
}

/// Parse an import file and return the result
///
/// # Arguments
/// * `content` - File content string
/// * `format` - Import format ("json" or "csv")
///
/// # Returns
/// JSON string with import result (datasets and warnings) or error
#[wasm_bindgen]
pub fn parse_import_file(content: &str, format: &str) -> String {
    let result = match format.to_lowercase().as_str() {
        "json" => import_json(content),
        "csv" => import_csv(content),
        _ => return format!(r#"{{"error":"Unknown format: {}"}}"#, format),
    };

    match result {
        Ok(import_result) => serde_json::to_string(&import_result)
            .unwrap_or_else(|e| format!(r#"{{"error":"Serialization error: {}"}}"#, e)),
        Err(e) => format!(r#"{{"error":"{}"}}"#, e),
    }
}

/// Process imported datasets with duplicate handling
///
/// # Arguments
/// * `imported_json` - JSON string of imported datasets array
/// * `existing_json` - JSON string of existing datasets array
/// * `strategy` - Duplicate strategy ("overwrite", "skip", or "rename")
///
/// # Returns
/// JSON string with processed import result
#[wasm_bindgen]
pub fn handle_import_duplicates(
    imported_json: &str,
    existing_json: &str,
    strategy: &str,
) -> String {
    let imported: Result<Vec<DataSet>, _> = serde_json::from_str(imported_json);
    let existing: Result<Vec<DataSet>, _> = serde_json::from_str(existing_json);

    let dup_strategy = match strategy.to_lowercase().as_str() {
        "overwrite" => DuplicateStrategy::Overwrite,
        "skip" => DuplicateStrategy::Skip,
        "rename" => DuplicateStrategy::Rename,
        _ => DuplicateStrategy::Rename,
    };

    match (imported, existing) {
        (Ok(imported), Ok(existing)) => {
            let result = process_duplicates(imported, &existing, dup_strategy);
            serde_json::to_string(&result).unwrap_or_else(|e| format!(r#"{{"error":"{}"}}"#, e))
        }
        (Err(e), _) => format!(r#"{{"error":"Imported datasets parse error: {}"}}"#, e),
        (_, Err(e)) => format!(r#"{{"error":"Existing datasets parse error: {}"}}"#, e),
    }
}

// =============================================================================
// Onboarding
// =============================================================================

/// A single onboarding step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingStep {
    pub id: String,
    pub title_key: String,
    pub description_key: String,
    pub image_path: Option<String>,
}

/// Get onboarding steps
///
/// # Returns
/// JSON string with array of onboarding steps
#[wasm_bindgen]
pub fn get_onboarding_steps() -> String {
    let steps = vec![
        OnboardingStep {
            id: "welcome".to_string(),
            title_key: "onboarding.welcome.title".to_string(),
            description_key: "onboarding.welcome.description".to_string(),
            image_path: None,
        },
        OnboardingStep {
            id: "step1".to_string(),
            title_key: "onboarding.step1.title".to_string(),
            description_key: "onboarding.step1.description".to_string(),
            image_path: Some("images/onboarding/step1.png".to_string()),
        },
        OnboardingStep {
            id: "step2".to_string(),
            title_key: "onboarding.step2.title".to_string(),
            description_key: "onboarding.step2.description".to_string(),
            image_path: Some("images/onboarding/step2.png".to_string()),
        },
        OnboardingStep {
            id: "step3".to_string(),
            title_key: "onboarding.step3.title".to_string(),
            description_key: "onboarding.step3.description".to_string(),
            image_path: Some("images/onboarding/step3.png".to_string()),
        },
    ];

    serde_json::to_string(&steps).unwrap_or_else(|_| "[]".to_string())
}

// =============================================================================
// Dataset Auto-Generation
// =============================================================================

/// Generate dataset fields from detected form fields
///
/// # Arguments
/// * `detected_fields_json` - JSON string of detected fields array
/// * `locale` - Locale string ("ja" or "en")
///
/// # Returns
/// JSON string with GenerationResult containing:
/// - fields: Array of GeneratedField objects
/// - excluded_count: Number of excluded system/hidden fields
/// - errors: Array of error messages
#[wasm_bindgen]
pub fn generate_dataset_fields(detected_fields_json: &str, locale: &str) -> String {
    // Parse detected fields
    let detected: Result<Vec<DetectedField>, _> = serde_json::from_str(detected_fields_json);

    match detected {
        Ok(fields) => {
            // Parse locale
            let locale_enum = Locale::from_str(locale).unwrap_or(Locale::Ja);

            // Generate fields
            let result = DatasetGenerator::generate(fields, locale_enum);

            // Serialize result
            serde_json::to_string(&result)
                .unwrap_or_else(|e| format!(r#"{{"error":"Serialization error: {}","fields":[],"excluded_count":0,"errors":[]}}"#, e))
        }
        Err(e) => {
            // Return error result
            let error_result = GenerationResult {
                fields: vec![],
                excluded_count: 0,
                errors: vec![format!("JSON parse error: {}", e)],
            };
            serde_json::to_string(&error_result)
                .unwrap_or_else(|_| r#"{"error":"Fatal error","fields":[],"excluded_count":0,"errors":[]}"#.to_string())
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_version() {
        let version = get_version();
        assert!(!version.is_empty());
        assert!(version.starts_with("1."));
    }

    #[test]
    fn test_get_locale_default() {
        set_locale("ja");
        let locale = get_locale();
        assert_eq!(locale, "ja");
    }

    #[test]
    fn test_set_locale() {
        set_locale("en");
        assert_eq!(get_locale(), "en");
        set_locale("ja");
        assert_eq!(get_locale(), "ja");
    }

    #[test]
    fn test_set_locale_invalid() {
        set_locale("ja");
        set_locale("invalid");
        assert_eq!(get_locale(), "ja");
    }

    #[test]
    fn test_translate_simple() {
        set_locale("ja");
        let result = t("common.save", None);
        assert_eq!(result, "保存");
    }

    #[test]
    fn test_translate_with_params() {
        set_locale("ja");
        let params = r#"{"name":"テスト"}"#.to_string();
        let result = t("popup.dataset.delete_confirm", Some(params));
        assert_eq!(result, "「テスト」を削除しますか？");
    }

    #[test]
    fn test_translate_fallback() {
        set_locale("ja");
        let result = t("nonexistent.key", None);
        assert_eq!(result, "nonexistent.key");
    }

    #[test]
    fn test_translate_english() {
        set_locale("en");
        let result = t("common.save", None);
        assert_eq!(result, "Save");
    }

    #[test]
    fn test_validate_dataset_valid() {
        let dataset_json = r#"{"id":"test-id","name":"Valid Dataset","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}"#;
        let result = validate_dataset(dataset_json);
        let validation: JsValidationResult = serde_json::from_str(&result).unwrap();
        assert!(validation.is_valid);
        assert!(validation.errors.is_empty());
    }

    #[test]
    fn test_validate_dataset_empty_name() {
        let dataset_json = r#"{"id":"test-id","name":"","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}"#;
        let result = validate_dataset(dataset_json);
        let validation: JsValidationResult = serde_json::from_str(&result).unwrap();
        assert!(!validation.is_valid);
        assert!(validation.errors.iter().any(|e| e.contains("required")));
    }

    #[test]
    fn test_validate_dataset_invalid_json() {
        let result = validate_dataset("invalid json");
        let validation: JsValidationResult = serde_json::from_str(&result).unwrap();
        assert!(!validation.is_valid);
        assert!(validation.errors.iter().any(|e| e.contains("parse error")));
    }

    #[test]
    fn test_create_dataset_from_template() {
        let template_json = r#"{"id":"template-id","name":"Template","description":"A template","fields":[{"id":"field-1","label":"Email","value":{"type":"static","value":"test@example.com"},"field_type":"email"}],"tags":["test"],"is_template":true,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}"#;
        let result = create_dataset_from_template(template_json, "New Dataset");
        let new_dataset: DataSet = serde_json::from_str(&result).unwrap();
        assert_eq!(new_dataset.name, "New Dataset");
        assert_ne!(new_dataset.id, "template-id");
        assert_eq!(new_dataset.fields.len(), 1);
        assert!(!new_dataset.is_template);
    }

    #[test]
    fn test_duplicate_dataset() {
        let dataset_json = r#"{"id":"original-id","name":"Original","description":"Original dataset","fields":[],"tags":["tag1"],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}"#;
        let result = duplicate_dataset(dataset_json);
        let duplicated: DataSet = serde_json::from_str(&result).unwrap();
        assert_eq!(duplicated.name, "Original - コピー");
        assert_ne!(duplicated.id, "original-id");
        assert_eq!(duplicated.tags, vec!["tag1"]);
    }

    #[test]
    fn test_filter_datasets_by_name() {
        let datasets_json = r#"[{"id":"1","name":"Test Dataset","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"Other","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = filter_datasets(datasets_json, "test", "[]");
        let filtered: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "Test Dataset");
    }

    #[test]
    fn test_filter_datasets_by_tags() {
        let datasets_json = r#"[{"id":"1","name":"Dataset A","description":null,"fields":[],"tags":["tag1","tag2"],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"Dataset B","description":null,"fields":[],"tags":["tag1"],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = filter_datasets(datasets_json, "", r#"["tag1","tag2"]"#);
        let filtered: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "Dataset A");
    }

    #[test]
    fn test_filter_datasets_no_filter() {
        let datasets_json = r#"[{"id":"1","name":"A","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"B","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = filter_datasets(datasets_json, "", "[]");
        let filtered: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_sort_datasets_by_name_asc() {
        let datasets_json = r#"[{"id":"1","name":"Zebra","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"Alpha","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = sort_datasets(datasets_json, "name", true);
        let sorted: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(sorted[0].name, "Alpha");
        assert_eq!(sorted[1].name, "Zebra");
    }

    #[test]
    fn test_sort_datasets_by_name_desc() {
        let datasets_json = r#"[{"id":"1","name":"Alpha","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"Zebra","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = sort_datasets(datasets_json, "name", false);
        let sorted: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(sorted[0].name, "Zebra");
        assert_eq!(sorted[1].name, "Alpha");
    }

    #[test]
    fn test_sort_datasets_by_updated_at() {
        let datasets_json = r#"[{"id":"1","name":"Old","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"},{"id":"2","name":"New","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-12-01T00:00:00Z"}]"#;
        let result = sort_datasets(datasets_json, "updated_at", false);
        let sorted: Vec<DataSet> = serde_json::from_str(&result).unwrap();
        assert_eq!(sorted[0].name, "New");
        assert_eq!(sorted[1].name, "Old");
    }

    #[test]
    fn test_get_mapping_suggestions() {
        let detected_json = r##"[{"temp_id":"temp-1","tag_name":"input","input_type":"email","name":"email","id":null,"placeholder":null,"label_text":null,"autocomplete":null,"is_hidden":false,"css_selector":"#temp-1"}]"##;
        let fields_json = r#"[{"id":"field-1","label":"email","value":{"type":"static","value":"test@example.com"},"field_type":"email"}]"#;
        let result = get_mapping_suggestions(detected_json, fields_json);
        assert!(result.contains("temp-1"));
        assert!(result.contains("field-1"));
    }

    #[test]
    fn test_export_datasets_json() {
        let datasets_json = r#"[{"id":"1","name":"Test","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let options_json = r#"{"exclude_sensitive":false,"include_mappings":false}"#;
        let result = export_datasets(datasets_json, "json", options_json);
        assert!(result.contains("Test"));
        assert!(result.contains("version"));
    }

    #[test]
    fn test_export_datasets_csv() {
        let datasets_json = r#"[{"id":"1","name":"Test","description":null,"fields":[{"id":"f1","label":"Email","value":{"type":"static","value":"test@example.com"},"field_type":"email"}],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let options_json = r#"{"exclude_sensitive":false}"#;
        let result = export_datasets(datasets_json, "csv", options_json);
        assert!(result.contains("dataset_name"));
        assert!(result.contains("Test"));
        assert!(result.contains("Email"));
    }

    #[test]
    fn test_parse_import_file_json() {
        let content = r#"{"version":"1.0","datasets":[{"id":"1","name":"Imported","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]}"#;
        let result = parse_import_file(content, "json");
        assert!(result.contains("Imported"));
        assert!(!result.contains("error"));
    }

    #[test]
    fn test_handle_import_duplicates_rename() {
        let imported_json = r#"[{"id":"1","name":"Same Name","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let existing_json = r#"[{"id":"2","name":"Same Name","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = handle_import_duplicates(imported_json, existing_json, "rename");
        assert!(result.contains("インポート"));
        assert!(result.contains("warnings"));
    }

    #[test]
    fn test_handle_import_duplicates_skip() {
        let imported_json = r#"[{"id":"1","name":"Same Name","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let existing_json = r#"[{"id":"2","name":"Same Name","description":null,"fields":[],"tags":[],"is_template":false,"created_at":"2025-01-01T00:00:00Z","updated_at":"2025-01-01T00:00:00Z"}]"#;
        let result = handle_import_duplicates(imported_json, existing_json, "skip");
        let import_result: ImportResult = serde_json::from_str(&result).unwrap();
        assert!(import_result.datasets.is_empty());
        assert!(!import_result.warnings.is_empty());
    }

    #[test]
    fn test_get_onboarding_steps() {
        let result = get_onboarding_steps();
        let steps: Vec<OnboardingStep> = serde_json::from_str(&result).unwrap();
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].id, "welcome");
        assert!(steps[0].title_key.contains("onboarding"));
        assert!(steps[1].image_path.is_some());
    }

    #[test]
    fn test_onboarding_translation_keys_exist() {
        set_locale("ja");
        let result = get_onboarding_steps();
        let steps: Vec<OnboardingStep> = serde_json::from_str(&result).unwrap();
        for step in steps {
            let title = t(&step.title_key, None);
            let desc = t(&step.description_key, None);
            assert_ne!(title, step.title_key);
            assert_ne!(desc, step.description_key);
        }
    }

    // =========================================================================
    // Dataset Auto-Generation Tests
    // =========================================================================

    #[test]
    fn test_generate_dataset_fields_basic() {
        let detected_json = r##"[
            {"temp_id":"t1","tag_name":"input","input_type":"email","name":"email","id":null,"placeholder":null,"label_text":"メールアドレス","autocomplete":null,"is_hidden":false,"css_selector":"#email"},
            {"temp_id":"t2","tag_name":"input","input_type":"password","name":"password","id":null,"placeholder":null,"label_text":"パスワード","autocomplete":null,"is_hidden":false,"css_selector":"#password"}
        ]"##;

        let result = generate_dataset_fields(detected_json, "ja");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert_eq!(generation_result.fields.len(), 2);
        assert_eq!(generation_result.excluded_count, 0);
        assert!(generation_result.errors.is_empty());
        assert_eq!(generation_result.fields[0].field_value.label, "メールアドレス");
        assert_eq!(generation_result.fields[1].field_value.label, "パスワード");
    }

    #[test]
    fn test_generate_dataset_fields_excludes_hidden() {
        let detected_json = r##"[
            {"temp_id":"t1","tag_name":"input","input_type":"text","name":"name","id":null,"placeholder":null,"label_text":"Name","autocomplete":null,"is_hidden":false,"css_selector":"#name"},
            {"temp_id":"t2","tag_name":"input","input_type":"hidden","name":"csrf","id":null,"placeholder":null,"label_text":null,"autocomplete":null,"is_hidden":false,"css_selector":"#csrf"},
            {"temp_id":"t3","tag_name":"input","input_type":"submit","name":null,"id":null,"placeholder":null,"label_text":null,"autocomplete":null,"is_hidden":false,"css_selector":"#submit"}
        ]"##;

        let result = generate_dataset_fields(detected_json, "en");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert_eq!(generation_result.fields.len(), 1);
        assert_eq!(generation_result.excluded_count, 2);
        assert_eq!(generation_result.fields[0].field_value.label, "Name");
    }

    #[test]
    fn test_generate_dataset_fields_with_autocomplete() {
        let detected_json = r##"[
            {"temp_id":"t1","tag_name":"input","input_type":"email","name":null,"id":null,"placeholder":null,"label_text":null,"autocomplete":"email","is_hidden":false,"css_selector":"#email"}
        ]"##;

        let result = generate_dataset_fields(detected_json, "ja");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert_eq!(generation_result.fields.len(), 1);
        assert_eq!(generation_result.fields[0].field_value.label, "メールアドレス");
        assert_eq!(generation_result.fields[0].label_source, "autocomplete");
    }

    #[test]
    fn test_generate_dataset_fields_empty_input() {
        let result = generate_dataset_fields("[]", "ja");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert!(generation_result.fields.is_empty());
        assert_eq!(generation_result.excluded_count, 0);
    }

    #[test]
    fn test_generate_dataset_fields_invalid_json() {
        let result = generate_dataset_fields("invalid json", "ja");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert!(generation_result.fields.is_empty());
        assert!(!generation_result.errors.is_empty());
        assert!(generation_result.errors[0].contains("parse error"));
    }

    #[test]
    fn test_generate_dataset_fields_locale_en() {
        let detected_json = r##"[
            {"temp_id":"t1","tag_name":"input","input_type":"tel","name":null,"id":null,"placeholder":null,"label_text":null,"autocomplete":"tel","is_hidden":false,"css_selector":"#tel"}
        ]"##;

        let result = generate_dataset_fields(detected_json, "en");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert_eq!(generation_result.fields[0].field_value.label, "Phone Number");
    }

    #[test]
    fn test_generate_dataset_fields_checkbox_default_value() {
        let detected_json = r##"[
            {"temp_id":"t1","tag_name":"input","input_type":"checkbox","name":"agree","id":null,"placeholder":null,"label_text":"同意する","autocomplete":null,"is_hidden":false,"css_selector":"#agree"}
        ]"##;

        let result = generate_dataset_fields(detected_json, "ja");
        let generation_result: GenerationResult = serde_json::from_str(&result).unwrap();

        assert_eq!(generation_result.fields.len(), 1);
        // Check that checkbox has "false" as default value
        let field = &generation_result.fields[0].field_value;
        if let qa_form_filler_core::models::FieldValueType::Static { value } = &field.value {
            assert_eq!(value, "false");
        } else {
            panic!("Expected static value");
        }
    }
}
