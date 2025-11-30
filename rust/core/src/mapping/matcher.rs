//! Mapping matcher - auto-mapping suggestions and URL pattern matching
//!
//! This module provides:
//! - Auto-mapping candidate suggestions based on field attributes
//! - URL pattern matching for site mappings
//! - Selector query generation for DOM element lookup

use crate::models::{DetectedField, FieldSelector, FieldType, FieldValue, SuggestedMapping};

/// Mapping service for field matching and URL pattern operations
pub struct MappingService;

impl MappingService {
    /// Generate auto-mapping suggestions between detected form fields and dataset fields
    ///
    /// # Arguments
    /// * `detected_fields` - Fields detected from the web page DOM
    /// * `dataset_fields` - Fields from the selected dataset
    ///
    /// # Returns
    /// A vector of suggested mappings sorted by confidence (highest first)
    pub fn suggest_mappings(
        detected_fields: &[DetectedField],
        dataset_fields: &[FieldValue],
    ) -> Vec<SuggestedMapping> {
        let mut suggestions = Vec::new();

        for detected in detected_fields {
            if let Some(suggestion) = Self::find_best_match(detected, dataset_fields) {
                suggestions.push(suggestion);
            }
        }

        // Sort by confidence (highest first), treating NaN as lowest
        suggestions.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        suggestions
    }

    /// Find the best matching dataset field for a detected field
    fn find_best_match(
        detected: &DetectedField,
        dataset_fields: &[FieldValue],
    ) -> Option<SuggestedMapping> {
        let mut best_match: Option<(f64, String, &FieldValue)> = None;

        for field in dataset_fields {
            if let Some((confidence, reason)) = Self::calculate_match_score(detected, field) {
                if best_match.is_none() || confidence > best_match.as_ref().unwrap().0 {
                    best_match = Some((confidence, reason, field));
                }
            }
        }

        best_match.map(|(confidence, reason, field)| SuggestedMapping {
            detected_field_id: detected.temp_id.clone(),
            field_value_id: field.id.clone(),
            confidence,
            reason,
        })
    }

    /// Calculate match score between a detected field and a dataset field
    ///
    /// Match priority:
    /// 1. name/id exact match with label (1.0)
    /// 2. autocomplete attribute match (0.9)
    /// 3. label text exact match (0.85)
    /// 4. name/id/placeholder contains label (0.7)
    /// 5. input type matches field type (0.5)
    fn calculate_match_score(
        detected: &DetectedField,
        field: &FieldValue,
    ) -> Option<(f64, String)> {
        let label_lower = field.label.to_lowercase();

        // Priority 1: name/id exact match with label (1.0)
        if let Some(ref name) = detected.name {
            if name.to_lowercase() == label_lower {
                return Some((1.0, "name属性が一致".to_string()));
            }
        }
        if let Some(ref id) = detected.id {
            if id.to_lowercase() == label_lower {
                return Some((1.0, "id属性が一致".to_string()));
            }
        }

        // Priority 2: autocomplete attribute match (0.9)
        if let Some(ref autocomplete) = detected.autocomplete {
            if let Some(expected_field_type) = Self::autocomplete_to_field_type(autocomplete) {
                if field.field_type == expected_field_type {
                    // Also check if label matches common patterns for this autocomplete
                    if Self::label_matches_autocomplete(&label_lower, autocomplete) {
                        return Some((0.9, "autocomplete属性が一致".to_string()));
                    }
                }
            }
        }

        // Priority 3: label text exact match (0.85)
        if let Some(ref label_text) = detected.label_text {
            if label_text.to_lowercase() == label_lower {
                return Some((0.85, "ラベルテキストが一致".to_string()));
            }
        }

        // Priority 4: name/id/placeholder contains label (0.7)
        if Self::field_attributes_contain_label(detected, &label_lower) {
            return Some((0.7, "部分一致".to_string()));
        }

        // Priority 5: input type matches field type (0.5)
        let detected_field_type = Self::input_type_to_field_type(&detected.tag_name, &detected.input_type);
        if detected_field_type == field.field_type {
            return Some((0.5, "タイプが一致".to_string()));
        }

        None
    }

    /// Check if label matches common patterns for an autocomplete value
    fn label_matches_autocomplete(label: &str, autocomplete: &str) -> bool {
        let label_patterns: &[(&str, &[&str])] = &[
            ("email", &["メール", "email", "eメール", "mail"]),
            ("tel", &["電話", "phone", "tel", "携帯"]),
            ("tel-national", &["電話", "phone", "tel", "携帯"]),
            ("name", &["名前", "氏名", "name", "お名前"]),
            ("given-name", &["名", "first", "名前"]),
            ("family-name", &["姓", "last", "苗字"]),
            ("username", &["ユーザー名", "username", "id", "ユーザーid"]),
            ("current-password", &["パスワード", "password", "pw"]),
            ("new-password", &["パスワード", "password", "新しいパスワード"]),
            ("postal-code", &["郵便番号", "zip", "postal"]),
            ("address-line1", &["住所", "address", "都道府県"]),
            ("street-address", &["住所", "address", "番地"]),
            ("bday", &["生年月日", "birthday", "誕生日"]),
        ];

        for (ac, patterns) in label_patterns {
            if autocomplete.to_lowercase() == *ac {
                return patterns.iter().any(|p| label.contains(p));
            }
        }

        false
    }

    /// Convert autocomplete attribute to FieldType
    fn autocomplete_to_field_type(autocomplete: &str) -> Option<FieldType> {
        match autocomplete.to_lowercase().as_str() {
            "email" => Some(FieldType::Email),
            "tel" | "tel-national" => Some(FieldType::Tel),
            "current-password" | "new-password" => Some(FieldType::Password),
            "bday" | "bday-day" | "bday-month" | "bday-year" => Some(FieldType::Date),
            "name" | "given-name" | "family-name" | "username" => Some(FieldType::Text),
            "postal-code" | "address-line1" | "street-address" => Some(FieldType::Text),
            _ => None,
        }
    }

    /// Convert HTML input type to FieldType
    fn input_type_to_field_type(tag_name: &str, input_type: &str) -> FieldType {
        match tag_name.to_lowercase().as_str() {
            "select" => FieldType::Select,
            "textarea" => FieldType::Textarea,
            "input" => match input_type.to_lowercase().as_str() {
                "email" => FieldType::Email,
                "password" => FieldType::Password,
                "number" => FieldType::Number,
                "tel" => FieldType::Tel,
                "date" | "datetime-local" => FieldType::Date,
                "checkbox" => FieldType::Checkbox,
                "radio" => FieldType::Radio,
                _ => FieldType::Text,
            },
            _ => FieldType::Text,
        }
    }

    /// Check if detected field attributes contain the label
    fn field_attributes_contain_label(detected: &DetectedField, label: &str) -> bool {
        if let Some(ref name) = detected.name {
            if name.to_lowercase().contains(label) || label.contains(&name.to_lowercase()) {
                return true;
            }
        }
        if let Some(ref id) = detected.id {
            if id.to_lowercase().contains(label) || label.contains(&id.to_lowercase()) {
                return true;
            }
        }
        if let Some(ref placeholder) = detected.placeholder {
            if placeholder.to_lowercase().contains(label) || label.contains(&placeholder.to_lowercase()) {
                return true;
            }
        }
        false
    }

    /// Match a URL against a pattern
    ///
    /// Supported patterns:
    /// - `*` wildcard for any characters
    /// - `*.example.com` matches any subdomain
    /// - `example.com/*` matches any path
    /// - Exact match
    ///
    /// # Arguments
    /// * `url` - The actual URL to match
    /// * `pattern` - The URL pattern
    ///
    /// # Returns
    /// `true` if the URL matches the pattern
    pub fn match_url_pattern(url: &str, pattern: &str) -> bool {
        // Normalize URLs by removing trailing slash
        let url = url.trim_end_matches('/');
        let pattern = pattern.trim_end_matches('/');

        // Exact match
        if url == pattern {
            return true;
        }

        // Fast path: simple wildcard matching without regex
        // This is much faster for the common case of patterns like "https://example.com/*"
        Self::simple_wildcard_match(url, pattern)
    }

    /// Simple wildcard matching without regex compilation
    ///
    /// Supports:
    /// - `*` matches any sequence of characters
    /// - All other characters match literally
    ///
    /// This is significantly faster than regex for simple patterns
    fn simple_wildcard_match(text: &str, pattern: &str) -> bool {
        let text_bytes = text.as_bytes();
        let pattern_bytes = pattern.as_bytes();

        let mut ti = 0; // text index
        let mut pi = 0; // pattern index
        let mut star_pi: Option<usize> = None; // position of last * in pattern
        let mut star_ti: Option<usize> = None; // position in text when * was matched

        while ti < text_bytes.len() {
            if pi < pattern_bytes.len() && (pattern_bytes[pi] == b'*') {
                // Found *, remember position and try to match zero characters
                star_pi = Some(pi);
                star_ti = Some(ti);
                pi += 1;
            } else if pi < pattern_bytes.len()
                && (pattern_bytes[pi] == text_bytes[ti] || pattern_bytes[pi] == b'?')
            {
                // Characters match, advance both
                ti += 1;
                pi += 1;
            } else if let (Some(spi), Some(sti)) = (star_pi, star_ti) {
                // Mismatch after *, backtrack and try matching one more char with *
                pi = spi + 1;
                star_ti = Some(sti + 1);
                ti = sti + 1;
            } else {
                // No match and no * to backtrack to
                return false;
            }
        }

        // Skip remaining *s in pattern
        while pi < pattern_bytes.len() && pattern_bytes[pi] == b'*' {
            pi += 1;
        }

        pi == pattern_bytes.len()
    }

    /// Convert a URL pattern to a regex pattern (kept for complex patterns if needed in future)
    #[allow(dead_code)]
    fn pattern_to_regex(pattern: &str) -> String {
        let mut result = String::from("^");

        for ch in pattern.chars() {
            match ch {
                '*' => result.push_str(".*"),
                '.' => result.push_str("\\."),
                '?' => result.push_str("\\?"),
                '+' => result.push_str("\\+"),
                '(' => result.push_str("\\("),
                ')' => result.push_str("\\)"),
                '[' => result.push_str("\\["),
                ']' => result.push_str("\\]"),
                '{' => result.push_str("\\{"),
                '}' => result.push_str("\\}"),
                '^' => result.push_str("\\^"),
                '$' => result.push_str("\\$"),
                '|' => result.push_str("\\|"),
                '\\' => result.push_str("\\\\"),
                _ => result.push(ch),
            }
        }

        result.push('$');
        result
    }

    /// Build a CSS selector query from a FieldSelector
    ///
    /// # Arguments
    /// * `selector` - The field selector configuration
    ///
    /// # Returns
    /// A string that can be used with document.querySelector
    pub fn build_selector_query(selector: &FieldSelector) -> String {
        match selector {
            FieldSelector::Css { value } => value.clone(),
            FieldSelector::Xpath { value } => {
                // XPath needs to be handled separately in JS, return as-is with marker
                format!("xpath:{}", value)
            }
            FieldSelector::Attributes {
                name,
                id,
                placeholder,
                label_text: _,
            } => {
                // Build CSS selector from attributes
                // Priority: id > name > placeholder
                if let Some(id) = id {
                    if !id.is_empty() {
                        return format!("#{}", Self::escape_css_selector(id));
                    }
                }
                if let Some(name) = name {
                    if !name.is_empty() {
                        return format!("[name=\"{}\"]", Self::escape_attribute_value(name));
                    }
                }
                if let Some(placeholder) = placeholder {
                    if !placeholder.is_empty() {
                        return format!(
                            "[placeholder=\"{}\"]",
                            Self::escape_attribute_value(placeholder)
                        );
                    }
                }
                // Fallback: empty selector (should not happen in practice)
                String::new()
            }
        }
    }

    /// Escape special characters in CSS selector ID
    fn escape_css_selector(s: &str) -> String {
        let mut result = String::new();
        for ch in s.chars() {
            match ch {
                '!' | '"' | '#' | '$' | '%' | '&' | '\'' | '(' | ')' | '*' | '+' | ',' | '.'
                | '/' | ':' | ';' | '<' | '=' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '`'
                | '{' | '|' | '}' | '~' => {
                    result.push('\\');
                    result.push(ch);
                }
                _ if ch.is_whitespace() => {
                    result.push('\\');
                    result.push(' ');
                }
                _ => result.push(ch),
            }
        }
        result
    }

    /// Escape special characters in attribute value
    fn escape_attribute_value(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FieldValueType, FieldValue};

    // Helper function to create a detected field
    fn create_detected_field(
        temp_id: &str,
        tag_name: &str,
        input_type: &str,
        name: Option<&str>,
        id: Option<&str>,
        placeholder: Option<&str>,
        label_text: Option<&str>,
        autocomplete: Option<&str>,
    ) -> DetectedField {
        DetectedField {
            temp_id: temp_id.to_string(),
            tag_name: tag_name.to_string(),
            input_type: input_type.to_string(),
            name: name.map(|s| s.to_string()),
            id: id.map(|s| s.to_string()),
            placeholder: placeholder.map(|s| s.to_string()),
            label_text: label_text.map(|s| s.to_string()),
            autocomplete: autocomplete.map(|s| s.to_string()),
            is_hidden: false,
            css_selector: format!("#{}", temp_id),
        }
    }

    // Helper function to create a field value
    fn create_field_value(id: &str, label: &str, field_type: FieldType) -> FieldValue {
        FieldValue {
            id: id.to_string(),
            label: label.to_string(),
            value: FieldValueType::Static {
                value: "test".to_string(),
            },
            field_type,
        }
    }

    // ==================== Task 6.1: Auto-mapping suggestion tests ====================

    #[test]
    fn test_exact_name_match_returns_confidence_1_0() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "email",
            Some("email"), // name matches label exactly
            None,
            None,
            None,
            None,
        );
        let field = create_field_value("field-1", "email", FieldType::Email);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 1.0);
        assert_eq!(suggestions[0].reason, "name属性が一致");
    }

    #[test]
    fn test_exact_id_match_returns_confidence_1_0() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "email",
            None,
            Some("メール"), // id matches label exactly
            None,
            None,
            None,
        );
        let field = create_field_value("field-1", "メール", FieldType::Email);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 1.0);
        assert_eq!(suggestions[0].reason, "id属性が一致");
    }

    #[test]
    fn test_autocomplete_match_returns_confidence_0_9() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "email",
            None,
            None,
            None,
            None,
            Some("email"), // autocomplete attribute
        );
        let field = create_field_value("field-1", "メール", FieldType::Email);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.9);
        assert_eq!(suggestions[0].reason, "autocomplete属性が一致");
    }

    #[test]
    fn test_label_text_match_returns_confidence_0_85() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "text",
            None,
            None,
            None,
            Some("お名前"), // label text matches
            None,
        );
        let field = create_field_value("field-1", "お名前", FieldType::Text);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.85);
        assert_eq!(suggestions[0].reason, "ラベルテキストが一致");
    }

    #[test]
    fn test_partial_match_returns_confidence_0_7() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "text",
            Some("user_email_address"), // name contains "email"
            None,
            None,
            None,
            None,
        );
        let field = create_field_value("field-1", "email", FieldType::Text);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.7);
        assert_eq!(suggestions[0].reason, "部分一致");
    }

    #[test]
    fn test_type_match_returns_confidence_0_5() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "email",
            None,
            None,
            None,
            None,
            None,
        );
        let field = create_field_value("field-1", "some_label", FieldType::Email);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.5);
        assert_eq!(suggestions[0].reason, "タイプが一致");
    }

    #[test]
    fn test_no_match_returns_empty() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "text",
            Some("unrelated"),
            None,
            None,
            None,
            None,
        );
        let field = create_field_value("field-1", "something_else", FieldType::Password);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 0);
    }

    #[test]
    fn test_best_match_is_selected() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "email",
            Some("email"), // exact match (1.0) should win over type match (0.5)
            None,
            None,
            None,
            None,
        );
        // Two candidate fields - exact match should be preferred
        let field1 = create_field_value("field-1", "email", FieldType::Email);
        let field2 = create_field_value("field-2", "other", FieldType::Email);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field1, field2]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].field_value_id, "field-1");
        assert_eq!(suggestions[0].confidence, 1.0);
    }

    #[test]
    fn test_multiple_detected_fields() {
        let detected1 = create_detected_field(
            "temp-1",
            "input",
            "email",
            Some("email"),
            None,
            None,
            None,
            None,
        );
        let detected2 = create_detected_field(
            "temp-2",
            "input",
            "password",
            Some("password"),
            None,
            None,
            None,
            None,
        );

        let field1 = create_field_value("field-1", "email", FieldType::Email);
        let field2 = create_field_value("field-2", "password", FieldType::Password);

        let suggestions =
            MappingService::suggest_mappings(&[detected1, detected2], &[field1, field2]);

        assert_eq!(suggestions.len(), 2);
        // Both should have confidence 1.0
        assert!(suggestions.iter().all(|s| s.confidence == 1.0));
    }

    #[test]
    fn test_autocomplete_tel_mapping() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "tel",
            None,
            None,
            None,
            None,
            Some("tel"),
        );
        let field = create_field_value("field-1", "電話", FieldType::Tel);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.9);
    }

    #[test]
    fn test_autocomplete_password_mapping() {
        let detected = create_detected_field(
            "temp-1",
            "input",
            "password",
            None,
            None,
            None,
            None,
            Some("current-password"),
        );
        let field = create_field_value("field-1", "パスワード", FieldType::Password);

        let suggestions = MappingService::suggest_mappings(&[detected], &[field]);

        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].confidence, 0.9);
    }

    #[test]
    fn test_suggestions_sorted_by_confidence() {
        // Create fields with different match levels
        let detected1 = create_detected_field(
            "temp-1",
            "input",
            "text",
            None,
            None,
            None,
            Some("名前"), // label match (0.85)
            None,
        );
        let detected2 = create_detected_field(
            "temp-2",
            "input",
            "email",
            Some("email"), // exact match (1.0)
            None,
            None,
            None,
            None,
        );

        let field1 = create_field_value("field-1", "名前", FieldType::Text);
        let field2 = create_field_value("field-2", "email", FieldType::Email);

        let suggestions =
            MappingService::suggest_mappings(&[detected1, detected2], &[field1, field2]);

        assert_eq!(suggestions.len(), 2);
        // Higher confidence should come first
        assert!(suggestions[0].confidence >= suggestions[1].confidence);
        assert_eq!(suggestions[0].confidence, 1.0);
    }

    // ==================== Task 6.2: URL pattern matching tests ====================

    #[test]
    fn test_url_exact_match() {
        assert!(MappingService::match_url_pattern(
            "https://example.com",
            "https://example.com"
        ));
    }

    #[test]
    fn test_url_exact_match_with_path() {
        assert!(MappingService::match_url_pattern(
            "https://example.com/login",
            "https://example.com/login"
        ));
    }

    #[test]
    fn test_url_trailing_slash_ignored() {
        assert!(MappingService::match_url_pattern(
            "https://example.com/",
            "https://example.com"
        ));
        assert!(MappingService::match_url_pattern(
            "https://example.com",
            "https://example.com/"
        ));
    }

    #[test]
    fn test_url_wildcard_subdomain() {
        assert!(MappingService::match_url_pattern(
            "https://app.example.com",
            "https://*.example.com"
        ));
        assert!(MappingService::match_url_pattern(
            "https://www.example.com",
            "https://*.example.com"
        ));
    }

    #[test]
    fn test_url_wildcard_path() {
        assert!(MappingService::match_url_pattern(
            "https://example.com/login",
            "https://example.com/*"
        ));
        assert!(MappingService::match_url_pattern(
            "https://example.com/users/profile",
            "https://example.com/*"
        ));
    }

    #[test]
    fn test_url_wildcard_middle_path() {
        assert!(MappingService::match_url_pattern(
            "https://example.com/users/123/profile",
            "https://example.com/users/*/profile"
        ));
    }

    #[test]
    fn test_url_no_match() {
        assert!(!MappingService::match_url_pattern(
            "https://other.com",
            "https://example.com"
        ));
    }

    #[test]
    fn test_url_partial_no_match() {
        // Pattern should match entire URL, not just part
        assert!(!MappingService::match_url_pattern(
            "https://example.com/extra",
            "https://example.com"
        ));
    }

    #[test]
    fn test_url_pattern_with_query_params() {
        assert!(MappingService::match_url_pattern(
            "https://example.com/search?q=test",
            "https://example.com/search*"
        ));
    }

    // ==================== Task 6.3: Selector query generation tests ====================

    #[test]
    fn test_build_selector_css() {
        let selector = FieldSelector::Css {
            value: "#email-input".to_string(),
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "#email-input"
        );
    }

    #[test]
    fn test_build_selector_xpath() {
        let selector = FieldSelector::Xpath {
            value: "//input[@name='email']".to_string(),
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "xpath://input[@name='email']"
        );
    }

    #[test]
    fn test_build_selector_attributes_id() {
        let selector = FieldSelector::Attributes {
            name: None,
            id: Some("email-field".to_string()),
            placeholder: None,
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "#email-field"
        );
    }

    #[test]
    fn test_build_selector_attributes_name() {
        let selector = FieldSelector::Attributes {
            name: Some("email".to_string()),
            id: None,
            placeholder: None,
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "[name=\"email\"]"
        );
    }

    #[test]
    fn test_build_selector_attributes_placeholder() {
        let selector = FieldSelector::Attributes {
            name: None,
            id: None,
            placeholder: Some("Enter email".to_string()),
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "[placeholder=\"Enter email\"]"
        );
    }

    #[test]
    fn test_build_selector_attributes_priority() {
        // id should take priority over name and placeholder
        let selector = FieldSelector::Attributes {
            name: Some("email_name".to_string()),
            id: Some("email_id".to_string()),
            placeholder: Some("email placeholder".to_string()),
            label_text: Some("Email".to_string()),
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "#email_id"
        );
    }

    #[test]
    fn test_build_selector_attributes_name_fallback() {
        // name should be used if id is empty
        let selector = FieldSelector::Attributes {
            name: Some("email_name".to_string()),
            id: Some("".to_string()),
            placeholder: Some("email placeholder".to_string()),
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "[name=\"email_name\"]"
        );
    }

    #[test]
    fn test_build_selector_escapes_special_chars_in_id() {
        let selector = FieldSelector::Attributes {
            name: None,
            id: Some("field.with.dots".to_string()),
            placeholder: None,
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "#field\\.with\\.dots"
        );
    }

    #[test]
    fn test_build_selector_escapes_quotes_in_name() {
        let selector = FieldSelector::Attributes {
            name: Some("field\"with\"quotes".to_string()),
            id: None,
            placeholder: None,
            label_text: None,
        };
        assert_eq!(
            MappingService::build_selector_query(&selector),
            "[name=\"field\\\"with\\\"quotes\"]"
        );
    }

    #[test]
    fn test_build_selector_empty_attributes() {
        let selector = FieldSelector::Attributes {
            name: None,
            id: None,
            placeholder: None,
            label_text: None,
        };
        assert_eq!(MappingService::build_selector_query(&selector), "");
    }

    // ==================== Field type classification tests ====================

    #[test]
    fn test_input_type_to_field_type_email() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "email"),
            FieldType::Email
        );
    }

    #[test]
    fn test_input_type_to_field_type_password() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "password"),
            FieldType::Password
        );
    }

    #[test]
    fn test_input_type_to_field_type_number() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "number"),
            FieldType::Number
        );
    }

    #[test]
    fn test_input_type_to_field_type_tel() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "tel"),
            FieldType::Tel
        );
    }

    #[test]
    fn test_input_type_to_field_type_date() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "date"),
            FieldType::Date
        );
    }

    #[test]
    fn test_input_type_to_field_type_checkbox() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "checkbox"),
            FieldType::Checkbox
        );
    }

    #[test]
    fn test_input_type_to_field_type_radio() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "radio"),
            FieldType::Radio
        );
    }

    #[test]
    fn test_tag_name_select() {
        assert_eq!(
            MappingService::input_type_to_field_type("select", ""),
            FieldType::Select
        );
    }

    #[test]
    fn test_tag_name_textarea() {
        assert_eq!(
            MappingService::input_type_to_field_type("textarea", ""),
            FieldType::Textarea
        );
    }

    #[test]
    fn test_input_type_text_default() {
        assert_eq!(
            MappingService::input_type_to_field_type("input", "text"),
            FieldType::Text
        );
        assert_eq!(
            MappingService::input_type_to_field_type("input", "unknown"),
            FieldType::Text
        );
    }
}
