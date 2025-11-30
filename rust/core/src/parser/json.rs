//! JSON import/export functionality
//!
//! JSON format preserves all data including:
//! - Dataset metadata (name, description, tags, timestamps)
//! - Field values with their types
//! - Dynamic rules with all parameters

use crate::models::{DataSet, FieldType, FieldValue, FieldValueType};
use super::{ExportOptions, ImportError, ImportResult};
use serde::{Deserialize, Serialize};

/// Export container for JSON format
#[derive(Debug, Serialize, Deserialize)]
pub struct JsonExportData {
    /// Version of the export format
    pub version: String,
    /// Exported datasets
    pub datasets: Vec<DataSet>,
}

impl JsonExportData {
    /// Current export format version
    pub const CURRENT_VERSION: &'static str = "1.0";

    /// Create a new export container
    pub fn new(datasets: Vec<DataSet>) -> Self {
        Self {
            version: Self::CURRENT_VERSION.to_string(),
            datasets,
        }
    }
}

/// Mask for sensitive values
const SENSITIVE_MASK: &str = "*****";

/// Export datasets to JSON format
///
/// # Arguments
/// * `datasets` - Datasets to export
/// * `options` - Export options (sensitive data handling, etc.)
///
/// # Returns
/// JSON string containing the exported data
pub fn export_json(datasets: &[DataSet], options: &ExportOptions) -> String {
    let processed_datasets = if options.exclude_sensitive {
        datasets
            .iter()
            .map(|ds| mask_sensitive_fields(ds))
            .collect()
    } else {
        datasets.to_vec()
    };

    let export_data = JsonExportData::new(processed_datasets);
    serde_json::to_string_pretty(&export_data).expect("Failed to serialize to JSON")
}

/// Import datasets from JSON format
///
/// # Arguments
/// * `content` - JSON string to parse
///
/// # Returns
/// ImportResult with parsed datasets and any warnings
pub fn import_json(content: &str) -> Result<ImportResult, ImportError> {
    if content.trim().is_empty() {
        return Err(ImportError::EmptyData);
    }

    // Try to parse as export format first
    if let Ok(export_data) = serde_json::from_str::<JsonExportData>(content) {
        let warnings = if export_data.version != JsonExportData::CURRENT_VERSION {
            vec![format!(
                "Imported data version ({}) differs from current ({})",
                export_data.version,
                JsonExportData::CURRENT_VERSION
            )]
        } else {
            vec![]
        };
        return Ok(ImportResult::with_warnings(export_data.datasets, warnings));
    }

    // Try to parse as array of datasets
    if let Ok(datasets) = serde_json::from_str::<Vec<DataSet>>(content) {
        return Ok(ImportResult::new(datasets));
    }

    // Try to parse as single dataset
    if let Ok(dataset) = serde_json::from_str::<DataSet>(content) {
        return Ok(ImportResult::new(vec![dataset]));
    }

    // Parse error - try to get detailed error info
    Err(serde_json::from_str::<JsonExportData>(content).unwrap_err().into())
}

/// Mask sensitive fields in a dataset
fn mask_sensitive_fields(dataset: &DataSet) -> DataSet {
    let masked_fields: Vec<FieldValue> = dataset
        .fields
        .iter()
        .map(|field| {
            if field.field_type == FieldType::Password {
                FieldValue {
                    id: field.id.clone(),
                    label: field.label.clone(),
                    value: FieldValueType::Static {
                        value: SENSITIVE_MASK.to_string(),
                    },
                    field_type: field.field_type.clone(),
                }
            } else {
                field.clone()
            }
        })
        .collect();

    DataSet {
        id: dataset.id.clone(),
        name: dataset.name.clone(),
        description: dataset.description.clone(),
        fields: masked_fields,
        tags: dataset.tags.clone(),
        is_template: dataset.is_template,
        created_at: dataset.created_at.clone(),
        updated_at: dataset.updated_at.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CharsetFlags, DynamicRule};

    fn create_test_dataset() -> DataSet {
        DataSet {
            id: "test-id".to_string(),
            name: "Test Dataset".to_string(),
            description: Some("A test dataset".to_string()),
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
            tags: vec!["test".to_string(), "sample".to_string()],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    fn create_dynamic_dataset() -> DataSet {
        DataSet {
            id: "dynamic-id".to_string(),
            name: "Dynamic Dataset".to_string(),
            description: None,
            fields: vec![
                FieldValue {
                    id: "field-1".to_string(),
                    label: "Email".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Sequence {
                            prefix: "test+".to_string(),
                            suffix: "@example.com".to_string(),
                            start: 1,
                            increment: 1,
                            current: 5,
                        },
                    },
                    field_type: FieldType::Email,
                },
                FieldValue {
                    id: "field-2".to_string(),
                    label: "Username".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::RandomString {
                            length: 8,
                            charset: CharsetFlags {
                                uppercase: false,
                                lowercase: true,
                                digits: true,
                                symbols: false,
                            },
                        },
                    },
                    field_type: FieldType::Text,
                },
            ],
            tags: vec![],
            is_template: true,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    // ========================================
    // Export tests
    // ========================================

    #[test]
    fn test_export_json_basic() {
        let datasets = vec![create_test_dataset()];
        let options = ExportOptions::default();

        let json = export_json(&datasets, &options);

        assert!(json.contains("Test Dataset"));
        assert!(json.contains("test@example.com"));
        assert!(json.contains("secret123")); // Not masked
        assert!(json.contains("\"version\""));
    }

    #[test]
    fn test_export_json_with_sensitive_mask() {
        let datasets = vec![create_test_dataset()];
        let options = ExportOptions {
            exclude_sensitive: true,
            include_mappings: false,
        };

        let json = export_json(&datasets, &options);

        assert!(json.contains("Test Dataset"));
        assert!(json.contains("test@example.com"));
        assert!(!json.contains("secret123")); // Should be masked
        assert!(json.contains("*****"));
    }

    #[test]
    fn test_export_json_dynamic_rules() {
        let datasets = vec![create_dynamic_dataset()];
        let options = ExportOptions::default();

        let json = export_json(&datasets, &options);

        assert!(json.contains("sequence"));
        assert!(json.contains("random_string"));
        assert!(json.contains("prefix"));
        assert!(json.contains("charset"));
    }

    #[test]
    fn test_export_json_multiple_datasets() {
        let datasets = vec![create_test_dataset(), create_dynamic_dataset()];
        let options = ExportOptions::default();

        let json = export_json(&datasets, &options);

        assert!(json.contains("Test Dataset"));
        assert!(json.contains("Dynamic Dataset"));
    }

    #[test]
    fn test_export_json_empty() {
        let datasets: Vec<DataSet> = vec![];
        let options = ExportOptions::default();

        let json = export_json(&datasets, &options);

        assert!(json.contains("\"datasets\": []"));
    }

    // ========================================
    // Import tests
    // ========================================

    #[test]
    fn test_import_json_export_format() {
        let datasets = vec![create_test_dataset()];
        let options = ExportOptions::default();
        let json = export_json(&datasets, &options);

        let result = import_json(&json).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "Test Dataset");
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_import_json_array_format() {
        let dataset = create_test_dataset();
        let json = serde_json::to_string(&vec![dataset]).unwrap();

        let result = import_json(&json).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "Test Dataset");
    }

    #[test]
    fn test_import_json_single_dataset() {
        let dataset = create_test_dataset();
        let json = serde_json::to_string(&dataset).unwrap();

        let result = import_json(&json).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "Test Dataset");
    }

    #[test]
    fn test_import_json_dynamic_rules() {
        let datasets = vec![create_dynamic_dataset()];
        let options = ExportOptions::default();
        let json = export_json(&datasets, &options);

        let result = import_json(&json).unwrap();

        assert_eq!(result.datasets.len(), 1);
        let dataset = &result.datasets[0];

        // Check sequence rule
        if let FieldValueType::Dynamic { rule } = &dataset.fields[0].value {
            if let DynamicRule::Sequence {
                prefix,
                suffix,
                current,
                ..
            } = rule
            {
                assert_eq!(prefix, "test+");
                assert_eq!(suffix, "@example.com");
                assert_eq!(*current, 5);
            } else {
                panic!("Expected Sequence rule");
            }
        } else {
            panic!("Expected Dynamic value type");
        }

        // Check random string rule
        if let FieldValueType::Dynamic { rule } = &dataset.fields[1].value {
            if let DynamicRule::RandomString { length, charset } = rule {
                assert_eq!(*length, 8);
                assert!(charset.lowercase);
                assert!(charset.digits);
                assert!(!charset.uppercase);
                assert!(!charset.symbols);
            } else {
                panic!("Expected RandomString rule");
            }
        } else {
            panic!("Expected Dynamic value type");
        }
    }

    #[test]
    fn test_import_json_roundtrip() {
        let original = vec![create_test_dataset(), create_dynamic_dataset()];
        let options = ExportOptions::default();
        let json = export_json(&original, &options);

        let result = import_json(&json).unwrap();

        assert_eq!(result.datasets.len(), 2);
        assert_eq!(result.datasets[0].name, original[0].name);
        assert_eq!(result.datasets[1].name, original[1].name);
        assert_eq!(result.datasets[0].fields.len(), original[0].fields.len());
        assert_eq!(result.datasets[1].fields.len(), original[1].fields.len());
    }

    #[test]
    fn test_import_json_empty_content() {
        let result = import_json("");

        assert!(matches!(result, Err(ImportError::EmptyData)));
    }

    #[test]
    fn test_import_json_whitespace_only() {
        let result = import_json("   \n\t  ");

        assert!(matches!(result, Err(ImportError::EmptyData)));
    }

    #[test]
    fn test_import_json_invalid_json() {
        let result = import_json("{invalid json}");

        assert!(matches!(result, Err(ImportError::JsonError(_))));
    }

    #[test]
    fn test_import_json_version_warning() {
        let json = r#"{
            "version": "0.9",
            "datasets": []
        }"#;

        let result = import_json(json).unwrap();

        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("version"));
    }

    // ========================================
    // Sensitive data masking tests
    // ========================================

    #[test]
    fn test_mask_sensitive_fields() {
        let dataset = create_test_dataset();
        let masked = mask_sensitive_fields(&dataset);

        // Email should not be masked
        if let FieldValueType::Static { value } = &masked.fields[0].value {
            assert_eq!(value, "test@example.com");
        }

        // Password should be masked
        if let FieldValueType::Static { value } = &masked.fields[1].value {
            assert_eq!(value, SENSITIVE_MASK);
        }
    }

    #[test]
    fn test_mask_sensitive_dynamic_password() {
        // Even dynamic password fields should be masked
        let dataset = DataSet {
            id: "id".to_string(),
            name: "Test".to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Password".to_string(),
                value: FieldValueType::Dynamic {
                    rule: DynamicRule::RandomString {
                        length: 10,
                        charset: CharsetFlags::default(),
                    },
                },
                field_type: FieldType::Password,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let masked = mask_sensitive_fields(&dataset);

        if let FieldValueType::Static { value } = &masked.fields[0].value {
            assert_eq!(value, SENSITIVE_MASK);
        } else {
            panic!("Expected masked password to be static");
        }
    }

    #[test]
    fn test_export_preserves_all_dynamic_rule_types() {
        let dataset = DataSet {
            id: "id".to_string(),
            name: "All Rules".to_string(),
            description: None,
            fields: vec![
                FieldValue {
                    id: "f1".to_string(),
                    label: "Sequence".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Sequence {
                            prefix: "pre".to_string(),
                            suffix: "suf".to_string(),
                            start: 1,
                            increment: 2,
                            current: 3,
                        },
                    },
                    field_type: FieldType::Text,
                },
                FieldValue {
                    id: "f2".to_string(),
                    label: "Random String".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::RandomString {
                            length: 10,
                            charset: CharsetFlags {
                                uppercase: true,
                                lowercase: true,
                                digits: false,
                                symbols: false,
                            },
                        },
                    },
                    field_type: FieldType::Text,
                },
                FieldValue {
                    id: "f3".to_string(),
                    label: "Random Number".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::RandomNumber { min: 1, max: 100 },
                    },
                    field_type: FieldType::Number,
                },
                FieldValue {
                    id: "f4".to_string(),
                    label: "Timestamp".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Timestamp {
                            format: "YYYY-MM-DD".to_string(),
                        },
                    },
                    field_type: FieldType::Date,
                },
                FieldValue {
                    id: "f5".to_string(),
                    label: "UUID".to_string(),
                    value: FieldValueType::Dynamic {
                        rule: DynamicRule::Uuid,
                    },
                    field_type: FieldType::Text,
                },
            ],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let json = export_json(&[dataset], &ExportOptions::default());
        let result = import_json(&json).unwrap();
        let imported = &result.datasets[0];

        // Verify all rules preserved
        assert_eq!(imported.fields.len(), 5);

        // Check each rule type
        if let FieldValueType::Dynamic {
            rule: DynamicRule::Sequence { start, increment, current, .. },
        } = &imported.fields[0].value
        {
            assert_eq!(*start, 1);
            assert_eq!(*increment, 2);
            assert_eq!(*current, 3);
        } else {
            panic!("Expected Sequence");
        }

        if let FieldValueType::Dynamic {
            rule: DynamicRule::RandomString { length, .. },
        } = &imported.fields[1].value
        {
            assert_eq!(*length, 10);
        } else {
            panic!("Expected RandomString");
        }

        if let FieldValueType::Dynamic {
            rule: DynamicRule::RandomNumber { min, max },
        } = &imported.fields[2].value
        {
            assert_eq!(*min, 1);
            assert_eq!(*max, 100);
        } else {
            panic!("Expected RandomNumber");
        }

        if let FieldValueType::Dynamic {
            rule: DynamicRule::Timestamp { format },
        } = &imported.fields[3].value
        {
            assert_eq!(format, "YYYY-MM-DD");
        } else {
            panic!("Expected Timestamp");
        }

        assert!(matches!(
            &imported.fields[4].value,
            FieldValueType::Dynamic {
                rule: DynamicRule::Uuid
            }
        ));
    }
}
