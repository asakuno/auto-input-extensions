//! Migration definitions
//!
//! This module contains the actual migration functions that transform data
//! from one schema version to another.
//!
//! ## Adding a New Migration
//!
//! 1. Define a migration function: `fn migrate_X_Y_to_X_Z(data: Value) -> Result<Value, MigrationError>`
//! 2. Register it in the `MIGRATIONS` static
//! 3. Update `CURRENT_VERSION` in `mod.rs`
//!
//! ## Migration Function Contract
//!
//! - Input: JSON Value with the old schema
//! - Output: JSON Value with the new schema (or error)
//! - Must update the `version` field to the target version
//! - Must preserve all existing data that doesn't need transformation
//! - Should add default values for new fields

use super::error::MigrationError;
use serde_json::Value;
use std::collections::HashMap;

/// Type alias for migration functions
pub type MigrationFn = fn(Value) -> Result<Value, MigrationError>;

/// Get all registered migrations
///
/// Returns a map of (from_version, to_version) -> migration_function
pub fn get_migrations() -> HashMap<(&'static str, &'static str), MigrationFn> {
    let migrations = HashMap::new();

    // Register migrations here as they are added
    // Example (for future use):
    // migrations.insert(("1.0", "1.1"), migrate_1_0_to_1_1 as MigrationFn);

    migrations
}

/// Get the list of supported version upgrade paths
///
/// This defines which versions can be migrated and to which target version
pub fn get_supported_versions() -> Vec<&'static str> {
    vec!["1.0"]
}

/// Get the minimum supported version for migration
pub fn get_minimum_supported_version() -> &'static str {
    "1.0"
}

// ============================================================================
// Migration Functions
// ============================================================================
// Each migration function transforms data from one version to the next.
// They are applied sequentially to reach the current version.

/// Placeholder for future migration from 1.0 to 1.1
///
/// This function will be implemented when we need to add new fields or
/// modify the schema in version 1.1.
///
/// Example changes that might require this migration:
/// - Adding new settings fields
/// - Renaming fields
/// - Changing data structures
/// - Adding new required fields with defaults
#[allow(dead_code)]
fn migrate_1_0_to_1_1(mut data: Value) -> Result<Value, MigrationError> {
    // Example migration steps (commented out until needed):
    //
    // 1. Get the data as a mutable object
    let obj = data.as_object_mut().ok_or_else(|| MigrationError::DataCorrupted {
        reason: "Root data is not an object".to_string(),
    })?;

    // 2. Add new fields with defaults
    // if let Some(settings) = obj.get_mut("settings") {
    //     if let Some(settings_obj) = settings.as_object_mut() {
    //         // Add new setting if it doesn't exist
    //         settings_obj.entry("new_field").or_insert(json!("default"));
    //     }
    // }

    // 3. Transform existing fields
    // if let Some(datasets) = obj.get_mut("datasets") {
    //     if let Some(datasets_arr) = datasets.as_array_mut() {
    //         for dataset in datasets_arr {
    //             // Transform each dataset as needed
    //         }
    //     }
    // }

    // 4. Update version
    obj.insert("version".to_string(), Value::String("1.1".to_string()));

    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_get_migrations_is_empty_initially() {
        let migrations = get_migrations();
        // At version 1.0, no migrations exist yet
        assert!(migrations.is_empty());
    }

    #[test]
    fn test_get_supported_versions() {
        let versions = get_supported_versions();
        assert!(!versions.is_empty());
        assert!(versions.contains(&"1.0"));
    }

    #[test]
    fn test_get_minimum_supported_version() {
        let min_version = get_minimum_supported_version();
        assert_eq!(min_version, "1.0");
    }

    #[test]
    fn test_migrate_1_0_to_1_1_basic() {
        let data = json!({
            "version": "1.0",
            "datasets": [],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {
                "encryption_enabled": false,
                "language": "ja"
            },
            "sequence_states": {}
        });

        let result = migrate_1_0_to_1_1(data);
        assert!(result.is_ok());

        let migrated = result.unwrap();
        assert_eq!(migrated["version"], "1.1");
        // Existing data should be preserved
        assert!(migrated["datasets"].is_array());
        assert!(migrated["settings"].is_object());
    }

    #[test]
    fn test_migrate_1_0_to_1_1_preserves_existing_data() {
        let data = json!({
            "version": "1.0",
            "datasets": [
                {
                    "id": "test-id",
                    "name": "Test Dataset",
                    "fields": []
                }
            ],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {
                "encryption_enabled": true,
                "language": "en"
            },
            "sequence_states": {
                "field-1": 5
            }
        });

        let result = migrate_1_0_to_1_1(data);
        assert!(result.is_ok());

        let migrated = result.unwrap();
        // Verify existing data is preserved
        assert_eq!(migrated["datasets"][0]["name"], "Test Dataset");
        assert_eq!(migrated["settings"]["encryption_enabled"], true);
        assert_eq!(migrated["settings"]["language"], "en");
        assert_eq!(migrated["sequence_states"]["field-1"], 5);
    }

    #[test]
    fn test_migrate_1_0_to_1_1_invalid_data() {
        // Not an object
        let data = json!([1, 2, 3]);

        let result = migrate_1_0_to_1_1(data);
        assert!(result.is_err());

        match result.unwrap_err() {
            MigrationError::DataCorrupted { reason } => {
                assert!(reason.contains("not an object"));
            }
            _ => panic!("Expected DataCorrupted error"),
        }
    }
}
