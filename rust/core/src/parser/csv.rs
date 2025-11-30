//! CSV import/export functionality
//!
//! CSV format uses the following columns:
//! - dataset_name: Name of the dataset
//! - field_label: Label of the field
//! - field_type: Type of the field (text, email, password, etc.)
//! - value_type: "static" or "dynamic"
//! - value: The value or dynamic rule notation
//!
//! ## Dynamic Rule Notation
//!
//! Dynamic values use special notation:
//! - Sequence: `[SEQ:prefix:suffix:start:increment]`
//! - Random String: `[RND_STR:length:charset]` (charset: u=upper, l=lower, d=digit, s=symbol)
//! - Random Number: `[RND_NUM:min:max]`
//! - Timestamp: `[TS:format]`
//! - UUID: `[UUID]`

use crate::models::{CharsetFlags, DataSet, DynamicRule, FieldType, FieldValue, FieldValueType};
use super::{ExportOptions, ImportError, ImportResult, ParseError};
use std::collections::HashMap;
use uuid::Uuid;
use chrono::Utc;

/// CSV header columns
const CSV_HEADERS: [&str; 5] = ["dataset_name", "field_label", "field_type", "value_type", "value"];

/// Mask for sensitive values
const SENSITIVE_MASK: &str = "*****";

/// Export datasets to CSV format
///
/// # Arguments
/// * `datasets` - Datasets to export
/// * `options` - Export options (sensitive data handling)
///
/// # Returns
/// CSV string containing the exported data
pub fn export_csv(datasets: &[DataSet], options: &ExportOptions) -> String {
    let mut writer = csv::WriterBuilder::new()
        .quote_style(csv::QuoteStyle::Necessary)
        .from_writer(vec![]);

    // Write header
    writer.write_record(&CSV_HEADERS).expect("Failed to write CSV header");

    for dataset in datasets {
        for field in &dataset.fields {
            let (value_type, value) = format_field_value(field, options);
            writer
                .write_record(&[
                    &dataset.name,
                    &field.label,
                    &format_field_type(&field.field_type),
                    &value_type,
                    &value,
                ])
                .expect("Failed to write CSV record");
        }
    }

    String::from_utf8(writer.into_inner().expect("Failed to finish CSV"))
        .expect("Invalid UTF-8 in CSV output")
}

/// Import datasets from CSV format
///
/// # Arguments
/// * `content` - CSV string to parse
///
/// # Returns
/// ImportResult with parsed datasets and any warnings
pub fn import_csv(content: &str) -> Result<ImportResult, ImportError> {
    if content.trim().is_empty() {
        return Err(ImportError::EmptyData);
    }

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .quote(b'"')
        .escape(None)
        .double_quote(true)
        .from_reader(content.as_bytes());

    // Verify headers
    let headers = reader.headers().map_err(|e| ImportError::CsvError(e.to_string()))?;
    let expected_headers: Vec<&str> = CSV_HEADERS.to_vec();
    let actual_headers: Vec<&str> = headers.iter().collect();

    if actual_headers.len() < expected_headers.len() {
        return Err(ImportError::parse_error(
            1,
            1,
            format!(
                "Invalid CSV headers. Expected: {:?}, Got: {:?}",
                expected_headers, actual_headers
            ),
        ));
    }

    // Group records by dataset name
    let mut datasets_map: HashMap<String, Vec<FieldValue>> = HashMap::new();
    let mut warnings = Vec::new();
    let mut line_number = 1; // Header is line 1

    for result in reader.records() {
        line_number += 1;
        let record = result.map_err(|e| {
            ImportError::parse_error(line_number, 1, format!("CSV parse error: {}", e))
        })?;

        if record.len() < 5 {
            warnings.push(format!("Line {}: Incomplete record, skipping", line_number));
            continue;
        }

        let dataset_name = record.get(0).unwrap_or("").trim();
        let field_label = record.get(1).unwrap_or("").trim();
        let field_type_str = record.get(2).unwrap_or("").trim();
        let value_type_str = record.get(3).unwrap_or("").trim();
        let value_str = record.get(4).unwrap_or("").trim();

        if dataset_name.is_empty() || field_label.is_empty() {
            warnings.push(format!(
                "Line {}: Missing dataset_name or field_label, skipping",
                line_number
            ));
            continue;
        }

        let field_type = match parse_field_type(field_type_str) {
            Ok(ft) => ft,
            Err(e) => {
                warnings.push(format!("Line {}: {}, using 'text'", line_number, e));
                FieldType::Text
            }
        };

        let field_value = match value_type_str {
            "dynamic" => {
                match parse_dynamic_value(value_str) {
                    Ok(rule) => FieldValueType::Dynamic { rule },
                    Err(e) => {
                        warnings.push(format!(
                            "Line {}: Failed to parse dynamic value: {}. Using as static.",
                            line_number, e
                        ));
                        FieldValueType::Static {
                            value: value_str.to_string(),
                        }
                    }
                }
            }
            _ => FieldValueType::Static {
                value: value_str.to_string(),
            },
        };

        let field = FieldValue {
            id: Uuid::new_v4().to_string(),
            label: field_label.to_string(),
            value: field_value,
            field_type,
        };

        datasets_map
            .entry(dataset_name.to_string())
            .or_default()
            .push(field);
    }

    // Convert to DataSet objects
    let now = Utc::now().to_rfc3339();
    let datasets: Vec<DataSet> = datasets_map
        .into_iter()
        .map(|(name, fields)| DataSet {
            id: Uuid::new_v4().to_string(),
            name,
            description: None,
            fields,
            tags: vec![],
            is_template: false,
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .collect();

    Ok(ImportResult::with_warnings(datasets, warnings))
}

/// Format a field value for CSV export
fn format_field_value(field: &FieldValue, options: &ExportOptions) -> (String, String) {
    // Handle sensitive fields
    if options.exclude_sensitive && field.field_type == FieldType::Password {
        return ("static".to_string(), SENSITIVE_MASK.to_string());
    }

    match &field.value {
        FieldValueType::Static { value } => ("static".to_string(), value.clone()),
        FieldValueType::Dynamic { rule } => ("dynamic".to_string(), format_dynamic_rule(rule)),
    }
}

/// Format a dynamic rule to CSV notation
fn format_dynamic_rule(rule: &DynamicRule) -> String {
    match rule {
        DynamicRule::Sequence {
            prefix,
            suffix,
            start,
            increment,
            ..
        } => format!("[SEQ:{}:{}:{}:{}]", prefix, suffix, start, increment),
        DynamicRule::RandomString { length, charset } => {
            let charset_str = format_charset(charset);
            format!("[RND_STR:{}:{}]", length, charset_str)
        }
        DynamicRule::RandomNumber { min, max } => format!("[RND_NUM:{}:{}]", min, max),
        DynamicRule::Timestamp { format } => format!("[TS:{}]", format),
        DynamicRule::Uuid => "[UUID]".to_string(),
    }
}

/// Format charset flags to string notation
fn format_charset(charset: &CharsetFlags) -> String {
    let mut s = String::new();
    if charset.uppercase {
        s.push('u');
    }
    if charset.lowercase {
        s.push('l');
    }
    if charset.digits {
        s.push('d');
    }
    if charset.symbols {
        s.push('s');
    }
    if s.is_empty() {
        s = "l".to_string(); // Default to lowercase if nothing specified
    }
    s
}

/// Format field type to string
fn format_field_type(field_type: &FieldType) -> String {
    match field_type {
        FieldType::Text => "text",
        FieldType::Email => "email",
        FieldType::Password => "password",
        FieldType::Number => "number",
        FieldType::Tel => "tel",
        FieldType::Date => "date",
        FieldType::Select => "select",
        FieldType::Radio => "radio",
        FieldType::Checkbox => "checkbox",
        FieldType::Textarea => "textarea",
    }
    .to_string()
}

/// Parse field type from string
fn parse_field_type(s: &str) -> Result<FieldType, ParseError> {
    match s.to_lowercase().as_str() {
        "text" => Ok(FieldType::Text),
        "email" => Ok(FieldType::Email),
        "password" => Ok(FieldType::Password),
        "number" => Ok(FieldType::Number),
        "tel" | "phone" => Ok(FieldType::Tel),
        "date" => Ok(FieldType::Date),
        "select" => Ok(FieldType::Select),
        "radio" => Ok(FieldType::Radio),
        "checkbox" => Ok(FieldType::Checkbox),
        "textarea" => Ok(FieldType::Textarea),
        _ => Err(ParseError::invalid_value("field_type", format!("Unknown type: {}", s))),
    }
}

/// Parse dynamic value notation to DynamicRule
pub fn parse_dynamic_value(value: &str) -> Result<DynamicRule, ParseError> {
    let value = value.trim();

    if !value.starts_with('[') || !value.ends_with(']') {
        return Err(ParseError::invalid_format(
            "dynamic",
            "Must be enclosed in square brackets",
        ));
    }

    let inner = &value[1..value.len() - 1];

    if inner.starts_with("SEQ:") {
        parse_sequence_rule(&inner[4..])
    } else if inner.starts_with("RND_STR:") {
        parse_random_string_rule(&inner[8..])
    } else if inner.starts_with("RND_NUM:") {
        parse_random_number_rule(&inner[8..])
    } else if inner.starts_with("TS:") {
        parse_timestamp_rule(&inner[3..])
    } else if inner == "UUID" {
        Ok(DynamicRule::Uuid)
    } else {
        Err(ParseError::UnknownRuleType(
            inner.split(':').next().unwrap_or(inner).to_string(),
        ))
    }
}

/// Parse sequence rule: prefix:suffix:start:increment
fn parse_sequence_rule(inner: &str) -> Result<DynamicRule, ParseError> {
    let parts: Vec<&str> = inner.split(':').collect();
    if parts.len() != 4 {
        return Err(ParseError::invalid_format(
            "SEQ",
            "requires 4 parameters (prefix:suffix:start:increment)",
        ));
    }

    let start: i64 = parts[2]
        .parse()
        .map_err(|_| ParseError::invalid_value("start", "must be an integer"))?;

    let increment: i64 = parts[3]
        .parse()
        .map_err(|_| ParseError::invalid_value("increment", "must be an integer"))?;

    Ok(DynamicRule::Sequence {
        prefix: parts[0].to_string(),
        suffix: parts[1].to_string(),
        start,
        increment,
        current: start, // Start with initial value
    })
}

/// Parse random string rule: length:charset
fn parse_random_string_rule(inner: &str) -> Result<DynamicRule, ParseError> {
    let parts: Vec<&str> = inner.split(':').collect();
    if parts.len() != 2 {
        return Err(ParseError::invalid_format(
            "RND_STR",
            "requires 2 parameters (length:charset)",
        ));
    }

    let length: u32 = parts[0]
        .parse()
        .map_err(|_| ParseError::invalid_value("length", "must be a positive integer"))?;

    let charset = parse_charset(parts[1])?;

    Ok(DynamicRule::RandomString { length, charset })
}

/// Parse charset string to CharsetFlags
fn parse_charset(s: &str) -> Result<CharsetFlags, ParseError> {
    let mut flags = CharsetFlags::default();

    for c in s.chars() {
        match c {
            'u' | 'U' => flags.uppercase = true,
            'l' | 'L' => flags.lowercase = true,
            'd' | 'D' => flags.digits = true,
            's' | 'S' => flags.symbols = true,
            _ => {
                return Err(ParseError::invalid_value(
                    "charset",
                    format!("Unknown charset flag: {}", c),
                ))
            }
        }
    }

    Ok(flags)
}

/// Parse random number rule: min:max
fn parse_random_number_rule(inner: &str) -> Result<DynamicRule, ParseError> {
    let parts: Vec<&str> = inner.split(':').collect();
    if parts.len() != 2 {
        return Err(ParseError::invalid_format(
            "RND_NUM",
            "requires 2 parameters (min:max)",
        ));
    }

    let min: i64 = parts[0]
        .parse()
        .map_err(|_| ParseError::invalid_value("min", "must be an integer"))?;

    let max: i64 = parts[1]
        .parse()
        .map_err(|_| ParseError::invalid_value("max", "must be an integer"))?;

    Ok(DynamicRule::RandomNumber { min, max })
}

/// Parse timestamp rule: format
fn parse_timestamp_rule(inner: &str) -> Result<DynamicRule, ParseError> {
    if inner.is_empty() {
        return Err(ParseError::missing_parameter("TS", "format"));
    }

    Ok(DynamicRule::Timestamp {
        format: inner.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
            tags: vec!["test".to_string()],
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
    fn test_export_csv_basic() {
        let datasets = vec![create_test_dataset()];
        let options = ExportOptions::default();

        let csv = export_csv(&datasets, &options);

        assert!(csv.contains("dataset_name"));
        assert!(csv.contains("Test Dataset"));
        assert!(csv.contains("test@example.com"));
        assert!(csv.contains("email"));
        assert!(csv.contains("static"));
    }

    #[test]
    fn test_export_csv_with_sensitive_mask() {
        let datasets = vec![create_test_dataset()];
        let options = ExportOptions {
            exclude_sensitive: true,
            include_mappings: false,
        };

        let csv = export_csv(&datasets, &options);

        assert!(csv.contains("test@example.com"));
        assert!(!csv.contains("secret123"));
        assert!(csv.contains("*****"));
    }

    #[test]
    fn test_export_csv_dynamic_rules() {
        let datasets = vec![create_dynamic_dataset()];
        let options = ExportOptions::default();

        let csv = export_csv(&datasets, &options);

        assert!(csv.contains("dynamic"));
        assert!(csv.contains("[SEQ:test+:@example.com:1:1]"));
        assert!(csv.contains("[RND_STR:8:ld]"));
    }

    #[test]
    fn test_export_csv_empty() {
        let datasets: Vec<DataSet> = vec![];
        let options = ExportOptions::default();

        let csv = export_csv(&datasets, &options);

        // Should only have header
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("dataset_name"));
    }

    // ========================================
    // Import tests
    // ========================================

    #[test]
    fn test_import_csv_basic() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test Dataset,Email,email,static,test@example.com
Test Dataset,Name,text,static,John Doe"#;

        let result = import_csv(csv).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "Test Dataset");
        assert_eq!(result.datasets[0].fields.len(), 2);
    }

    #[test]
    fn test_import_csv_multiple_datasets() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Dataset A,Email,email,static,a@example.com
Dataset B,Email,email,static,b@example.com
Dataset A,Name,text,static,Alice"#;

        let result = import_csv(csv).unwrap();

        assert_eq!(result.datasets.len(), 2);

        let dataset_a = result
            .datasets
            .iter()
            .find(|d| d.name == "Dataset A")
            .unwrap();
        assert_eq!(dataset_a.fields.len(), 2);

        let dataset_b = result
            .datasets
            .iter()
            .find(|d| d.name == "Dataset B")
            .unwrap();
        assert_eq!(dataset_b.fields.len(), 1);
    }

    #[test]
    fn test_import_csv_dynamic_sequence() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Email,email,dynamic,"[SEQ:test+:@example.com:1:1]""#;

        let result = import_csv(csv).unwrap();
        let field = &result.datasets[0].fields[0];

        if let FieldValueType::Dynamic { rule } = &field.value {
            if let DynamicRule::Sequence {
                prefix,
                suffix,
                start,
                increment,
                current,
            } = rule
            {
                assert_eq!(prefix, "test+");
                assert_eq!(suffix, "@example.com");
                assert_eq!(*start, 1);
                assert_eq!(*increment, 1);
                assert_eq!(*current, 1); // Current should be set to start on import
            } else {
                panic!("Expected Sequence rule");
            }
        } else {
            panic!("Expected Dynamic value");
        }
    }

    #[test]
    fn test_import_csv_dynamic_random_string() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Username,text,dynamic,[RND_STR:10:uld]"#;

        let result = import_csv(csv).unwrap();
        let field = &result.datasets[0].fields[0];

        if let FieldValueType::Dynamic { rule } = &field.value {
            if let DynamicRule::RandomString { length, charset } = rule {
                assert_eq!(*length, 10);
                assert!(charset.uppercase);
                assert!(charset.lowercase);
                assert!(charset.digits);
                assert!(!charset.symbols);
            } else {
                panic!("Expected RandomString rule");
            }
        } else {
            panic!("Expected Dynamic value");
        }
    }

    #[test]
    fn test_import_csv_dynamic_random_number() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Age,number,dynamic,[RND_NUM:18:65]"#;

        let result = import_csv(csv).unwrap();
        let field = &result.datasets[0].fields[0];

        if let FieldValueType::Dynamic { rule } = &field.value {
            if let DynamicRule::RandomNumber { min, max } = rule {
                assert_eq!(*min, 18);
                assert_eq!(*max, 65);
            } else {
                panic!("Expected RandomNumber rule");
            }
        } else {
            panic!("Expected Dynamic value");
        }
    }

    #[test]
    fn test_import_csv_dynamic_timestamp() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Date,date,dynamic,[TS:YYYY-MM-DD]"#;

        let result = import_csv(csv).unwrap();
        let field = &result.datasets[0].fields[0];

        if let FieldValueType::Dynamic { rule } = &field.value {
            if let DynamicRule::Timestamp { format } = rule {
                assert_eq!(format, "YYYY-MM-DD");
            } else {
                panic!("Expected Timestamp rule");
            }
        } else {
            panic!("Expected Dynamic value");
        }
    }

    #[test]
    fn test_import_csv_dynamic_uuid() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,ID,text,dynamic,[UUID]"#;

        let result = import_csv(csv).unwrap();
        let field = &result.datasets[0].fields[0];

        assert!(matches!(
            &field.value,
            FieldValueType::Dynamic {
                rule: DynamicRule::Uuid
            }
        ));
    }

    #[test]
    fn test_import_csv_empty() {
        let result = import_csv("");

        assert!(matches!(result, Err(ImportError::EmptyData)));
    }

    #[test]
    fn test_import_csv_invalid_headers() {
        let csv = "wrong,headers\na,b";

        let result = import_csv(csv);

        assert!(matches!(result, Err(ImportError::ParseError { .. })));
    }

    #[test]
    fn test_import_csv_missing_fields_warning() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Email,email,static,test@example.com
,MissingName,text,static,value"#;

        let result = import_csv(csv).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("Missing"));
    }

    #[test]
    fn test_import_csv_unknown_field_type_warning() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Field,unknown_type,static,value"#;

        let result = import_csv(csv).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].fields[0].field_type, FieldType::Text);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("using 'text'"));
    }

    #[test]
    fn test_import_csv_invalid_dynamic_rule_warning() {
        let csv = r#"dataset_name,field_label,field_type,value_type,value
Test,Field,text,dynamic,not_a_valid_rule"#;

        let result = import_csv(csv).unwrap();

        // Should fall back to static
        assert_eq!(result.datasets.len(), 1);
        if let FieldValueType::Static { value } = &result.datasets[0].fields[0].value {
            assert_eq!(value, "not_a_valid_rule");
        } else {
            panic!("Expected Static value");
        }
        assert_eq!(result.warnings.len(), 1);
    }

    // ========================================
    // Roundtrip tests
    // ========================================

    #[test]
    fn test_csv_roundtrip_static() {
        let original = vec![create_test_dataset()];
        let csv = export_csv(&original, &ExportOptions::default());

        let imported = import_csv(&csv).unwrap();

        // Dataset name and field labels should match
        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].name, original[0].name);
        assert_eq!(
            imported.datasets[0].fields.len(),
            original[0].fields.len()
        );

        // Check field values
        for (imported_field, original_field) in imported.datasets[0]
            .fields
            .iter()
            .zip(original[0].fields.iter())
        {
            assert_eq!(imported_field.label, original_field.label);
            assert_eq!(imported_field.field_type, original_field.field_type);
        }
    }

    #[test]
    fn test_csv_roundtrip_dynamic() {
        let original = vec![create_dynamic_dataset()];
        let csv = export_csv(&original, &ExportOptions::default());

        let imported = import_csv(&csv).unwrap();

        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].fields.len(), 2);

        // Check sequence rule
        if let FieldValueType::Dynamic { rule } = &imported.datasets[0].fields[0].value {
            if let DynamicRule::Sequence { prefix, suffix, .. } = rule {
                assert_eq!(prefix, "test+");
                assert_eq!(suffix, "@example.com");
            } else {
                panic!("Expected Sequence rule");
            }
        }

        // Check random string rule
        if let FieldValueType::Dynamic { rule } = &imported.datasets[0].fields[1].value {
            if let DynamicRule::RandomString { length, charset } = rule {
                assert_eq!(*length, 8);
                assert!(charset.lowercase);
                assert!(charset.digits);
            } else {
                panic!("Expected RandomString rule");
            }
        }
    }

    // ========================================
    // Parse dynamic value tests
    // ========================================

    #[test]
    fn test_parse_dynamic_value_sequence() {
        let result = parse_dynamic_value("[SEQ:pre:suf:10:5]").unwrap();

        if let DynamicRule::Sequence {
            prefix,
            suffix,
            start,
            increment,
            current,
        } = result
        {
            assert_eq!(prefix, "pre");
            assert_eq!(suffix, "suf");
            assert_eq!(start, 10);
            assert_eq!(increment, 5);
            assert_eq!(current, 10);
        } else {
            panic!("Expected Sequence");
        }
    }

    #[test]
    fn test_parse_dynamic_value_random_string() {
        let result = parse_dynamic_value("[RND_STR:15:ulds]").unwrap();

        if let DynamicRule::RandomString { length, charset } = result {
            assert_eq!(length, 15);
            assert!(charset.uppercase);
            assert!(charset.lowercase);
            assert!(charset.digits);
            assert!(charset.symbols);
        } else {
            panic!("Expected RandomString");
        }
    }

    #[test]
    fn test_parse_dynamic_value_random_number() {
        let result = parse_dynamic_value("[RND_NUM:-100:100]").unwrap();

        if let DynamicRule::RandomNumber { min, max } = result {
            assert_eq!(min, -100);
            assert_eq!(max, 100);
        } else {
            panic!("Expected RandomNumber");
        }
    }

    #[test]
    fn test_parse_dynamic_value_timestamp() {
        let result = parse_dynamic_value("[TS:YYYY/MM/DD HH:mm:ss]").unwrap();

        if let DynamicRule::Timestamp { format } = result {
            assert_eq!(format, "YYYY/MM/DD HH:mm:ss");
        } else {
            panic!("Expected Timestamp");
        }
    }

    #[test]
    fn test_parse_dynamic_value_uuid() {
        let result = parse_dynamic_value("[UUID]").unwrap();
        assert!(matches!(result, DynamicRule::Uuid));
    }

    #[test]
    fn test_parse_dynamic_value_invalid_format() {
        let result = parse_dynamic_value("not_bracketed");
        assert!(matches!(
            result,
            Err(ParseError::InvalidFormat { .. })
        ));
    }

    #[test]
    fn test_parse_dynamic_value_unknown_type() {
        let result = parse_dynamic_value("[UNKNOWN:param]");
        assert!(matches!(result, Err(ParseError::UnknownRuleType(_))));
    }

    #[test]
    fn test_parse_dynamic_value_invalid_seq_params() {
        let result = parse_dynamic_value("[SEQ:only:two]");
        assert!(matches!(
            result,
            Err(ParseError::InvalidFormat { .. })
        ));
    }

    // ========================================
    // Format charset tests
    // ========================================

    #[test]
    fn test_format_charset_all() {
        let charset = CharsetFlags {
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
        };
        assert_eq!(format_charset(&charset), "ulds");
    }

    #[test]
    fn test_format_charset_partial() {
        let charset = CharsetFlags {
            uppercase: false,
            lowercase: true,
            digits: true,
            symbols: false,
        };
        assert_eq!(format_charset(&charset), "ld");
    }

    #[test]
    fn test_format_charset_empty() {
        let charset = CharsetFlags::default();
        assert_eq!(format_charset(&charset), "l"); // Default to lowercase
    }

    // ========================================
    // Parse charset tests
    // ========================================

    #[test]
    fn test_parse_charset_all() {
        let result = parse_charset("ulds").unwrap();
        assert!(result.uppercase);
        assert!(result.lowercase);
        assert!(result.digits);
        assert!(result.symbols);
    }

    #[test]
    fn test_parse_charset_uppercase_variants() {
        let result = parse_charset("ULD").unwrap();
        assert!(result.uppercase);
        assert!(result.lowercase);
        assert!(result.digits);
    }

    #[test]
    fn test_parse_charset_invalid() {
        let result = parse_charset("xyz");
        assert!(matches!(result, Err(ParseError::InvalidValue { .. })));
    }

    // ========================================
    // Special characters handling tests
    // ========================================

    #[test]
    fn test_csv_with_quotes_in_values() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: r#"Dataset with "quotes""#.to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: r#"Label "with" quotes"#.to_string(),
                value: FieldValueType::Static {
                    value: r#"Value "also" with quotes"#.to_string(),
                },
                field_type: FieldType::Text,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let csv = export_csv(&[dataset.clone()], &ExportOptions::default());
        let imported = import_csv(&csv).unwrap();

        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].name, dataset.name);
        assert_eq!(imported.datasets[0].fields.len(), 1);
        assert_eq!(imported.datasets[0].fields[0].label, dataset.fields[0].label);

        if let FieldValueType::Static { value } = &imported.datasets[0].fields[0].value {
            if let FieldValueType::Static { value: expected } = &dataset.fields[0].value {
                assert_eq!(value, expected);
            }
        } else {
            panic!("Expected Static value");
        }
    }

    #[test]
    fn test_csv_with_commas_in_values() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Dataset, with comma".to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Label, also with comma".to_string(),
                value: FieldValueType::Static {
                    value: "Value, also, with, commas".to_string(),
                },
                field_type: FieldType::Text,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let csv = export_csv(&[dataset.clone()], &ExportOptions::default());
        let imported = import_csv(&csv).unwrap();

        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].name, dataset.name);
        assert_eq!(imported.datasets[0].fields[0].label, dataset.fields[0].label);

        if let FieldValueType::Static { value } = &imported.datasets[0].fields[0].value {
            if let FieldValueType::Static { value: expected } = &dataset.fields[0].value {
                assert_eq!(value, expected);
            }
        }
    }

    #[test]
    fn test_csv_with_newlines_in_values() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Test Dataset".to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Multi-line".to_string(),
                value: FieldValueType::Static {
                    value: "Line 1\nLine 2\nLine 3".to_string(),
                },
                field_type: FieldType::Textarea,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let csv = export_csv(&[dataset.clone()], &ExportOptions::default());
        let imported = import_csv(&csv).unwrap();

        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].fields.len(), 1);

        if let FieldValueType::Static { value } = &imported.datasets[0].fields[0].value {
            if let FieldValueType::Static { value: expected } = &dataset.fields[0].value {
                assert_eq!(value, expected);
            }
        } else {
            panic!("Expected Static value");
        }
    }

    #[test]
    fn test_csv_with_all_special_chars_combined() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: r#"Dataset "with" all, special
chars"#.to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: r#"Label, with "quotes" and
newlines"#.to_string(),
                value: FieldValueType::Static {
                    value: r#"Value with "quotes", commas,
and newlines all together"#.to_string(),
                },
                field_type: FieldType::Textarea,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let csv = export_csv(&[dataset.clone()], &ExportOptions::default());
        let imported = import_csv(&csv).unwrap();

        assert_eq!(imported.datasets.len(), 1);
        assert_eq!(imported.datasets[0].name, dataset.name);
        assert_eq!(imported.datasets[0].fields[0].label, dataset.fields[0].label);

        if let FieldValueType::Static { value } = &imported.datasets[0].fields[0].value {
            if let FieldValueType::Static { value: expected } = &dataset.fields[0].value {
                assert_eq!(value, expected);
            }
        }
    }

    #[test]
    fn test_csv_import_with_escaped_quotes() {
        // RFC 4180: quotes inside quoted fields are escaped by doubling them
        let csv = r#"dataset_name,field_label,field_type,value_type,value
"Test Dataset","Field with ""quotes""",text,static,"Value with ""quotes"""
"#;

        let result = import_csv(csv).unwrap();

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].fields.len(), 1);
        assert_eq!(result.datasets[0].fields[0].label, r#"Field with "quotes""#);

        if let FieldValueType::Static { value } = &result.datasets[0].fields[0].value {
            assert_eq!(value, r#"Value with "quotes""#);
        }
    }
}
