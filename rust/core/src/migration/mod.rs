//! Storage migration
//!
//! This module handles data schema migrations between versions.
//!
//! ## Overview
//!
//! The migration system allows for seamless upgrades of stored data when
//! the application's data schema changes. It supports:
//!
//! - Version tracking for stored data
//! - Sequential migration execution (1.0 → 1.1 → 1.2)
//! - Error handling with detailed error types
//! - Migration path calculation
//!
//! ## Usage
//!
//! ```rust,ignore
//! use qa_form_filler_core::migration::{MigrationService, MigrationError};
//!
//! let service = MigrationService::new();
//!
//! // Check if migration is needed
//! if service.needs_migration("0.9") {
//!     // Migrate data
//!     let migrated = service.migrate_if_needed(stored_data)?;
//! }
//! ```

mod error;
mod migrations;
mod service;

pub use error::MigrationError;
pub use service::MigrationService;

/// Current schema version
pub const CURRENT_VERSION: &str = "1.0";

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // ========================================
    // Basic service tests
    // ========================================

    #[test]
    fn test_current_version() {
        let service = MigrationService::new();
        assert_eq!(service.current_version(), CURRENT_VERSION);
    }

    #[test]
    fn test_needs_migration_same_version() {
        let service = MigrationService::new();
        assert!(!service.needs_migration("1.0"));
    }

    #[test]
    fn test_needs_migration_unsupported_older_version() {
        let service = MigrationService::new();
        // 0.9 is older than minimum supported version (1.0), so no migration is possible
        assert!(!service.needs_migration("0.9"));
    }

    #[test]
    fn test_needs_migration_newer_version() {
        let service = MigrationService::new();
        // Newer version should not need migration (downgrade not supported)
        assert!(!service.needs_migration("2.0"));
    }

    // ========================================
    // Migration execution tests
    // ========================================

    #[test]
    fn test_migrate_if_needed_same_version() {
        let service = MigrationService::new();
        let data = json!({
            "version": "1.0",
            "datasets": [],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {},
            "sequence_states": {}
        });

        let result = service.migrate_if_needed(data.clone());
        assert!(result.is_ok());
        let migrated = result.unwrap();
        assert_eq!(migrated["version"], "1.0");
    }

    #[test]
    fn test_migrate_if_needed_unsupported_version() {
        let service = MigrationService::new();
        let data = json!({
            "version": "0.5",  // Very old, unsupported version
            "data": {}
        });

        let result = service.migrate_if_needed(data);
        assert!(result.is_err());
        match result.unwrap_err() {
            MigrationError::UnsupportedVersion { version } => {
                assert_eq!(version, "0.5");
            }
            _ => panic!("Expected UnsupportedVersion error"),
        }
    }

    #[test]
    fn test_migrate_if_needed_corrupted_data() {
        let service = MigrationService::new();
        // Missing version field
        let data = json!({
            "datasets": []
        });

        let result = service.migrate_if_needed(data);
        assert!(result.is_err());
        match result.unwrap_err() {
            MigrationError::DataCorrupted { reason } => {
                assert!(reason.contains("version"));
            }
            _ => panic!("Expected DataCorrupted error"),
        }
    }

    // ========================================
    // Version comparison tests
    // ========================================

    #[test]
    fn test_compare_versions() {
        use service::compare_versions;
        use std::cmp::Ordering;

        assert_eq!(compare_versions("1.0", "1.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.0", "1.1"), Ordering::Less);
        assert_eq!(compare_versions("1.1", "1.0"), Ordering::Greater);
        assert_eq!(compare_versions("2.0", "1.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.10", "1.9"), Ordering::Greater);
    }

    // ========================================
    // Migration path tests
    // ========================================

    #[test]
    fn test_get_migration_path_no_migration_needed() {
        let service = MigrationService::new();
        let path = service.get_migration_path("1.0");
        assert!(path.is_empty());
    }

    #[test]
    fn test_get_migration_path_unsupported() {
        let service = MigrationService::new();
        let path = service.get_migration_path("0.1");
        // Returns empty path for unsupported versions
        assert!(path.is_empty());
    }

    // ========================================
    // Error type tests
    // ========================================

    #[test]
    fn test_migration_error_display() {
        let error = MigrationError::UnsupportedVersion {
            version: "0.5".to_string(),
        };
        let display = format!("{}", error);
        assert!(display.contains("0.5"));

        let error = MigrationError::MigrationFailed {
            from: "1.0".to_string(),
            to: "1.1".to_string(),
            reason: "test error".to_string(),
        };
        let display = format!("{}", error);
        assert!(display.contains("1.0"));
        assert!(display.contains("1.1"));

        let error = MigrationError::DataCorrupted {
            reason: "missing field".to_string(),
        };
        let display = format!("{}", error);
        assert!(display.contains("missing field"));
    }

    // ========================================
    // Future migration tests (1.0 -> 1.1)
    // ========================================

    // These tests are placeholders for when we add actual migrations
    // Currently we're at version 1.0, so no migrations exist yet

    #[test]
    fn test_initial_schema_structure() {
        // Verify the initial 1.0 schema structure is valid
        let data = json!({
            "version": "1.0",
            "datasets": [],
            "site_mappings": [],
            "templates": [],
            "history": [],
            "settings": {
                "encryption_enabled": false,
                "master_password_hash": null,
                "auto_detect_fields": true,
                "default_delay_ms": 0,
                "language": "ja",
                "history_max_count": 100,
                "show_hidden_fields": false,
                "onboarding_completed": false
            },
            "sequence_states": {}
        });

        let service = MigrationService::new();
        let result = service.migrate_if_needed(data);
        assert!(result.is_ok());
    }
}
