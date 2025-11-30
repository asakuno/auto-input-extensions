//! Site mapping models

use serde::{Deserialize, Serialize};

/// Mapping configuration for a specific site/URL
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SiteMapping {
    pub id: String,
    pub url_pattern: String,
    pub dataset_id: String,
    pub mappings: Vec<FieldMapping>,
    pub created_at: String,
    pub updated_at: String,
}

/// Mapping between a dataset field and a DOM element
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldMapping {
    pub field_value_id: String,
    pub selector: FieldSelector,
}

/// Methods to identify a DOM element
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldSelector {
    Css {
        value: String,
    },
    Xpath {
        value: String,
    },
    Attributes {
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        label_text: Option<String>,
    },
}

/// Information about a detected form field
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetectedField {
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

/// Suggested mapping between detected field and dataset field
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SuggestedMapping {
    pub detected_field_id: String,
    pub field_value_id: String,
    pub confidence: f64,
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_site_mapping_serialization() {
        let mapping = SiteMapping {
            id: "mapping-1".to_string(),
            url_pattern: "https://example.com/*".to_string(),
            dataset_id: "dataset-1".to_string(),
            mappings: vec![],
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&mapping).expect("Failed to serialize");
        let deserialized: SiteMapping = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(mapping, deserialized);
    }

    #[test]
    fn test_field_selector_css() {
        let selector = FieldSelector::Css {
            value: "#email-input".to_string(),
        };

        let json = serde_json::to_string(&selector).expect("Failed to serialize");
        assert!(json.contains("css"));

        let deserialized: FieldSelector =
            serde_json::from_str(&json).expect("Failed to deserialize");
        assert_eq!(selector, deserialized);
    }

    #[test]
    fn test_field_selector_attributes() {
        let selector = FieldSelector::Attributes {
            name: Some("email".to_string()),
            id: None,
            placeholder: Some("Enter email".to_string()),
            label_text: None,
        };

        let json = serde_json::to_string(&selector).expect("Failed to serialize");
        let deserialized: FieldSelector =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(selector, deserialized);
    }

    #[test]
    fn test_detected_field_serialization() {
        let field = DetectedField {
            temp_id: "temp-1".to_string(),
            tag_name: "input".to_string(),
            input_type: "email".to_string(),
            name: Some("email".to_string()),
            id: Some("email-field".to_string()),
            placeholder: Some("Enter your email".to_string()),
            label_text: Some("Email Address".to_string()),
            autocomplete: Some("email".to_string()),
            is_hidden: false,
            css_selector: "#email-field".to_string(),
        };

        let json = serde_json::to_string(&field).expect("Failed to serialize");
        let deserialized: DetectedField =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(field, deserialized);
    }
}
