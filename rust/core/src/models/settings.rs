//! Application settings models

use serde::{Deserialize, Serialize};

/// Application settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    #[serde(default)]
    pub encryption_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub master_password_hash: Option<String>,
    #[serde(default = "default_auto_detect")]
    pub auto_detect_fields: bool,
    #[serde(default)]
    pub default_delay_ms: u32,
    #[serde(default = "default_language")]
    pub language: Language,
    #[serde(default = "default_history_max")]
    pub history_max_count: u32,
    #[serde(default)]
    pub show_hidden_fields: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
}

fn default_auto_detect() -> bool {
    true
}

fn default_language() -> Language {
    Language::Ja
}

fn default_history_max() -> u32 {
    100
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            encryption_enabled: false,
            master_password_hash: None,
            auto_detect_fields: true,
            default_delay_ms: 0,
            language: Language::Ja,
            history_max_count: 100,
            show_hidden_fields: false,
            onboarding_completed: false,
        }
    }
}

/// Supported languages
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ja,
    En,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_settings_default() {
        let settings = AppSettings::default();
        assert!(!settings.encryption_enabled);
        assert!(settings.auto_detect_fields);
        assert_eq!(settings.language, Language::Ja);
        assert_eq!(settings.history_max_count, 100);
    }

    #[test]
    fn test_app_settings_serialization() {
        let settings = AppSettings {
            encryption_enabled: true,
            master_password_hash: Some("hash".to_string()),
            auto_detect_fields: true,
            default_delay_ms: 50,
            language: Language::En,
            history_max_count: 200,
            show_hidden_fields: true,
            onboarding_completed: true,
        };

        let json = serde_json::to_string(&settings).expect("Failed to serialize");
        let deserialized: AppSettings =
            serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(settings, deserialized);
    }
}
