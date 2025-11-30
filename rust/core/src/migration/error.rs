//! Migration error types

use serde::{Deserialize, Serialize};
use std::fmt;

/// Errors that can occur during migration
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MigrationError {
    /// The stored data version is not supported for migration
    UnsupportedVersion {
        /// The unsupported version string
        version: String,
    },

    /// Migration from one version to another failed
    MigrationFailed {
        /// Source version
        from: String,
        /// Target version
        to: String,
        /// Reason for failure
        reason: String,
    },

    /// The stored data is corrupted and cannot be migrated
    DataCorrupted {
        /// Description of the corruption
        reason: String,
    },
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MigrationError::UnsupportedVersion { version } => {
                write!(f, "Unsupported storage version: {}", version)
            }
            MigrationError::MigrationFailed { from, to, reason } => {
                write!(
                    f,
                    "Migration from {} to {} failed: {}",
                    from, to, reason
                )
            }
            MigrationError::DataCorrupted { reason } => {
                write!(f, "Data corrupted: {}", reason)
            }
        }
    }
}

impl std::error::Error for MigrationError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unsupported_version_error() {
        let error = MigrationError::UnsupportedVersion {
            version: "0.1".to_string(),
        };
        assert_eq!(format!("{}", error), "Unsupported storage version: 0.1");
    }

    #[test]
    fn test_migration_failed_error() {
        let error = MigrationError::MigrationFailed {
            from: "1.0".to_string(),
            to: "1.1".to_string(),
            reason: "field conversion failed".to_string(),
        };
        let display = format!("{}", error);
        assert!(display.contains("1.0"));
        assert!(display.contains("1.1"));
        assert!(display.contains("field conversion failed"));
    }

    #[test]
    fn test_data_corrupted_error() {
        let error = MigrationError::DataCorrupted {
            reason: "missing required field".to_string(),
        };
        assert_eq!(
            format!("{}", error),
            "Data corrupted: missing required field"
        );
    }

    #[test]
    fn test_error_serialization() {
        let error = MigrationError::UnsupportedVersion {
            version: "0.5".to_string(),
        };
        let json = serde_json::to_string(&error).expect("Failed to serialize");
        assert!(json.contains("unsupported_version"));
        assert!(json.contains("0.5"));

        let deserialized: MigrationError =
            serde_json::from_str(&json).expect("Failed to deserialize");
        assert_eq!(error, deserialized);
    }

    #[test]
    fn test_all_error_types_serialization() {
        let errors = vec![
            MigrationError::UnsupportedVersion {
                version: "0.1".to_string(),
            },
            MigrationError::MigrationFailed {
                from: "1.0".to_string(),
                to: "1.1".to_string(),
                reason: "test".to_string(),
            },
            MigrationError::DataCorrupted {
                reason: "test".to_string(),
            },
        ];

        for error in errors {
            let json = serde_json::to_string(&error).expect("Failed to serialize");
            let deserialized: MigrationError =
                serde_json::from_str(&json).expect("Failed to deserialize");
            assert_eq!(error, deserialized);
        }
    }
}
