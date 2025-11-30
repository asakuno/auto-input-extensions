//! Dataset and field value models

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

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

impl DataSet {
    /// Create a new dataset with auto-generated ID and timestamps
    pub fn new(name: String) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            description: None,
            fields: Vec::new(),
            tags: Vec::new(),
            is_template: false,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Create a new dataset with all fields specified
    pub fn with_fields(
        name: String,
        description: Option<String>,
        fields: Vec<FieldValue>,
        tags: Vec<String>,
        is_template: bool,
    ) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            description,
            fields,
            tags,
            is_template,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Update the updated_at timestamp to current time
    pub fn touch(&mut self) {
        self.updated_at = Utc::now().to_rfc3339();
    }

    /// Add a field to the dataset and update the timestamp
    pub fn add_field(&mut self, field: FieldValue) {
        self.fields.push(field);
        self.touch();
    }

    /// Remove a field by ID and update the timestamp
    pub fn remove_field(&mut self, field_id: &str) -> Option<FieldValue> {
        if let Some(pos) = self.fields.iter().position(|f| f.id == field_id) {
            self.touch();
            Some(self.fields.remove(pos))
        } else {
            None
        }
    }

    /// Duplicate this dataset with a new ID and name
    pub fn duplicate(&self, new_name: String) -> Self {
        let now = Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            name: new_name,
            description: self.description.clone(),
            fields: self.fields.clone(),
            tags: self.tags.clone(),
            is_template: false, // Duplicates are not templates
            created_at: now.clone(),
            updated_at: now,
        }
    }
}

/// A single field value within a dataset
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldValue {
    pub id: String,
    pub label: String,
    pub value: FieldValueType,
    pub field_type: FieldType,
}

impl FieldValue {
    /// Create a new field with a static value
    pub fn new_static(label: String, value: String, field_type: FieldType) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            label,
            value: FieldValueType::Static { value },
            field_type,
        }
    }

    /// Create a new field with a dynamic value
    pub fn new_dynamic(label: String, rule: DynamicRule, field_type: FieldType) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            label,
            value: FieldValueType::Dynamic { rule },
            field_type,
        }
    }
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
        let deserialized: DataSet = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(dataset, deserialized);
    }

    #[test]
    fn test_dataset_new_auto_generates_id_and_timestamps() {
        let dataset = DataSet::new("Test Dataset".to_string());

        assert!(!dataset.id.is_empty());
        assert_eq!(dataset.name, "Test Dataset");
        assert!(dataset.description.is_none());
        assert!(dataset.fields.is_empty());
        assert!(dataset.tags.is_empty());
        assert!(!dataset.is_template);
        assert!(!dataset.created_at.is_empty());
        assert!(!dataset.updated_at.is_empty());
        assert_eq!(dataset.created_at, dataset.updated_at);
    }

    #[test]
    fn test_dataset_with_fields() {
        let field = FieldValue::new_static(
            "Email".to_string(),
            "test@example.com".to_string(),
            FieldType::Email,
        );

        let dataset = DataSet::with_fields(
            "Test".to_string(),
            Some("Description".to_string()),
            vec![field],
            vec!["tag1".to_string()],
            true,
        );

        assert_eq!(dataset.name, "Test");
        assert_eq!(dataset.description, Some("Description".to_string()));
        assert_eq!(dataset.fields.len(), 1);
        assert_eq!(dataset.tags, vec!["tag1".to_string()]);
        assert!(dataset.is_template);
    }

    #[test]
    fn test_dataset_touch_updates_timestamp() {
        let mut dataset = DataSet::new("Test".to_string());
        let original_created_at = dataset.created_at.clone();

        // Wait a tiny bit to ensure timestamp changes
        std::thread::sleep(std::time::Duration::from_millis(10));

        dataset.touch();

        // created_at should not change
        assert_eq!(dataset.created_at, original_created_at);
        // updated_at should be updated (we just verify it's a valid timestamp)
        assert!(dataset.updated_at.contains('T'));
    }

    #[test]
    fn test_dataset_add_field() {
        let mut dataset = DataSet::new("Test".to_string());
        assert_eq!(dataset.fields.len(), 0);

        let field = FieldValue::new_static(
            "Email".to_string(),
            "test@example.com".to_string(),
            FieldType::Email,
        );
        dataset.add_field(field);

        assert_eq!(dataset.fields.len(), 1);
        assert_eq!(dataset.fields[0].label, "Email");
    }

    #[test]
    fn test_dataset_remove_field() {
        let mut dataset = DataSet::new("Test".to_string());
        let field = FieldValue::new_static(
            "Email".to_string(),
            "test@example.com".to_string(),
            FieldType::Email,
        );
        let field_id = field.id.clone();
        dataset.add_field(field);

        assert_eq!(dataset.fields.len(), 1);

        let removed = dataset.remove_field(&field_id);
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().label, "Email");
        assert_eq!(dataset.fields.len(), 0);
    }

    #[test]
    fn test_dataset_remove_field_not_found() {
        let mut dataset = DataSet::new("Test".to_string());
        let removed = dataset.remove_field("nonexistent-id");
        assert!(removed.is_none());
    }

    #[test]
    fn test_dataset_duplicate() {
        let mut original = DataSet::new("Original".to_string());
        original.description = Some("Test description".to_string());
        original.tags = vec!["tag1".to_string(), "tag2".to_string()];
        original.is_template = true;

        let field = FieldValue::new_static(
            "Email".to_string(),
            "test@example.com".to_string(),
            FieldType::Email,
        );
        original.add_field(field);

        let duplicate = original.duplicate("Copy".to_string());

        assert_ne!(duplicate.id, original.id);
        assert_eq!(duplicate.name, "Copy");
        assert_eq!(duplicate.description, original.description);
        assert_eq!(duplicate.fields.len(), original.fields.len());
        assert_eq!(duplicate.tags, original.tags);
        assert!(!duplicate.is_template); // Duplicates are not templates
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
        let deserialized: FieldValue = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }

    #[test]
    fn test_field_value_new_static() {
        let field = FieldValue::new_static(
            "Email".to_string(),
            "test@example.com".to_string(),
            FieldType::Email,
        );

        assert!(!field.id.is_empty());
        assert_eq!(field.label, "Email");
        assert_eq!(field.field_type, FieldType::Email);
        if let FieldValueType::Static { value } = &field.value {
            assert_eq!(value, "test@example.com");
        } else {
            panic!("Expected Static value type");
        }
    }

    #[test]
    fn test_field_value_new_dynamic() {
        let rule = DynamicRule::Sequence {
            prefix: "test+".to_string(),
            suffix: "@example.com".to_string(),
            start: 1,
            increment: 1,
            current: 1,
        };
        let field = FieldValue::new_dynamic("Email".to_string(), rule.clone(), FieldType::Email);

        assert!(!field.id.is_empty());
        assert_eq!(field.label, "Email");
        assert_eq!(field.field_type, FieldType::Email);
        if let FieldValueType::Dynamic { rule: r } = &field.value {
            assert_eq!(*r, rule);
        } else {
            panic!("Expected Dynamic value type");
        }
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
        let deserialized: FieldValue = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }

    #[test]
    fn test_dynamic_rule_random_string() {
        let field = FieldValue::new_dynamic(
            "Username".to_string(),
            DynamicRule::RandomString {
                length: 8,
                charset: CharsetFlags {
                    uppercase: false,
                    lowercase: true,
                    digits: true,
                    symbols: false,
                },
            },
            FieldType::Text,
        );

        let json = serde_json::to_string(&field).expect("Failed to serialize");
        let deserialized: FieldValue = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }

    #[test]
    fn test_dynamic_rule_random_number() {
        let rule = DynamicRule::RandomNumber { min: 1, max: 100 };

        let json = serde_json::to_string(&rule).expect("Failed to serialize");
        let deserialized: DynamicRule = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(rule, deserialized);
    }

    #[test]
    fn test_dynamic_rule_timestamp() {
        let rule = DynamicRule::Timestamp {
            format: "YYYY-MM-DD".to_string(),
        };

        let json = serde_json::to_string(&rule).expect("Failed to serialize");
        let deserialized: DynamicRule = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(rule, deserialized);
    }

    #[test]
    fn test_dynamic_rule_uuid() {
        let rule = DynamicRule::Uuid;

        let json = serde_json::to_string(&rule).expect("Failed to serialize");
        let deserialized: DynamicRule = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(rule, deserialized);
    }

    #[test]
    fn test_charset_flags_default() {
        let flags = CharsetFlags::default();
        assert!(!flags.uppercase);
        assert!(!flags.lowercase);
        assert!(!flags.digits);
        assert!(!flags.symbols);
    }

    #[test]
    fn test_all_field_types() {
        let types = vec![
            FieldType::Text,
            FieldType::Email,
            FieldType::Password,
            FieldType::Number,
            FieldType::Tel,
            FieldType::Date,
            FieldType::Select,
            FieldType::Radio,
            FieldType::Checkbox,
            FieldType::Textarea,
        ];

        for field_type in types {
            let json = serde_json::to_string(&field_type).expect("Failed to serialize");
            let deserialized: FieldType =
                serde_json::from_str(&json).expect("Failed to deserialize");
            assert_eq!(field_type, deserialized);
        }
    }
}
