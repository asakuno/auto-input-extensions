//! Import/Export parsers
//!
//! This module handles JSON and CSV import/export functionality for datasets.
//!
//! ## Supported Formats
//!
//! - **JSON**: Full data preservation including all fields, dynamic rules, and tags
//! - **CSV**: Tabular format with dynamic rule encoding (e.g., `[SEQ:prefix:suffix:start:increment]`)
//!
//! ## Export Options
//!
//! - `exclude_sensitive`: Mask password fields with "*****"
//! - `include_mappings`: Include site mappings in export (JSON only)

mod json;
mod csv;
mod error;

pub use error::{ImportError, ParseError};
pub use json::{export_json, import_json};
pub use csv::{export_csv, import_csv, parse_dynamic_value};

use crate::models::DataSet;
use serde::{Deserialize, Serialize};

/// Export options for controlling output
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExportOptions {
    /// Exclude or mask sensitive fields (password type)
    #[serde(default)]
    pub exclude_sensitive: bool,
    /// Include site mappings in export (JSON only)
    #[serde(default)]
    pub include_mappings: bool,
}

/// Result of importing data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    /// Successfully imported datasets
    pub datasets: Vec<DataSet>,
    /// Non-fatal warnings during import
    pub warnings: Vec<String>,
}

impl ImportResult {
    /// Create a new ImportResult with datasets and no warnings
    pub fn new(datasets: Vec<DataSet>) -> Self {
        Self {
            datasets,
            warnings: Vec::new(),
        }
    }

    /// Create a new ImportResult with datasets and warnings
    pub fn with_warnings(datasets: Vec<DataSet>, warnings: Vec<String>) -> Self {
        Self { datasets, warnings }
    }
}

/// Strategy for handling duplicate dataset names during import
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateStrategy {
    /// Overwrite existing dataset with imported one
    Overwrite,
    /// Skip importing the duplicate
    Skip,
    /// Rename imported dataset with suffix
    Rename,
}

impl Default for DuplicateStrategy {
    fn default() -> Self {
        DuplicateStrategy::Rename
    }
}

/// Supported export formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Json,
    Csv,
}

/// Export multiple datasets to the specified format
///
/// This is a convenience function for batch exporting.
///
/// # Arguments
/// * `datasets` - Datasets to export
/// * `format` - Export format (JSON or CSV)
/// * `options` - Export options
///
/// # Returns
/// String containing the exported data in the specified format
pub fn export_datasets(datasets: &[DataSet], format: ExportFormat, options: &ExportOptions) -> String {
    match format {
        ExportFormat::Json => export_json(datasets, options),
        ExportFormat::Csv => export_csv(datasets, options),
    }
}

/// Process imported datasets with duplicate handling
///
/// # Arguments
/// * `imported` - Datasets that were imported
/// * `existing` - Existing datasets to check for duplicates
/// * `strategy` - How to handle duplicates
///
/// # Returns
/// Processed datasets and any warnings generated
pub fn process_duplicates(
    imported: Vec<DataSet>,
    existing: &[DataSet],
    strategy: DuplicateStrategy,
) -> ImportResult {
    let existing_names: std::collections::HashSet<String> =
        existing.iter().map(|d| d.name.clone()).collect();

    let mut result_datasets = Vec::new();
    let mut warnings = Vec::new();

    for dataset in imported {
        if existing_names.contains(&dataset.name) {
            match strategy {
                DuplicateStrategy::Overwrite => {
                    // Keep the imported version (will be handled by caller to replace existing)
                    result_datasets.push(dataset);
                }
                DuplicateStrategy::Skip => {
                    warnings.push(format!(
                        "Skipped duplicate dataset: '{}'",
                        dataset.name
                    ));
                }
                DuplicateStrategy::Rename => {
                    let new_name = generate_unique_name(&dataset.name, &existing_names, &result_datasets);
                    let mut renamed = dataset.clone();
                    renamed.name = new_name.clone();
                    renamed.touch();
                    warnings.push(format!(
                        "Renamed duplicate dataset '{}' to '{}'",
                        dataset.name, new_name
                    ));
                    result_datasets.push(renamed);
                }
            }
        } else {
            result_datasets.push(dataset);
        }
    }

    ImportResult::with_warnings(result_datasets, warnings)
}

/// Generate a unique name for a dataset by appending a suffix
fn generate_unique_name(
    base_name: &str,
    existing_names: &std::collections::HashSet<String>,
    pending_datasets: &[DataSet],
) -> String {
    let pending_names: std::collections::HashSet<String> =
        pending_datasets.iter().map(|d| d.name.clone()).collect();

    let suffix = " - インポート";
    let mut candidate = format!("{}{}", base_name, suffix);
    let mut counter = 2;

    while existing_names.contains(&candidate) || pending_names.contains(&candidate) {
        candidate = format!("{}{} ({})", base_name, suffix, counter);
        counter += 1;
    }

    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_options_default() {
        let options = ExportOptions::default();
        assert!(!options.exclude_sensitive);
        assert!(!options.include_mappings);
    }

    #[test]
    fn test_import_result_new() {
        let datasets = vec![];
        let result = ImportResult::new(datasets);
        assert!(result.datasets.is_empty());
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_import_result_with_warnings() {
        let datasets = vec![];
        let warnings = vec!["Warning 1".to_string()];
        let result = ImportResult::with_warnings(datasets, warnings);
        assert!(result.datasets.is_empty());
        assert_eq!(result.warnings.len(), 1);
    }

    #[test]
    fn test_duplicate_strategy_default() {
        let strategy = DuplicateStrategy::default();
        assert_eq!(strategy, DuplicateStrategy::Rename);
    }

    // ========================================
    // Export format tests
    // ========================================

    fn create_test_dataset(name: &str) -> DataSet {
        use crate::models::{FieldType, FieldValue, FieldValueType};

        DataSet {
            id: format!("{}-id", name),
            name: name.to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "Email".to_string(),
                value: FieldValueType::Static {
                    value: "test@example.com".to_string(),
                },
                field_type: FieldType::Email,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_export_datasets_json() {
        let datasets = vec![create_test_dataset("Test")];
        let options = ExportOptions::default();

        let result = export_datasets(&datasets, ExportFormat::Json, &options);

        assert!(result.contains("\"version\""));
        assert!(result.contains("Test"));
    }

    #[test]
    fn test_export_datasets_csv() {
        let datasets = vec![create_test_dataset("Test")];
        let options = ExportOptions::default();

        let result = export_datasets(&datasets, ExportFormat::Csv, &options);

        assert!(result.contains("dataset_name"));
        assert!(result.contains("Test"));
    }

    #[test]
    fn test_export_multiple_datasets() {
        let datasets = vec![
            create_test_dataset("Dataset A"),
            create_test_dataset("Dataset B"),
            create_test_dataset("Dataset C"),
        ];
        let options = ExportOptions::default();

        // Test JSON
        let json = export_datasets(&datasets, ExportFormat::Json, &options);
        assert!(json.contains("Dataset A"));
        assert!(json.contains("Dataset B"));
        assert!(json.contains("Dataset C"));

        // Test CSV
        let csv = export_datasets(&datasets, ExportFormat::Csv, &options);
        assert!(csv.contains("Dataset A"));
        assert!(csv.contains("Dataset B"));
        assert!(csv.contains("Dataset C"));
    }

    // ========================================
    // Duplicate processing tests
    // ========================================

    #[test]
    fn test_process_duplicates_no_duplicates() {
        let imported = vec![create_test_dataset("New Dataset")];
        let existing = vec![create_test_dataset("Existing Dataset")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Rename);

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "New Dataset");
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_process_duplicates_skip() {
        let imported = vec![create_test_dataset("Same Name")];
        let existing = vec![create_test_dataset("Same Name")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Skip);

        assert!(result.datasets.is_empty());
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("Skipped"));
    }

    #[test]
    fn test_process_duplicates_overwrite() {
        let imported = vec![create_test_dataset("Same Name")];
        let existing = vec![create_test_dataset("Same Name")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Overwrite);

        assert_eq!(result.datasets.len(), 1);
        assert_eq!(result.datasets[0].name, "Same Name");
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_process_duplicates_rename() {
        let imported = vec![create_test_dataset("Same Name")];
        let existing = vec![create_test_dataset("Same Name")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Rename);

        assert_eq!(result.datasets.len(), 1);
        assert!(result.datasets[0].name.contains("インポート"));
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("Renamed"));
    }

    #[test]
    fn test_process_duplicates_rename_multiple() {
        // Import two datasets with same name
        let imported = vec![
            create_test_dataset("Same Name"),
            create_test_dataset("Same Name"),
        ];
        let existing = vec![create_test_dataset("Same Name")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Rename);

        assert_eq!(result.datasets.len(), 2);
        // Should have different names
        assert_ne!(result.datasets[0].name, result.datasets[1].name);
        assert_eq!(result.warnings.len(), 2);
    }

    #[test]
    fn test_process_duplicates_rename_collision() {
        // Existing already has the rename suffix
        let mut existing = vec![create_test_dataset("Test")];
        existing.push(create_test_dataset("Test - インポート"));

        let imported = vec![create_test_dataset("Test")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Rename);

        assert_eq!(result.datasets.len(), 1);
        // Should use counter to avoid collision
        assert!(result.datasets[0].name.contains("(2)"));
    }

    #[test]
    fn test_process_duplicates_mixed() {
        // Mix of duplicates and new datasets
        let imported = vec![
            create_test_dataset("New One"),
            create_test_dataset("Existing"),
            create_test_dataset("New Two"),
        ];
        let existing = vec![create_test_dataset("Existing")];

        let result = process_duplicates(imported, &existing, DuplicateStrategy::Rename);

        assert_eq!(result.datasets.len(), 3);
        assert_eq!(result.warnings.len(), 1); // Only one was renamed

        // Check that new ones kept their names
        let names: Vec<&str> = result.datasets.iter().map(|d| d.name.as_str()).collect();
        assert!(names.contains(&"New One"));
        assert!(names.contains(&"New Two"));
    }

    // ========================================
    // Generate unique name tests
    // ========================================

    #[test]
    fn test_generate_unique_name_basic() {
        let existing: std::collections::HashSet<String> = std::collections::HashSet::new();
        let pending: Vec<DataSet> = vec![];

        let name = generate_unique_name("Test", &existing, &pending);

        assert_eq!(name, "Test - インポート");
    }

    #[test]
    fn test_generate_unique_name_with_collision() {
        let mut existing: std::collections::HashSet<String> = std::collections::HashSet::new();
        existing.insert("Test - インポート".to_string());
        let pending: Vec<DataSet> = vec![];

        let name = generate_unique_name("Test", &existing, &pending);

        assert_eq!(name, "Test - インポート (2)");
    }

    #[test]
    fn test_generate_unique_name_with_pending_collision() {
        let existing: std::collections::HashSet<String> = std::collections::HashSet::new();
        let pending = vec![DataSet {
            id: "id".to_string(),
            name: "Test - インポート".to_string(),
            description: None,
            fields: vec![],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        }];

        let name = generate_unique_name("Test", &existing, &pending);

        assert_eq!(name, "Test - インポート (2)");
    }
}
