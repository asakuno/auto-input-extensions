//! Fill history models

use serde::{Deserialize, Serialize};

/// Record of a form fill operation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FillHistory {
    pub id: String,
    pub url: String,
    pub dataset_id: String,
    pub dataset_name: String,
    pub filled_values: Vec<FilledValue>,
    pub success_count: u32,
    pub skip_count: u32,
    pub executed_at: String,
}

/// Details of a single filled field
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FilledValue {
    pub field_label: String,
    pub value: String,
    pub selector: String,
    pub success: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fill_history_serialization() {
        let history = FillHistory {
            id: "history-1".to_string(),
            url: "https://example.com/form".to_string(),
            dataset_id: "dataset-1".to_string(),
            dataset_name: "Test Dataset".to_string(),
            filled_values: vec![FilledValue {
                field_label: "Email".to_string(),
                value: "test@example.com".to_string(),
                selector: "#email".to_string(),
                success: true,
            }],
            success_count: 1,
            skip_count: 0,
            executed_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&history).expect("Failed to serialize");
        let deserialized: FillHistory =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(history, deserialized);
    }
}
