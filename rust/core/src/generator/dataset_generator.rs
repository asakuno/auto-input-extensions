//! Dataset field auto-generation from detected form fields
//!
//! This module generates FieldValue entries from DetectedField data,
//! extracting labels, mapping field types, and filtering system fields.

use crate::i18n::{I18nService, Locale};
use crate::models::{DetectedField, FieldType, FieldValue};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Generated field with metadata for UI display
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GeneratedField {
    /// The generated FieldValue
    pub field_value: FieldValue,
    /// Original DetectedField temp_id for reference
    pub source_temp_id: String,
    /// Source of the label ("label_text", "name", "placeholder", "autocomplete", "default")
    pub label_source: String,
    /// Original name attribute for tooltip display
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_name: Option<String>,
}

/// Result of dataset field generation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationResult {
    /// Generated fields
    pub fields: Vec<GeneratedField>,
    /// Number of fields excluded (hidden/system fields)
    pub excluded_count: usize,
    /// Error messages for skipped fields
    pub errors: Vec<String>,
}

/// Input types that should be excluded from generation
const EXCLUDED_INPUT_TYPES: &[&str] = &["hidden", "submit", "button", "reset", "image"];

/// Dataset generator service
pub struct DatasetGenerator;

impl DatasetGenerator {
    /// Generate FieldValue list from detected fields
    ///
    /// # Arguments
    /// * `detected_fields` - List of detected form fields
    /// * `locale` - Locale for label generation
    ///
    /// # Returns
    /// GenerationResult containing generated fields and metadata
    pub fn generate(detected_fields: Vec<DetectedField>, locale: Locale) -> GenerationResult {
        let i18n = I18nService::new();
        Self::generate_with_i18n(detected_fields, locale, &i18n)
    }

    /// Generate with provided I18nService (for testing)
    pub fn generate_with_i18n(
        detected_fields: Vec<DetectedField>,
        locale: Locale,
        _i18n: &I18nService,
    ) -> GenerationResult {
        let original_count = detected_fields.len();

        // Filter out hidden/system fields
        let (valid_fields, excluded_count) = Self::filter_fields(detected_fields);

        if valid_fields.is_empty() {
            return GenerationResult {
                fields: vec![],
                excluded_count,
                errors: vec![],
            };
        }

        // Extract labels for all fields
        let mut labels: Vec<(String, String)> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        for (index, field) in valid_fields.iter().enumerate() {
            match Self::extract_label(field, index + 1, locale) {
                Ok(label_info) => labels.push(label_info),
                Err(e) => {
                    errors.push(format!("Field {}: {}", field.temp_id, e));
                    // Use default label on error
                    let default_label = Self::get_default_label(index + 1, locale);
                    labels.push((default_label, "default".to_string()));
                }
            }
        }

        // Resolve duplicate labels
        let resolved_labels = Self::resolve_duplicates(labels);

        // Generate fields
        let mut generated_fields: Vec<GeneratedField> = Vec::new();

        for (index, field) in valid_fields.iter().enumerate() {
            let (label, label_source) = &resolved_labels[index];
            let field_type = Self::map_field_type(field);
            let default_value = Self::get_default_value(&field_type);

            let field_value = FieldValue::new_static(label.clone(), default_value, field_type);

            generated_fields.push(GeneratedField {
                field_value,
                source_temp_id: field.temp_id.clone(),
                label_source: label_source.clone(),
                original_name: field.name.clone(),
            });
        }

        // Sanity check
        debug_assert!(
            original_count == generated_fields.len() + excluded_count + errors.len()
                || original_count == generated_fields.len() + excluded_count,
            "Field count mismatch"
        );

        GenerationResult {
            fields: generated_fields,
            excluded_count,
            errors,
        }
    }

    /// Filter out hidden and system fields
    ///
    /// Returns (valid_fields, excluded_count)
    pub fn filter_fields(fields: Vec<DetectedField>) -> (Vec<DetectedField>, usize) {
        let mut valid = Vec::new();
        let mut excluded = 0;

        for field in fields {
            if Self::should_exclude(&field) {
                excluded += 1;
            } else {
                valid.push(field);
            }
        }

        (valid, excluded)
    }

    /// Check if a field should be excluded
    fn should_exclude(field: &DetectedField) -> bool {
        // Exclude if is_hidden is true
        if field.is_hidden {
            return true;
        }

        // Exclude certain input types
        let input_type = field.input_type.to_lowercase();
        EXCLUDED_INPUT_TYPES.contains(&input_type.as_str())
    }

    /// Extract label from detected field
    ///
    /// Priority: label_text > name > placeholder > autocomplete > default
    fn extract_label(
        field: &DetectedField,
        index: usize,
        locale: Locale,
    ) -> Result<(String, String), String> {
        // 1. label_text
        if let Some(ref label_text) = field.label_text {
            let trimmed = label_text.trim();
            if !trimmed.is_empty() {
                return Ok((trimmed.to_string(), "label_text".to_string()));
            }
        }

        // 2. name attribute
        if let Some(ref name) = field.name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return Ok((trimmed.to_string(), "name".to_string()));
            }
        }

        // 3. placeholder
        if let Some(ref placeholder) = field.placeholder {
            let trimmed = placeholder.trim();
            if !trimmed.is_empty() {
                return Ok((trimmed.to_string(), "placeholder".to_string()));
            }
        }

        // 4. autocomplete attribute
        if let Some(ref autocomplete) = field.autocomplete {
            if let Some(label) = Self::autocomplete_to_label(autocomplete, locale) {
                return Ok((label, "autocomplete".to_string()));
            }
        }

        // 5. Default label
        Ok((Self::get_default_label(index, locale), "default".to_string()))
    }

    /// Convert autocomplete attribute value to localized label
    pub fn autocomplete_to_label(autocomplete: &str, locale: Locale) -> Option<String> {
        let mapping = Self::get_autocomplete_mappings(locale);
        let key = autocomplete.to_lowercase();

        // Handle section prefixes (e.g., "shipping address-line1" -> "address-line1")
        let normalized_key = key
            .split_whitespace()
            .last()
            .unwrap_or(&key);

        mapping.get(normalized_key).cloned()
    }

    /// Get autocomplete to label mappings for a locale
    fn get_autocomplete_mappings(locale: Locale) -> HashMap<&'static str, String> {
        let mut map = HashMap::new();

        match locale {
            Locale::Ja => {
                map.insert("email", "メールアドレス".to_string());
                map.insert("tel", "電話番号".to_string());
                map.insert("tel-national", "電話番号".to_string());
                map.insert("name", "氏名".to_string());
                map.insert("given-name", "名".to_string());
                map.insert("family-name", "姓".to_string());
                map.insert("username", "ユーザー名".to_string());
                map.insert("current-password", "パスワード".to_string());
                map.insert("new-password", "新しいパスワード".to_string());
                map.insert("postal-code", "郵便番号".to_string());
                map.insert("address-line1", "住所1".to_string());
                map.insert("address-line2", "住所2".to_string());
                map.insert("street-address", "番地".to_string());
                map.insert("bday", "生年月日".to_string());
                map.insert("organization", "会社名".to_string());
                map.insert("cc-name", "カード名義".to_string());
                map.insert("cc-number", "カード番号".to_string());
            }
            Locale::En => {
                map.insert("email", "Email Address".to_string());
                map.insert("tel", "Phone Number".to_string());
                map.insert("tel-national", "Phone Number".to_string());
                map.insert("name", "Full Name".to_string());
                map.insert("given-name", "First Name".to_string());
                map.insert("family-name", "Last Name".to_string());
                map.insert("username", "Username".to_string());
                map.insert("current-password", "Password".to_string());
                map.insert("new-password", "New Password".to_string());
                map.insert("postal-code", "Postal Code".to_string());
                map.insert("address-line1", "Address Line 1".to_string());
                map.insert("address-line2", "Address Line 2".to_string());
                map.insert("street-address", "Street Address".to_string());
                map.insert("bday", "Date of Birth".to_string());
                map.insert("organization", "Organization".to_string());
                map.insert("cc-name", "Card Holder Name".to_string());
                map.insert("cc-number", "Card Number".to_string());
            }
        }

        map
    }

    /// Get default label for a field
    fn get_default_label(index: usize, locale: Locale) -> String {
        match locale {
            Locale::Ja => format!("フィールド {}", index),
            Locale::En => format!("Field {}", index),
        }
    }

    /// Resolve duplicate labels by appending numbers
    fn resolve_duplicates(labels: Vec<(String, String)>) -> Vec<(String, String)> {
        let mut result: Vec<(String, String)> = Vec::new();
        let mut label_counts: HashMap<String, usize> = HashMap::new();

        for (label, source) in labels {
            let count = label_counts.entry(label.clone()).or_insert(0);
            *count += 1;

            if *count == 1 {
                result.push((label, source));
            } else {
                result.push((format!("{} ({})", label, count), source));
            }
        }

        result
    }

    /// Map input type to FieldType
    pub fn map_field_type(field: &DetectedField) -> FieldType {
        let tag_name = field.tag_name.to_lowercase();
        let input_type = field.input_type.to_lowercase();

        // Check tag_name first for textarea and select
        match tag_name.as_str() {
            "textarea" => return FieldType::Textarea,
            "select" => return FieldType::Select,
            _ => {}
        }

        // Map input types
        match input_type.as_str() {
            "email" => FieldType::Email,
            "tel" | "phone" => FieldType::Tel,
            "url" => FieldType::Text, // No URL type, use Text
            "number" => FieldType::Number,
            "date" | "datetime-local" | "month" | "week" => FieldType::Date,
            "password" => FieldType::Password,
            "checkbox" => FieldType::Checkbox,
            "radio" => FieldType::Radio,
            _ => FieldType::Text,
        }
    }

    /// Get default value for a field type
    fn get_default_value(field_type: &FieldType) -> String {
        match field_type {
            FieldType::Checkbox => "false".to_string(),
            _ => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================
    // Helper functions for test data creation
    // ========================================

    fn create_detected_field(
        temp_id: &str,
        tag_name: &str,
        input_type: &str,
    ) -> DetectedField {
        DetectedField {
            temp_id: temp_id.to_string(),
            tag_name: tag_name.to_string(),
            input_type: input_type.to_string(),
            name: None,
            id: None,
            placeholder: None,
            label_text: None,
            autocomplete: None,
            is_hidden: false,
            css_selector: format!("#{}", temp_id),
        }
    }

    // ========================================
    // Task 1.1: Field filtering tests
    // ========================================

    #[test]
    fn test_filter_excludes_hidden_input_type() {
        let fields = vec![
            create_detected_field("f1", "input", "text"),
            create_detected_field("f2", "input", "hidden"),
            create_detected_field("f3", "input", "email"),
        ];

        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 2);
        assert_eq!(excluded, 1);
        assert_eq!(valid[0].temp_id, "f1");
        assert_eq!(valid[1].temp_id, "f3");
    }

    #[test]
    fn test_filter_excludes_submit_button_reset_image() {
        let fields = vec![
            create_detected_field("f1", "input", "submit"),
            create_detected_field("f2", "input", "button"),
            create_detected_field("f3", "input", "reset"),
            create_detected_field("f4", "input", "image"),
            create_detected_field("f5", "input", "text"),
        ];

        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 1);
        assert_eq!(excluded, 4);
        assert_eq!(valid[0].temp_id, "f5");
    }

    #[test]
    fn test_filter_excludes_is_hidden_true() {
        let mut field1 = create_detected_field("f1", "input", "text");
        field1.is_hidden = true;

        let field2 = create_detected_field("f2", "input", "text");

        let fields = vec![field1, field2];
        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 1);
        assert_eq!(excluded, 1);
        assert_eq!(valid[0].temp_id, "f2");
    }

    #[test]
    fn test_filter_case_insensitive_input_type() {
        let fields = vec![
            create_detected_field("f1", "input", "HIDDEN"),
            create_detected_field("f2", "input", "Submit"),
            create_detected_field("f3", "input", "TEXT"),
        ];

        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 1);
        assert_eq!(excluded, 2);
    }

    #[test]
    fn test_filter_all_excluded() {
        let fields = vec![
            create_detected_field("f1", "input", "hidden"),
            create_detected_field("f2", "input", "submit"),
        ];

        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 0);
        assert_eq!(excluded, 2);
    }

    #[test]
    fn test_filter_none_excluded() {
        let fields = vec![
            create_detected_field("f1", "input", "text"),
            create_detected_field("f2", "input", "email"),
            create_detected_field("f3", "textarea", ""),
        ];

        let (valid, excluded) = DatasetGenerator::filter_fields(fields);

        assert_eq!(valid.len(), 3);
        assert_eq!(excluded, 0);
    }

    // ========================================
    // Task 1.2: Label extraction tests
    // ========================================

    #[test]
    fn test_extract_label_from_label_text() {
        let mut field = create_detected_field("f1", "input", "text");
        field.label_text = Some("Email Address".to_string());
        field.name = Some("email".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "Email Address");
        assert_eq!(source, "label_text");
    }

    #[test]
    fn test_extract_label_from_name_when_no_label_text() {
        let mut field = create_detected_field("f1", "input", "text");
        field.name = Some("email".to_string());
        field.placeholder = Some("Enter email".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "email");
        assert_eq!(source, "name");
    }

    #[test]
    fn test_extract_label_from_placeholder_when_no_name() {
        let mut field = create_detected_field("f1", "input", "text");
        field.placeholder = Some("Enter your email".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "Enter your email");
        assert_eq!(source, "placeholder");
    }

    #[test]
    fn test_extract_label_from_autocomplete_ja() {
        let mut field = create_detected_field("f1", "input", "email");
        field.autocomplete = Some("email".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "メールアドレス");
        assert_eq!(source, "autocomplete");
    }

    #[test]
    fn test_extract_label_from_autocomplete_en() {
        let mut field = create_detected_field("f1", "input", "email");
        field.autocomplete = Some("email".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::En).unwrap();

        assert_eq!(label, "Email Address");
        assert_eq!(source, "autocomplete");
    }

    #[test]
    fn test_extract_label_default_ja() {
        let field = create_detected_field("f1", "input", "text");

        let (label, source) = DatasetGenerator::extract_label(&field, 3, Locale::Ja).unwrap();

        assert_eq!(label, "フィールド 3");
        assert_eq!(source, "default");
    }

    #[test]
    fn test_extract_label_default_en() {
        let field = create_detected_field("f1", "input", "text");

        let (label, source) = DatasetGenerator::extract_label(&field, 5, Locale::En).unwrap();

        assert_eq!(label, "Field 5");
        assert_eq!(source, "default");
    }

    #[test]
    fn test_extract_label_empty_label_text_uses_name() {
        let mut field = create_detected_field("f1", "input", "text");
        field.label_text = Some("  ".to_string()); // Whitespace only
        field.name = Some("username".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "username");
        assert_eq!(source, "name");
    }

    #[test]
    fn test_autocomplete_with_section_prefix() {
        let mut field = create_detected_field("f1", "input", "text");
        field.autocomplete = Some("shipping address-line1".to_string());

        let (label, source) = DatasetGenerator::extract_label(&field, 1, Locale::Ja).unwrap();

        assert_eq!(label, "住所1");
        assert_eq!(source, "autocomplete");
    }

    // ========================================
    // Task 1.3: Field type mapping tests
    // ========================================

    #[test]
    fn test_map_field_type_email() {
        let field = create_detected_field("f1", "input", "email");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Email);
    }

    #[test]
    fn test_map_field_type_tel() {
        let field = create_detected_field("f1", "input", "tel");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Tel);
    }

    #[test]
    fn test_map_field_type_phone() {
        let field = create_detected_field("f1", "input", "phone");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Tel);
    }

    #[test]
    fn test_map_field_type_number() {
        let field = create_detected_field("f1", "input", "number");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Number);
    }

    #[test]
    fn test_map_field_type_date() {
        let field = create_detected_field("f1", "input", "date");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Date);
    }

    #[test]
    fn test_map_field_type_datetime_local() {
        let field = create_detected_field("f1", "input", "datetime-local");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Date);
    }

    #[test]
    fn test_map_field_type_month() {
        let field = create_detected_field("f1", "input", "month");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Date);
    }

    #[test]
    fn test_map_field_type_week() {
        let field = create_detected_field("f1", "input", "week");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Date);
    }

    #[test]
    fn test_map_field_type_password() {
        let field = create_detected_field("f1", "input", "password");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Password);
    }

    #[test]
    fn test_map_field_type_checkbox() {
        let field = create_detected_field("f1", "input", "checkbox");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Checkbox);
    }

    #[test]
    fn test_map_field_type_radio() {
        let field = create_detected_field("f1", "input", "radio");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Radio);
    }

    #[test]
    fn test_map_field_type_textarea() {
        let field = create_detected_field("f1", "textarea", "");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Textarea);
    }

    #[test]
    fn test_map_field_type_select() {
        let field = create_detected_field("f1", "select", "");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Select);
    }

    #[test]
    fn test_map_field_type_default_text() {
        let field = create_detected_field("f1", "input", "text");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Text);
    }

    #[test]
    fn test_map_field_type_unknown_input_defaults_to_text() {
        let field = create_detected_field("f1", "input", "unknown");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Text);
    }

    #[test]
    fn test_map_field_type_url_defaults_to_text() {
        let field = create_detected_field("f1", "input", "url");
        assert_eq!(DatasetGenerator::map_field_type(&field), FieldType::Text);
    }

    // ========================================
    // Task 1.4: Default value tests
    // ========================================

    #[test]
    fn test_default_value_checkbox() {
        assert_eq!(DatasetGenerator::get_default_value(&FieldType::Checkbox), "false");
    }

    #[test]
    fn test_default_value_text() {
        assert_eq!(DatasetGenerator::get_default_value(&FieldType::Text), "");
    }

    #[test]
    fn test_default_value_email() {
        assert_eq!(DatasetGenerator::get_default_value(&FieldType::Email), "");
    }

    // ========================================
    // Task 1.2 continued: Duplicate label resolution
    // ========================================

    #[test]
    fn test_resolve_duplicates_no_duplicates() {
        let labels = vec![
            ("Email".to_string(), "label_text".to_string()),
            ("Password".to_string(), "name".to_string()),
        ];

        let result = DatasetGenerator::resolve_duplicates(labels);

        assert_eq!(result[0].0, "Email");
        assert_eq!(result[1].0, "Password");
    }

    #[test]
    fn test_resolve_duplicates_with_duplicates() {
        let labels = vec![
            ("Email".to_string(), "label_text".to_string()),
            ("Email".to_string(), "name".to_string()),
            ("Password".to_string(), "name".to_string()),
            ("Email".to_string(), "placeholder".to_string()),
        ];

        let result = DatasetGenerator::resolve_duplicates(labels);

        assert_eq!(result[0].0, "Email");
        assert_eq!(result[1].0, "Email (2)");
        assert_eq!(result[2].0, "Password");
        assert_eq!(result[3].0, "Email (3)");
    }

    // ========================================
    // Task 1.5: Integration tests
    // ========================================

    #[test]
    fn test_generate_basic() {
        let mut field1 = create_detected_field("f1", "input", "email");
        field1.label_text = Some("Email".to_string());

        let mut field2 = create_detected_field("f2", "input", "password");
        field2.label_text = Some("Password".to_string());

        let fields = vec![field1, field2];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        assert_eq!(result.fields.len(), 2);
        assert_eq!(result.excluded_count, 0);
        assert!(result.errors.is_empty());

        assert_eq!(result.fields[0].field_value.label, "Email");
        assert_eq!(result.fields[0].field_value.field_type, FieldType::Email);
        assert_eq!(result.fields[0].label_source, "label_text");

        assert_eq!(result.fields[1].field_value.label, "Password");
        assert_eq!(result.fields[1].field_value.field_type, FieldType::Password);
    }

    #[test]
    fn test_generate_with_hidden_fields() {
        let mut field1 = create_detected_field("f1", "input", "text");
        field1.label_text = Some("Name".to_string());

        let field2 = create_detected_field("f2", "input", "hidden");

        let field3 = create_detected_field("f3", "input", "submit");

        let fields = vec![field1, field2, field3];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        assert_eq!(result.fields.len(), 1);
        assert_eq!(result.excluded_count, 2);
    }

    #[test]
    fn test_generate_all_excluded() {
        let field1 = create_detected_field("f1", "input", "hidden");
        let field2 = create_detected_field("f2", "input", "submit");

        let fields = vec![field1, field2];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        assert_eq!(result.fields.len(), 0);
        assert_eq!(result.excluded_count, 2);
    }

    #[test]
    fn test_generate_empty_input() {
        let result = DatasetGenerator::generate(vec![], Locale::Ja);

        assert_eq!(result.fields.len(), 0);
        assert_eq!(result.excluded_count, 0);
    }

    #[test]
    fn test_generate_checkbox_default_value() {
        let mut field = create_detected_field("f1", "input", "checkbox");
        field.label_text = Some("Agree".to_string());

        let fields = vec![field];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        if let crate::models::FieldValueType::Static { value } = &result.fields[0].field_value.value {
            assert_eq!(value, "false");
        } else {
            panic!("Expected static value");
        }
    }

    #[test]
    fn test_generate_preserves_original_name() {
        let mut field = create_detected_field("f1", "input", "email");
        field.name = Some("user_email".to_string());
        field.label_text = Some("Email".to_string());

        let fields = vec![field];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        assert_eq!(result.fields[0].original_name, Some("user_email".to_string()));
    }

    #[test]
    fn test_generate_preserves_source_temp_id() {
        let mut field = create_detected_field("temp-123", "input", "text");
        field.label_text = Some("Name".to_string());

        let fields = vec![field];
        let result = DatasetGenerator::generate(fields, Locale::Ja);

        assert_eq!(result.fields[0].source_temp_id, "temp-123");
    }

    // ========================================
    // Autocomplete mapping tests
    // ========================================

    #[test]
    fn test_autocomplete_all_mappings_ja() {
        let mappings = vec![
            ("email", "メールアドレス"),
            ("tel", "電話番号"),
            ("tel-national", "電話番号"),
            ("name", "氏名"),
            ("given-name", "名"),
            ("family-name", "姓"),
            ("username", "ユーザー名"),
            ("current-password", "パスワード"),
            ("new-password", "新しいパスワード"),
            ("postal-code", "郵便番号"),
            ("address-line1", "住所1"),
            ("address-line2", "住所2"),
            ("street-address", "番地"),
            ("bday", "生年月日"),
            ("organization", "会社名"),
            ("cc-name", "カード名義"),
            ("cc-number", "カード番号"),
        ];

        for (autocomplete, expected) in mappings {
            let result = DatasetGenerator::autocomplete_to_label(autocomplete, Locale::Ja);
            assert_eq!(result, Some(expected.to_string()), "Failed for: {}", autocomplete);
        }
    }

    #[test]
    fn test_autocomplete_all_mappings_en() {
        let mappings = vec![
            ("email", "Email Address"),
            ("tel", "Phone Number"),
            ("name", "Full Name"),
            ("given-name", "First Name"),
            ("family-name", "Last Name"),
            ("username", "Username"),
            ("current-password", "Password"),
            ("new-password", "New Password"),
            ("postal-code", "Postal Code"),
            ("address-line1", "Address Line 1"),
            ("address-line2", "Address Line 2"),
            ("street-address", "Street Address"),
            ("bday", "Date of Birth"),
            ("organization", "Organization"),
            ("cc-name", "Card Holder Name"),
            ("cc-number", "Card Number"),
        ];

        for (autocomplete, expected) in mappings {
            let result = DatasetGenerator::autocomplete_to_label(autocomplete, Locale::En);
            assert_eq!(result, Some(expected.to_string()), "Failed for: {}", autocomplete);
        }
    }

    #[test]
    fn test_autocomplete_unknown_returns_none() {
        let result = DatasetGenerator::autocomplete_to_label("unknown-value", Locale::Ja);
        assert!(result.is_none());
    }

    #[test]
    fn test_autocomplete_case_insensitive() {
        let result = DatasetGenerator::autocomplete_to_label("EMAIL", Locale::Ja);
        assert_eq!(result, Some("メールアドレス".to_string()));
    }

    // ========================================
    // Serialization tests
    // ========================================

    #[test]
    fn test_generation_result_serialization() {
        let field_value = FieldValue::new_static("Email".to_string(), "".to_string(), FieldType::Email);
        let generated = GeneratedField {
            field_value,
            source_temp_id: "temp-1".to_string(),
            label_source: "label_text".to_string(),
            original_name: Some("email".to_string()),
        };

        let result = GenerationResult {
            fields: vec![generated],
            excluded_count: 1,
            errors: vec![],
        };

        let json = serde_json::to_string(&result).expect("Serialization failed");
        let deserialized: GenerationResult = serde_json::from_str(&json).expect("Deserialization failed");

        assert_eq!(result, deserialized);
    }

    #[test]
    fn test_generated_field_without_original_name() {
        let field_value = FieldValue::new_static("Name".to_string(), "".to_string(), FieldType::Text);
        let generated = GeneratedField {
            field_value,
            source_temp_id: "temp-1".to_string(),
            label_source: "default".to_string(),
            original_name: None,
        };

        let json = serde_json::to_string(&generated).expect("Serialization failed");
        // original_name should not be in JSON when None
        assert!(!json.contains("original_name"));
    }
}
