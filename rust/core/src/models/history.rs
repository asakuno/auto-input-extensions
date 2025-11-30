//! Fill history models

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Record of a form fill operation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FillHistory {
    pub id: String,
    pub url: String,
    pub dataset_id: String,
    pub dataset_name: String,
    pub filled_values: Vec<FilledValue>,
    pub success_count: u32,
    pub skip_count: u32,
    pub executed_at: String,
}

impl FillHistory {
    /// Create a new fill history record
    pub fn new(
        url: String,
        dataset_id: String,
        dataset_name: String,
        filled_values: Vec<FilledValue>,
    ) -> Self {
        let success_count = filled_values.iter().filter(|v| v.success).count() as u32;
        let skip_count = filled_values.iter().filter(|v| !v.success).count() as u32;

        Self {
            id: Uuid::new_v4().to_string(),
            url,
            dataset_id,
            dataset_name,
            filled_values,
            success_count,
            skip_count,
            executed_at: Utc::now().to_rfc3339(),
        }
    }
}

/// Details of a single filled field
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FilledValue {
    pub field_label: String,
    pub value: String,
    pub selector: String,
    pub success: bool,
}

impl FilledValue {
    /// Create a successful fill value
    pub fn success(field_label: String, value: String, selector: String) -> Self {
        Self {
            field_label,
            value,
            selector,
            success: true,
        }
    }

    /// Create a failed/skipped fill value
    pub fn skipped(field_label: String, value: String, selector: String) -> Self {
        Self {
            field_label,
            value,
            selector,
            success: false,
        }
    }
}

/// Manager for history entries with maximum count enforcement
#[derive(Debug, Clone, Default)]
pub struct HistoryManager {
    entries: Vec<FillHistory>,
    max_count: usize,
}

impl HistoryManager {
    /// Create a new history manager with a maximum count
    pub fn new(max_count: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_count,
        }
    }

    /// Create a history manager from existing entries
    pub fn from_entries(entries: Vec<FillHistory>, max_count: usize) -> Self {
        let mut manager = Self { entries, max_count };
        manager.enforce_limit();
        manager
    }

    /// Add a history entry, removing oldest entries if limit is exceeded
    pub fn add(&mut self, entry: FillHistory) {
        self.entries.push(entry);
        self.enforce_limit();
    }

    /// Remove oldest entries to stay within limit
    fn enforce_limit(&mut self) {
        while self.entries.len() > self.max_count {
            self.entries.remove(0);
        }
    }

    /// Get all entries
    pub fn entries(&self) -> &[FillHistory] {
        &self.entries
    }

    /// Get entries in reverse chronological order (newest first)
    pub fn entries_descending(&self) -> Vec<&FillHistory> {
        self.entries.iter().rev().collect()
    }

    /// Get entries with pagination
    pub fn get_page(&self, offset: usize, limit: usize) -> Vec<&FillHistory> {
        self.entries.iter().rev().skip(offset).take(limit).collect()
    }

    /// Remove a history entry by ID
    pub fn remove(&mut self, id: &str) -> Option<FillHistory> {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            Some(self.entries.remove(pos))
        } else {
            None
        }
    }

    /// Clear all history
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Get the number of entries
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if history is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Set maximum count (will enforce limit immediately)
    pub fn set_max_count(&mut self, max_count: usize) {
        self.max_count = max_count;
        self.enforce_limit();
    }

    /// Consume the manager and return the entries
    pub fn into_entries(self) -> Vec<FillHistory> {
        self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fill_history_serialization() {
        let history = FillHistory {
            id: "history-1".to_string(),
            url: "https://example.com/form".to_string(),
            dataset_id: "dataset-1".to_string(),
            dataset_name: "Test Dataset".to_string(),
            filled_values: vec![FilledValue {
                field_label: "Email".to_string(),
                value: "test@example.com".to_string(),
                selector: "#email".to_string(),
                success: true,
            }],
            success_count: 1,
            skip_count: 0,
            executed_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&history).expect("Failed to serialize");
        let deserialized: FillHistory = serde_json::from_str(&json).expect("Failed to deserialize");

        assert_eq!(history, deserialized);
    }

    #[test]
    fn test_fill_history_new() {
        let filled_values = vec![
            FilledValue::success(
                "Email".to_string(),
                "test@example.com".to_string(),
                "#email".to_string(),
            ),
            FilledValue::skipped("Phone".to_string(), "".to_string(), "#phone".to_string()),
        ];

        let history = FillHistory::new(
            "https://example.com/form".to_string(),
            "dataset-1".to_string(),
            "Test Dataset".to_string(),
            filled_values,
        );

        assert!(!history.id.is_empty());
        assert_eq!(history.url, "https://example.com/form");
        assert_eq!(history.dataset_id, "dataset-1");
        assert_eq!(history.dataset_name, "Test Dataset");
        assert_eq!(history.filled_values.len(), 2);
        assert_eq!(history.success_count, 1);
        assert_eq!(history.skip_count, 1);
        assert!(history.executed_at.contains('T'));
    }

    #[test]
    fn test_filled_value_success() {
        let fv = FilledValue::success(
            "Email".to_string(),
            "test@example.com".to_string(),
            "#email".to_string(),
        );
        assert!(fv.success);
        assert_eq!(fv.field_label, "Email");
        assert_eq!(fv.value, "test@example.com");
        assert_eq!(fv.selector, "#email");
    }

    #[test]
    fn test_filled_value_skipped() {
        let fv = FilledValue::skipped("Phone".to_string(), "".to_string(), "#phone".to_string());
        assert!(!fv.success);
        assert_eq!(fv.field_label, "Phone");
    }

    // ============================================
    // HistoryManager tests
    // ============================================

    fn create_test_history(id: &str) -> FillHistory {
        FillHistory {
            id: id.to_string(),
            url: "https://example.com".to_string(),
            dataset_id: "dataset-1".to_string(),
            dataset_name: "Test".to_string(),
            filled_values: vec![],
            success_count: 0,
            skip_count: 0,
            executed_at: "2025-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_history_manager_new() {
        let manager = HistoryManager::new(100);
        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
    }

    #[test]
    fn test_history_manager_add() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));

        assert_eq!(manager.len(), 2);
    }

    #[test]
    fn test_history_manager_enforces_limit() {
        let mut manager = HistoryManager::new(3);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));
        manager.add(create_test_history("3"));
        manager.add(create_test_history("4"));
        manager.add(create_test_history("5"));

        assert_eq!(manager.len(), 3);
        // Oldest entries (1, 2) should be removed
        let entries = manager.entries();
        assert_eq!(entries[0].id, "3");
        assert_eq!(entries[1].id, "4");
        assert_eq!(entries[2].id, "5");
    }

    #[test]
    fn test_history_manager_from_entries() {
        let entries = vec![
            create_test_history("1"),
            create_test_history("2"),
            create_test_history("3"),
            create_test_history("4"),
        ];

        let manager = HistoryManager::from_entries(entries, 2);
        assert_eq!(manager.len(), 2);
        // Should keep newest (last) entries
        let kept = manager.entries();
        assert_eq!(kept[0].id, "3");
        assert_eq!(kept[1].id, "4");
    }

    #[test]
    fn test_history_manager_entries_descending() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));
        manager.add(create_test_history("3"));

        let desc = manager.entries_descending();
        assert_eq!(desc[0].id, "3");
        assert_eq!(desc[1].id, "2");
        assert_eq!(desc[2].id, "1");
    }

    #[test]
    fn test_history_manager_get_page() {
        let mut manager = HistoryManager::new(100);
        for i in 1..=10 {
            manager.add(create_test_history(&i.to_string()));
        }

        // Get first 3 entries (in descending order)
        let page1 = manager.get_page(0, 3);
        assert_eq!(page1.len(), 3);
        assert_eq!(page1[0].id, "10");
        assert_eq!(page1[1].id, "9");
        assert_eq!(page1[2].id, "8");

        // Get next 3 entries
        let page2 = manager.get_page(3, 3);
        assert_eq!(page2.len(), 3);
        assert_eq!(page2[0].id, "7");
        assert_eq!(page2[1].id, "6");
        assert_eq!(page2[2].id, "5");
    }

    #[test]
    fn test_history_manager_remove() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));
        manager.add(create_test_history("3"));

        let removed = manager.remove("2");
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().id, "2");
        assert_eq!(manager.len(), 2);

        // Entry should no longer exist
        let entries = manager.entries();
        assert!(entries.iter().all(|e| e.id != "2"));
    }

    #[test]
    fn test_history_manager_remove_not_found() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));

        let removed = manager.remove("nonexistent");
        assert!(removed.is_none());
        assert_eq!(manager.len(), 1);
    }

    #[test]
    fn test_history_manager_clear() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));

        assert!(!manager.is_empty());
        manager.clear();
        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
    }

    #[test]
    fn test_history_manager_set_max_count() {
        let mut manager = HistoryManager::new(100);
        for i in 1..=10 {
            manager.add(create_test_history(&i.to_string()));
        }

        assert_eq!(manager.len(), 10);

        manager.set_max_count(5);
        assert_eq!(manager.len(), 5);

        // Should keep newest entries
        let entries = manager.entries();
        assert_eq!(entries[0].id, "6");
    }

    #[test]
    fn test_history_manager_into_entries() {
        let mut manager = HistoryManager::new(100);
        manager.add(create_test_history("1"));
        manager.add(create_test_history("2"));

        let entries = manager.into_entries();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, "1");
        assert_eq!(entries[1].id, "2");
    }
}
