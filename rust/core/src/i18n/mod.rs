//! Internationalization support
//!
//! This module provides multi-language support (Japanese and English).
//! Translation keys follow the pattern: `{module}.{component}.{key}`
//!
//! # Example
//!
//! ```
//! use qa_form_filler_core::i18n::{I18nService, Locale};
//!
//! let mut service = I18nService::new();
//! service.set_locale(Locale::Ja);
//!
//! // Simple translation
//! let text = service.t("common.save", None);
//!
//! // Translation with parameters
//! let params = [("name".to_string(), "Test".to_string())].into_iter().collect();
//! let text = service.t("popup.dataset.delete_confirm", Some(&params));
//! ```

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Supported locales
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    /// Japanese (default)
    #[default]
    Ja,
    /// English
    En,
}

impl Locale {
    /// Convert locale to string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            Locale::Ja => "ja",
            Locale::En => "en",
        }
    }

    /// Parse locale from string
    pub fn from_str(s: &str) -> Option<Locale> {
        match s.to_lowercase().as_str() {
            "ja" => Some(Locale::Ja),
            "en" => Some(Locale::En),
            _ => None,
        }
    }
}

/// Internationalization service for translation management
#[derive(Debug)]
pub struct I18nService {
    /// Current locale
    locale: Locale,
    /// Japanese translations
    translations_ja: Value,
    /// English translations
    translations_en: Value,
}

impl Default for I18nService {
    fn default() -> Self {
        Self::new()
    }
}

impl I18nService {
    /// Create a new I18nService with embedded translation resources
    pub fn new() -> Self {
        let translations_ja: Value = serde_json::from_str(include_str!("locales/ja.json"))
            .expect("Failed to parse ja.json");
        let translations_en: Value = serde_json::from_str(include_str!("locales/en.json"))
            .expect("Failed to parse en.json");

        Self {
            locale: Locale::default(),
            translations_ja,
            translations_en,
        }
    }

    /// Get the current locale
    pub fn get_locale(&self) -> Locale {
        self.locale
    }

    /// Set the current locale
    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    /// Translate a key with optional parameters
    ///
    /// # Arguments
    ///
    /// * `key` - The translation key in dot notation (e.g., "popup.dataset.create_button")
    /// * `params` - Optional parameters for placeholder substitution (e.g., {name} -> "Test")
    ///
    /// # Returns
    ///
    /// The translated string, or the key itself if not found (fallback)
    ///
    /// # Example
    ///
    /// ```
    /// use qa_form_filler_core::i18n::{I18nService, Locale};
    /// use std::collections::HashMap;
    ///
    /// let service = I18nService::new();
    ///
    /// // Simple translation
    /// assert_eq!(service.t("common.save", None), "保存");
    ///
    /// // With parameters
    /// let mut params = HashMap::new();
    /// params.insert("name".to_string(), "テスト".to_string());
    /// assert_eq!(
    ///     service.t("popup.dataset.delete_confirm", Some(&params)),
    ///     "「テスト」を削除しますか？"
    /// );
    /// ```
    pub fn t(&self, key: &str, params: Option<&HashMap<String, String>>) -> String {
        let translations = match self.locale {
            Locale::Ja => &self.translations_ja,
            Locale::En => &self.translations_en,
        };

        // Navigate through the JSON structure using the dot-separated key
        let mut value = translations;
        for part in key.split('.') {
            match value.get(part) {
                Some(v) => value = v,
                None => return key.to_string(), // Fallback to key
            }
        }

        // Extract the string value
        let result = match value.as_str() {
            Some(s) => s.to_string(),
            None => return key.to_string(), // Fallback to key if not a string
        };

        // Substitute parameters if provided
        match params {
            Some(p) => Self::substitute_params(&result, p),
            None => result,
        }
    }

    /// Substitute parameters in a template string
    ///
    /// Replaces {param_name} with the corresponding value from params
    fn substitute_params(template: &str, params: &HashMap<String, String>) -> String {
        let mut result = template.to_string();
        for (key, value) in params {
            let placeholder = format!("{{{}}}", key);
            result = result.replace(&placeholder, value);
        }
        result
    }

    /// Check if a translation key exists
    pub fn has_key(&self, key: &str) -> bool {
        let translations = match self.locale {
            Locale::Ja => &self.translations_ja,
            Locale::En => &self.translations_en,
        };

        let mut value = translations;
        for part in key.split('.') {
            match value.get(part) {
                Some(v) => value = v,
                None => return false,
            }
        }
        value.is_string()
    }

    /// Get all available keys for a given prefix
    ///
    /// # Arguments
    ///
    /// * `prefix` - The prefix to search for (e.g., "error.validation")
    ///
    /// # Returns
    ///
    /// A vector of full translation keys under the given prefix
    pub fn get_keys_with_prefix(&self, prefix: &str) -> Vec<String> {
        let translations = match self.locale {
            Locale::Ja => &self.translations_ja,
            Locale::En => &self.translations_en,
        };

        // Navigate to the prefix location
        let mut value = translations;
        if !prefix.is_empty() {
            for part in prefix.split('.') {
                match value.get(part) {
                    Some(v) => value = v,
                    None => return vec![],
                }
            }
        }

        // Collect all keys
        let mut keys = Vec::new();
        Self::collect_keys(value, prefix, &mut keys);
        keys
    }

    /// Recursively collect all translation keys from a JSON value
    fn collect_keys(value: &Value, current_prefix: &str, keys: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    let new_prefix = if current_prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{}.{}", current_prefix, k)
                    };
                    Self::collect_keys(v, &new_prefix, keys);
                }
            }
            Value::String(_) => {
                keys.push(current_prefix.to_string());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale_default() {
        let locale = Locale::default();
        assert_eq!(locale, Locale::Ja);
    }

    #[test]
    fn test_locale_as_str() {
        assert_eq!(Locale::Ja.as_str(), "ja");
        assert_eq!(Locale::En.as_str(), "en");
    }

    #[test]
    fn test_locale_from_str() {
        assert_eq!(Locale::from_str("ja"), Some(Locale::Ja));
        assert_eq!(Locale::from_str("JA"), Some(Locale::Ja));
        assert_eq!(Locale::from_str("en"), Some(Locale::En));
        assert_eq!(Locale::from_str("EN"), Some(Locale::En));
        assert_eq!(Locale::from_str("invalid"), None);
    }

    #[test]
    fn test_i18n_service_new() {
        let service = I18nService::new();
        assert_eq!(service.get_locale(), Locale::Ja);
    }

    #[test]
    fn test_i18n_service_set_locale() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);
        assert_eq!(service.get_locale(), Locale::En);
    }

    #[test]
    fn test_translation_simple_ja() {
        let service = I18nService::new();
        assert_eq!(service.t("common.save", None), "保存");
        assert_eq!(service.t("common.cancel", None), "キャンセル");
        assert_eq!(service.t("popup.dataset.create_button", None), "新規作成");
    }

    #[test]
    fn test_translation_simple_en() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);
        assert_eq!(service.t("common.save", None), "Save");
        assert_eq!(service.t("common.cancel", None), "Cancel");
        assert_eq!(service.t("popup.dataset.create_button", None), "Create New");
    }

    #[test]
    fn test_translation_with_params_ja() {
        let service = I18nService::new();
        let mut params = HashMap::new();
        params.insert("name".to_string(), "テスト".to_string());

        let result = service.t("popup.dataset.delete_confirm", Some(&params));
        assert_eq!(result, "「テスト」を削除しますか？");
    }

    #[test]
    fn test_translation_with_params_en() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);

        let mut params = HashMap::new();
        params.insert("name".to_string(), "Test".to_string());

        let result = service.t("popup.dataset.delete_confirm", Some(&params));
        assert_eq!(result, "Delete \"Test\"?");
    }

    #[test]
    fn test_translation_with_multiple_params() {
        let service = I18nService::new();
        let mut params = HashMap::new();
        params.insert("success".to_string(), "10".to_string());
        params.insert("skip".to_string(), "2".to_string());

        let result = service.t("popup.fill.success", Some(&params));
        assert_eq!(result, "10件入力、2件スキップ");
    }

    #[test]
    fn test_translation_fallback_to_key() {
        let service = I18nService::new();
        let result = service.t("nonexistent.key", None);
        assert_eq!(result, "nonexistent.key");
    }

    #[test]
    fn test_translation_partial_key_fallback() {
        let service = I18nService::new();
        // "popup.dataset" exists but is not a string value
        let result = service.t("popup.dataset", None);
        assert_eq!(result, "popup.dataset");
    }

    #[test]
    fn test_has_key() {
        let service = I18nService::new();
        assert!(service.has_key("common.save"));
        assert!(service.has_key("popup.dataset.create_button"));
        assert!(!service.has_key("nonexistent.key"));
        assert!(!service.has_key("popup.dataset")); // exists but not a string
    }

    #[test]
    fn test_get_keys_with_prefix() {
        let service = I18nService::new();
        let keys = service.get_keys_with_prefix("common");

        assert!(keys.contains(&"common.save".to_string()));
        assert!(keys.contains(&"common.cancel".to_string()));
        assert!(keys.contains(&"common.delete".to_string()));
    }

    #[test]
    fn test_get_keys_with_nested_prefix() {
        let service = I18nService::new();
        let keys = service.get_keys_with_prefix("error.validation");

        assert!(keys.contains(&"error.validation.name_required".to_string()));
        assert!(keys.contains(&"error.validation.name_too_long".to_string()));
    }

    #[test]
    fn test_get_keys_with_nonexistent_prefix() {
        let service = I18nService::new();
        let keys = service.get_keys_with_prefix("nonexistent");
        assert!(keys.is_empty());
    }

    #[test]
    fn test_error_messages_ja() {
        let service = I18nService::new();

        let mut params = HashMap::new();
        params.insert("max".to_string(), "100".to_string());

        let result = service.t("error.validation.name_too_long", Some(&params));
        assert_eq!(result, "名前は100文字以内で入力してください");
    }

    #[test]
    fn test_error_messages_en() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);

        let mut params = HashMap::new();
        params.insert("max".to_string(), "100".to_string());

        let result = service.t("error.validation.name_too_long", Some(&params));
        assert_eq!(result, "Name must be 100 characters or less");
    }

    #[test]
    fn test_onboarding_messages() {
        let service = I18nService::new();
        assert_eq!(service.t("onboarding.welcome.title", None), "QA Form Fillerへようこそ");
        assert_eq!(service.t("onboarding.next", None), "次へ");
    }

    #[test]
    fn test_locale_serialization() {
        let locale = Locale::Ja;
        let serialized = serde_json::to_string(&locale).unwrap();
        assert_eq!(serialized, "\"ja\"");

        let deserialized: Locale = serde_json::from_str("\"en\"").unwrap();
        assert_eq!(deserialized, Locale::En);
    }

    #[test]
    fn test_substitute_params_no_match() {
        let result = I18nService::substitute_params("No parameters here", &HashMap::new());
        assert_eq!(result, "No parameters here");
    }

    #[test]
    fn test_substitute_params_missing_param() {
        let mut params = HashMap::new();
        params.insert("name".to_string(), "Test".to_string());
        // Template has {other} but params only has "name"
        let result = I18nService::substitute_params("Hello {name}, {other}!", &params);
        assert_eq!(result, "Hello Test, {other}!");
    }

    #[test]
    fn test_auth_lockout_message() {
        let service = I18nService::new();
        let mut params = HashMap::new();
        params.insert("seconds".to_string(), "300".to_string());

        let result = service.t("error.auth.locked_out", Some(&params));
        assert_eq!(result, "認証がロックされています。300秒後に再試行してください。");
    }

    #[test]
    fn test_import_error_message() {
        let service = I18nService::new();
        let mut params = HashMap::new();
        params.insert("line".to_string(), "5".to_string());
        params.insert("message".to_string(), "Invalid value".to_string());

        let result = service.t("error.import.parse_error", Some(&params));
        assert_eq!(result, "ファイルの解析に失敗しました（行5）: Invalid value");
    }

    // ========================================
    // Additional tests for expanded translation keys
    // ========================================

    #[test]
    fn test_field_type_translations_ja() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.field.type_text", None), "テキスト");
        assert_eq!(service.t("popup.field.type_email", None), "メール");
        assert_eq!(service.t("popup.field.type_password", None), "パスワード");
        assert_eq!(service.t("popup.field.type_checkbox", None), "チェックボックス");
    }

    #[test]
    fn test_field_type_translations_en() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);
        assert_eq!(service.t("popup.field.type_text", None), "Text");
        assert_eq!(service.t("popup.field.type_email", None), "Email");
        assert_eq!(service.t("popup.field.type_password", None), "Password");
        assert_eq!(service.t("popup.field.type_checkbox", None), "Checkbox");
    }

    #[test]
    fn test_dynamic_value_translations_ja() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.dynamic.type_sequence", None), "シーケンス");
        assert_eq!(service.t("popup.dynamic.type_uuid", None), "UUID");
        assert_eq!(service.t("popup.dynamic.charset_uppercase", None), "大文字");
        assert_eq!(service.t("popup.dynamic.sequence_reset", None), "リセット");
    }

    #[test]
    fn test_dynamic_value_translations_en() {
        let mut service = I18nService::new();
        service.set_locale(Locale::En);
        assert_eq!(service.t("popup.dynamic.type_sequence", None), "Sequence");
        assert_eq!(service.t("popup.dynamic.type_uuid", None), "UUID");
        assert_eq!(service.t("popup.dynamic.charset_uppercase", None), "Uppercase");
        assert_eq!(service.t("popup.dynamic.sequence_reset", None), "Reset");
    }

    #[test]
    fn test_mapping_translations_ja() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.mapping.title", None), "フィールドマッピング");
        assert_eq!(service.t("popup.mapping.reason_name_match", None), "name属性が一致");
        assert_eq!(service.t("popup.mapping.confidence", None), "一致度");
    }

    #[test]
    fn test_import_export_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("import_export.import_button", None), "インポート");
        assert_eq!(service.t("import_export.format_json", None), "JSON形式");
        assert_eq!(service.t("import_export.duplicate_action_overwrite", None), "上書き");

        let mut params = HashMap::new();
        params.insert("count".to_string(), "3".to_string());
        assert_eq!(
            service.t("import_export.import_success", Some(&params)),
            "3件のデータセットをインポートしました"
        );
    }

    #[test]
    fn test_settings_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.settings.encryption_enabled", None), "データ暗号化を有効化");
        assert_eq!(service.t("popup.settings.language_ja", None), "日本語");
        assert_eq!(service.t("popup.settings.auto_detect", None), "フィールド自動検出");
    }

    #[test]
    fn test_history_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.history.clear_confirm", None), "すべての履歴を削除しますか？");
        assert_eq!(service.t("popup.history.empty", None), "履歴がありません");
    }

    #[test]
    fn test_template_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("popup.template.preset_label", None), "プリセット");
        assert_eq!(service.t("popup.template.preset_user_registration", None), "ユーザー登録フォーム");
    }

    #[test]
    fn test_migration_error_translations() {
        let service = I18nService::new();

        let mut params = HashMap::new();
        params.insert("version".to_string(), "0.5".to_string());
        assert_eq!(
            service.t("error.migration.unsupported_version", Some(&params)),
            "サポートされていないデータバージョンです: 0.5"
        );
        assert_eq!(service.t("error.migration.corrupted", None), "データが破損しています");
    }

    #[test]
    fn test_a11y_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("a11y.close_dialog", None), "ダイアログを閉じる");

        let mut params = HashMap::new();
        params.insert("section".to_string(), "設定".to_string());
        assert_eq!(
            service.t("a11y.expand_section", Some(&params)),
            "設定を展開"
        );
    }

    #[test]
    fn test_common_extended_translations() {
        let service = I18nService::new();
        assert_eq!(service.t("common.yes", None), "はい");
        assert_eq!(service.t("common.no", None), "いいえ");
        assert_eq!(service.t("common.retry", None), "再試行");
        assert_eq!(service.t("common.required", None), "必須");
    }

    #[test]
    fn test_main_screen_translations() {
        let service = I18nService::new();

        let mut params = HashMap::new();
        params.insert("count".to_string(), "15".to_string());
        assert_eq!(
            service.t("popup.main.detected_count", Some(&params)),
            "検出フィールド: 15件"
        );

        params.clear();
        params.insert("version".to_string(), "1.0.0".to_string());
        assert_eq!(
            service.t("popup.main.version", Some(&params)),
            "バージョン 1.0.0"
        );
    }

    #[test]
    fn test_all_top_level_keys_exist() {
        let service = I18nService::new();
        // Verify all main sections exist
        assert!(service.has_key("popup.dataset.create_button"));
        assert!(service.has_key("popup.field.type_text"));
        assert!(service.has_key("popup.dynamic.type_sequence"));
        assert!(service.has_key("popup.mapping.title"));
        assert!(service.has_key("popup.fill.execute_button"));
        assert!(service.has_key("popup.template.title"));
        assert!(service.has_key("popup.history.title"));
        assert!(service.has_key("popup.settings.title"));
        assert!(service.has_key("popup.main.current_url"));
        assert!(service.has_key("error.validation.name_required"));
        assert!(service.has_key("error.storage.quota_exceeded"));
        assert!(service.has_key("error.wasm.load_failed"));
        assert!(service.has_key("error.auth.invalid_password"));
        assert!(service.has_key("error.import.parse_error"));
        assert!(service.has_key("error.export.no_datasets"));
        assert!(service.has_key("error.fill.field_not_found"));
        assert!(service.has_key("error.page.not_supported"));
        assert!(service.has_key("error.migration.failed"));
        assert!(service.has_key("onboarding.welcome.title"));
        assert!(service.has_key("import_export.import_button"));
        assert!(service.has_key("common.save"));
        assert!(service.has_key("a11y.close_dialog"));
    }

    #[test]
    fn test_both_locales_have_same_keys() {
        let service = I18nService::new();
        let ja_keys = service.get_keys_with_prefix("");

        let mut service_en = I18nService::new();
        service_en.set_locale(Locale::En);
        let en_keys = service_en.get_keys_with_prefix("");

        // Convert to sets for comparison
        let ja_set: std::collections::HashSet<_> = ja_keys.iter().collect();
        let en_set: std::collections::HashSet<_> = en_keys.iter().collect();

        // Check that both have same keys
        let missing_in_en: Vec<_> = ja_set.difference(&en_set).collect();
        let missing_in_ja: Vec<_> = en_set.difference(&ja_set).collect();

        assert!(
            missing_in_en.is_empty(),
            "Keys missing in English: {:?}",
            missing_in_en
        );
        assert!(
            missing_in_ja.is_empty(),
            "Keys missing in Japanese: {:?}",
            missing_in_ja
        );
    }
}
