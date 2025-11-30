//! QA Form Filler Core Library
//!
//! This crate provides the core business logic for the QA Form Filler Chrome extension.
//! It includes data models, encryption, mapping engine, dynamic value generation,
//! import/export parsers, and internationalization support.

pub mod models;
pub mod mapping;
pub mod generator;
pub mod i18n;

// Crypto module is only included when the "crypto" feature is enabled
// This significantly reduces WASM size for content-wasm which doesn't need crypto
#[cfg(feature = "crypto")]
pub mod crypto;

// Parser module is only included when the "parser" feature is enabled
#[cfg(feature = "parser")]
pub mod parser;

// Migration module requires crypto for data migration
#[cfg(feature = "crypto")]
pub mod migration;

pub use models::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_core_library_exports() {
        // This test verifies that the core library modules are properly exported
        // This is a basic sanity check that the module structure is correct
        assert!(true);
    }

    /// Task 17.3: Performance test for large dataset serialization
    /// Target: 1000 items should be processed in under 1 second
    #[test]
    fn test_large_dataset_serialization_performance() {
        const DATASET_COUNT: usize = 1000;
        const TARGET_MS: u128 = 1000;

        // Create 1000 datasets
        let datasets: Vec<DataSet> = (0..DATASET_COUNT)
            .map(|i| {
                DataSet::with_fields(
                    format!("テストデータセット {}", i),
                    Some(format!("テスト用データセット番号{}", i)),
                    vec![
                        FieldValue {
                            id: format!("field-{}-1", i),
                            label: "メール".to_string(),
                            field_type: FieldType::Email,
                            value: FieldValueType::Static {
                                value: format!("test{}@example.com", i),
                            },
                        },
                        FieldValue {
                            id: format!("field-{}-2", i),
                            label: "パスワード".to_string(),
                            field_type: FieldType::Password,
                            value: FieldValueType::Static {
                                value: "password123".to_string(),
                            },
                        },
                    ],
                    vec!["テスト".to_string(), format!("タグ{}", i % 10)],
                    false,
                )
            })
            .collect();

        // Measure serialization time
        let start = Instant::now();
        let json = serde_json::to_string(&datasets).unwrap();
        let serialization_time = start.elapsed().as_millis();

        println!(
            "Serialization of {} datasets: {}ms ({} bytes)",
            DATASET_COUNT,
            serialization_time,
            json.len()
        );

        // Measure deserialization time
        let start = Instant::now();
        let _: Vec<DataSet> = serde_json::from_str(&json).unwrap();
        let deserialization_time = start.elapsed().as_millis();

        println!(
            "Deserialization of {} datasets: {}ms",
            DATASET_COUNT, deserialization_time
        );

        // Verify performance target
        assert!(
            serialization_time < TARGET_MS,
            "Serialization took {}ms, expected < {}ms",
            serialization_time,
            TARGET_MS
        );
        assert!(
            deserialization_time < TARGET_MS,
            "Deserialization took {}ms, expected < {}ms",
            deserialization_time,
            TARGET_MS
        );
    }

    /// Task 17.3: Performance test for large field count handling
    /// Target: 100 fields should be processed quickly
    #[test]
    fn test_large_field_count_performance() {
        const FIELD_COUNT: usize = 100;
        const TARGET_MS: u128 = 100;

        // Create dataset with 100 fields
        let fields: Vec<FieldValue> = (0..FIELD_COUNT)
            .map(|i| FieldValue {
                id: format!("field-{}", i),
                label: format!("フィールド {}", i),
                field_type: if i % 2 == 0 {
                    FieldType::Text
                } else {
                    FieldType::Email
                },
                value: FieldValueType::Static {
                    value: format!("value{}", i),
                },
            })
            .collect();

        let dataset = DataSet::with_fields(
            "大量フィールドデータセット".to_string(),
            Some("パフォーマンステスト用".to_string()),
            fields,
            vec!["テスト".to_string()],
            false,
        );

        // Measure serialization time
        let start = Instant::now();
        let json = serde_json::to_string(&dataset).unwrap();
        let elapsed = start.elapsed().as_millis();

        println!(
            "Serialization of {} fields: {}ms ({} bytes)",
            FIELD_COUNT,
            elapsed,
            json.len()
        );

        // Verify performance
        assert!(
            elapsed < TARGET_MS,
            "Serialization took {}ms, expected < {}ms",
            elapsed,
            TARGET_MS
        );
    }

    /// Task 17.3: Performance test for URL pattern matching
    #[test]
    fn test_url_pattern_matching_performance() {
        use crate::mapping::MappingService;

        const PATTERN_COUNT: usize = 100;
        const LOOKUP_COUNT: usize = 1000;
        const TARGET_MS: u128 = 100;

        // Create patterns
        let patterns: Vec<String> = (0..PATTERN_COUNT)
            .map(|i| format!("https://example{}.com/*", i))
            .collect();

        // Perform 1000 pattern matching operations
        let start = Instant::now();
        for i in 0..LOOKUP_COUNT {
            let url = format!("https://example{}.com/page/test", i % PATTERN_COUNT);
            let pattern = &patterns[i % PATTERN_COUNT];
            let _result = MappingService::match_url_pattern(&url, pattern);
        }
        let elapsed = start.elapsed().as_millis();

        println!(
            "{} URL pattern matches across {} patterns: {}ms",
            LOOKUP_COUNT, PATTERN_COUNT, elapsed
        );

        // Verify performance
        assert!(
            elapsed < TARGET_MS,
            "Pattern matching took {}ms, expected < {}ms",
            elapsed,
            TARGET_MS
        );
    }
}
