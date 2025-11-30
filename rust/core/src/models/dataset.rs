//! Dataset and field value models

use serde::{Deserialize, Serialize};

/// A collection of field values for form filling
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DataSet {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub fields: Vec<FieldValue>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub is_template: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// A single field value within a dataset
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldValue {
    pub id: String,
    pub label: String,
    pub value: FieldValueType,
    pub field_type: FieldType,
}

/// The type of value - either static or dynamically generated
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldValueType {
    Static { value: String },
    Dynamic { rule: DynamicRule },
}

/// Rules for generating dynamic values
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DynamicRule {
    Sequence {
        prefix: String,
        suffix: String,
        start: i64,
        increment: i64,
        current: i64,
    },
    RandomString {
        length: u32,
        charset: CharsetFlags,
    },
    RandomNumber {
        min: i64,
        max: i64,
    },
    Timestamp {
        format: String,
    },
    Uuid,
}

/// Flags for random string character set
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct CharsetFlags {
    #[serde(default)]
    pub uppercase: bool,
    #[serde(default)]
    pub lowercase: bool,
    #[serde(default)]
    pub digits: bool,
    #[serde(default)]
    pub symbols: bool,
}

/// Supported field types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Email,
    Password,
    Number,
    Tel,
    Date,
    Select,
    Radio,
    Checkbox,
    Textarea,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dataset_serialization_roundtrip() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Test Dataset".to_string(),
            description: Some("A test dataset".to_string()),
            fields: vec![],
            tags: vec!["test".to_string()],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&dataset).expect("Failed to serialize");
        let deserialized: DataSet =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(dataset, deserialized);
    }

    #[test]
    fn test_field_value_static() {
        let field = FieldValue {
            id: "field-1".to_string(),
            label: "Email".to_string(),
            value: FieldValueType::Static {
                value: "test@example.com".to_string(),
            },
            field_type: FieldType::Email,
        };

        let json = serde_json::to_string(&field).expect("Failed to serialize");
        let deserialized: FieldValue =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }

    #[test]
    fn test_field_value_dynamic_sequence() {
        let field = FieldValue {
            id: "field-2".to_string(),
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
        };

        let json = serde_json::to_string(&field).expect("Failed to serialize");
        let deserialized: FieldValue =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }

    #[test]
    fn test_charset_flags_default() {
        let flags = CharsetFlags::default();
        assert!(!flags.uppercase);
        assert!(!flags.lowercase);
        assert!(!flags.digits);
        assert!(!flags.symbols);
    }
}
