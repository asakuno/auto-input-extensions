//! Migration service implementation

use super::error::MigrationError;
use super::migrations::{get_migrations, get_minimum_supported_version, get_supported_versions};
use super::CURRENT_VERSION;
use serde_json::Value;
use std::cmp::Ordering;

/// Service for handling storage data migrations
#[derive(Debug, Clone)]
pub struct MigrationService {
    current_version: String,
}

impl Default for MigrationService {
    fn default() -> Self {
        Self::new()
    }
}

impl MigrationService {
    /// Create a new MigrationService instance
    pub fn new() -> Self {
        Self {
            current_version: CURRENT_VERSION.to_string(),
        }
    }

    /// Get the current schema version
    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    /// Check if migration is needed for the given stored version
    ///
    /// Returns true if the stored version is older than the current version
    /// and is supported for migration.
    pub fn needs_migration(&self, stored_version: &str) -> bool {
        match compare_versions(stored_version, &self.current_version) {
            Ordering::Less => {
                // Check if the version is supported
                let min_version = get_minimum_supported_version();
                compare_versions(stored_version, min_version) != Ordering::Less
            }
            Ordering::Equal | Ordering::Greater => false,
        }
    }

    /// Get the migration path from the stored version to the current version
    ///
    /// Returns a list of (from, to) version tuples representing the
    /// sequential migrations that need to be applied.
    pub fn get_migration_path(&self, from_version: &str) -> Vec<(String, String)> {
        let supported = get_supported_versions();

        // If the version is not supported or is current, return empty path
        if !supported.contains(&from_version)
            || compare_versions(from_version, &self.current_version) != Ordering::Less
        {
            return Vec::new();
        }

        let migrations = get_migrations();
        let mut path = Vec::new();
        let mut current = from_version.to_string();

        // Build the migration path by finding sequential upgrades
        while compare_versions(&current, &self.current_version) == Ordering::Less {
            // Find the next version to migrate to
            let next_version = find_next_version(&current, &migrations);
            match next_version {
                Some(next) => {
                    path.push((current.clone(), next.clone()));
                    current = next;
                }
                None => {
                    // No migration path found
                    break;
                }
            }
        }

        path
    }

    /// Migrate data if needed
    ///
    /// Checks the version of the stored data and applies necessary migrations
    /// to bring it up to the current schema version.
    ///
    /// # Arguments
    /// * `data` - The stored JSON data to migrate
    ///
    /// # Returns
    /// * `Ok(Value)` - The migrated data with updated version
    /// * `Err(MigrationError)` - If migration fails
    pub fn migrate_if_needed(&self, data: Value) -> Result<Value, MigrationError> {
        // Extract version from data
        let stored_version = self.extract_version(&data)?;

        // First, check if version is supported (older than minimum)
        let min_version = get_minimum_supported_version();
        if compare_versions(&stored_version, min_version) == Ordering::Less {
            return Err(MigrationError::UnsupportedVersion {
                version: stored_version,
            });
        }

        // Check if migration is needed
        if !self.needs_migration(&stored_version) {
            // No migration needed (current version or newer), return data as-is
            return Ok(data);
        }

        // Get migration path
        let path = self.get_migration_path(&stored_version);

        if path.is_empty() && compare_versions(&stored_version, &self.current_version) == Ordering::Less {
            // Version is older but no migration path exists
            return Err(MigrationError::UnsupportedVersion {
                version: stored_version,
            });
        }

        // Apply migrations sequentially
        let migrations = get_migrations();
        let mut current_data = data;

        for (from, to) in path {
            // Find the migration function
            let migration_fn = migrations.iter().find(|((f, t), _)| *f == from && *t == to);

            match migration_fn {
                Some((_, func)) => {
                    current_data = func(current_data).map_err(|e| {
                        MigrationError::MigrationFailed {
                            from: from.clone(),
                            to: to.clone(),
                            reason: format!("{}", e),
                        }
                    })?;
                }
                None => {
                    return Err(MigrationError::MigrationFailed {
                        from,
                        to,
                        reason: "Migration function not found".to_string(),
                    });
                }
            }
        }

        Ok(current_data)
    }

    /// Extract version string from JSON data
    fn extract_version(&self, data: &Value) -> Result<String, MigrationError> {
        data.get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| MigrationError::DataCorrupted {
                reason: "Missing or invalid 'version' field".to_string(),
            })
    }
}

/// Compare two version strings
///
/// Supports semantic versioning format (major.minor.patch)
/// Returns Ordering based on version comparison
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parse_version = |v: &str| -> Vec<u32> {
        v.split('.')
            .filter_map(|s| s.parse().ok())
            .collect()
    };

    let a_parts = parse_version(a);
    let b_parts = parse_version(b);

    // Compare each part
    for (a_part, b_part) in a_parts.iter().zip(b_parts.iter()) {
        match a_part.cmp(b_part) {
            Ordering::Equal => continue,
            other => return other,
        }
    }

    // If all compared parts are equal, the longer version is greater
    a_parts.len().cmp(&b_parts.len())
}

/// Find the next version to migrate to
fn find_next_version(
    current: &str,
    migrations: &std::collections::HashMap<(&str, &str), super::migrations::MigrationFn>,
) -> Option<String> {
    // Find all migrations from current version
    let candidates: Vec<_> = migrations
        .keys()
        .filter(|(from, _)| *from == current)
        .map(|(_, to)| to.to_string())
        .collect();

    if candidates.is_empty() {
        return None;
    }

    // Return the smallest next version
    candidates.into_iter().min_by(|a, b| compare_versions(a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // ========================================
    // MigrationService tests
    // ========================================

    #[test]
    fn test_new() {
        let service = MigrationService::new();
        assert_eq!(service.current_version(), CURRENT_VERSION);
    }

    #[test]
    fn test_default() {
        let service = MigrationService::default();
        assert_eq!(service.current_version(), CURRENT_VERSION);
    }

    #[test]
    fn test_needs_migration_false_for_current() {
        let service = MigrationService::new();
        assert!(!service.needs_migration(CURRENT_VERSION));
    }

    #[test]
    fn test_needs_migration_false_for_newer() {
        let service = MigrationService::new();
        assert!(!service.needs_migration("99.0"));
    }

    #[test]
    fn test_extract_version_valid() {
        let service = MigrationService::new();
        let data = json!({ "version": "1.0" });
        let version = service.extract_version(&data);
        assert!(version.is_ok());
        assert_eq!(version.unwrap(), "1.0");
    }

    #[test]
    fn test_extract_version_missing() {
        let service = MigrationService::new();
        let data = json!({ "other": "field" });
        let version = service.extract_version(&data);
        assert!(version.is_err());
    }

    #[test]
    fn test_extract_version_invalid_type() {
        let service = MigrationService::new();
        let data = json!({ "version": 123 });
        let version = service.extract_version(&data);
        assert!(version.is_err());
    }

    #[test]
    fn test_migrate_if_needed_no_migration() {
        let service = MigrationService::new();
        let data = json!({
            "version": "1.0",
            "datasets": []
        });

        let result = service.migrate_if_needed(data.clone());
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), data);
    }

    // ========================================
    // Version comparison tests
    // ========================================

    #[test]
    fn test_compare_versions_equal() {
        assert_eq!(compare_versions("1.0", "1.0"), Ordering::Equal);
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("2.1.3", "2.1.3"), Ordering::Equal);
    }

    #[test]
    fn test_compare_versions_less() {
        assert_eq!(compare_versions("1.0", "1.1"), Ordering::Less);
        assert_eq!(compare_versions("1.0", "2.0"), Ordering::Less);
        assert_eq!(compare_versions("1.9", "1.10"), Ordering::Less);
        assert_eq!(compare_versions("0.9", "1.0"), Ordering::Less);
    }

    #[test]
    fn test_compare_versions_greater() {
        assert_eq!(compare_versions("1.1", "1.0"), Ordering::Greater);
        assert_eq!(compare_versions("2.0", "1.0"), Ordering::Greater);
        assert_eq!(compare_versions("1.10", "1.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.0", "0.9"), Ordering::Greater);
    }

    #[test]
    fn test_compare_versions_different_lengths() {
        assert_eq!(compare_versions("1.0.0", "1.0"), Ordering::Greater);
        assert_eq!(compare_versions("1.0", "1.0.0"), Ordering::Less);
        assert_eq!(compare_versions("1.0.1", "1.0"), Ordering::Greater);
    }

    // ========================================
    // Migration path tests
    // ========================================

    #[test]
    fn test_get_migration_path_current_version() {
        let service = MigrationService::new();
        let path = service.get_migration_path(CURRENT_VERSION);
        assert!(path.is_empty());
    }

    #[test]
    fn test_get_migration_path_newer_version() {
        let service = MigrationService::new();
        let path = service.get_migration_path("99.0");
        assert!(path.is_empty());
    }

    #[test]
    fn test_find_next_version_empty_migrations() {
        let migrations = std::collections::HashMap::new();
        let next = find_next_version("1.0", &migrations);
        assert!(next.is_none());
    }
}
