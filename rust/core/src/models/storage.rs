//! Application storage models

use super::{AppSettings, DataSet, FillHistory, SiteMapping};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The complete application storage structure
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppStorage {
    pub version: String,
    #[serde(default)]
    pub datasets: Vec<DataSet>,
    #[serde(default)]
    pub site_mappings: Vec<SiteMapping>,
    #[serde(default)]
    pub templates: Vec<DataSet>,
    #[serde(default)]
    pub history: Vec<FillHistory>,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub sequence_states: HashMap<String, i64>,
}

impl Default for AppStorage {
    fn default() -> Self {
        Self {
            version: "1.0".to_string(),
            datasets: Vec::new(),
            site_mappings: Vec::new(),
            templates: Vec::new(),
            history: Vec::new(),
            settings: AppSettings::default(),
            sequence_states: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_storage_default() {
        let storage = AppStorage::default();
        assert_eq!(storage.version, "1.0");
        assert!(storage.datasets.is_empty());
        assert!(storage.site_mappings.is_empty());
        assert!(storage.templates.is_empty());
        assert!(storage.history.is_empty());
        assert!(storage.sequence_states.is_empty());
    }

    #[test]
    fn test_app_storage_serialization() {
        let mut storage = AppStorage::default();
        storage.sequence_states.insert("field-1".to_string(), 5);

        let json = serde_json::to_string(&storage).expect("Failed to serialize");
        let deserialized: AppStorage =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(storage, deserialized);
    }
}
