//! Validation rules for domain models
//!
//! This module provides validation logic for all domain models,
//! ensuring data integrity according to business rules.

use super::{CharsetFlags, DataSet, DynamicRule, FieldValue};
use thiserror::Error;

/// Maximum number of fields allowed in a dataset
pub const MAX_FIELDS_PER_DATASET: usize = 100;

/// Maximum length of dataset name
pub const MAX_DATASET_NAME_LENGTH: usize = 100;

/// Maximum length of field label
pub const MAX_FIELD_LABEL_LENGTH: usize = 50;

/// Maximum length of random string
pub const MAX_RANDOM_STRING_LENGTH: u32 = 100;

/// Minimum length of random string
pub const MIN_RANDOM_STRING_LENGTH: u32 = 1;

/// Validation error types
#[derive(Debug, Clone, Error, PartialEq)]
pub enum ValidationError {
    #[error("Name is required")]
    NameRequired,

    #[error("Name must be at most {max} characters, got {actual}")]
    NameTooLong { max: usize, actual: usize },

    #[error("Name cannot be only whitespace")]
    NameOnlyWhitespace,

    #[error("Label is required")]
    LabelRequired,

    #[error("Label must be at most {max} characters, got {actual}")]
    LabelTooLong { max: usize, actual: usize },

    #[error("Maximum number of fields is {max}, got {actual}")]
    TooManyFields { max: usize, actual: usize },

    #[error("Random string length must be between {min} and {max}, got {actual}")]
    RandomStringLengthOutOfRange { min: u32, max: u32, actual: u32 },

    #[error("Random number min ({min}) must be less than or equal to max ({max})")]
    RandomNumberRangeInvalid { min: i64, max: i64 },

    #[error("At least one character type must be selected for random string")]
    NoCharsetSelected,

    #[error("Timestamp format is required")]
    TimestampFormatRequired,

    #[error("Sequence increment cannot be zero")]
    SequenceIncrementZero,

    #[error("Field validation error at index {index}: {error}")]
    FieldError {
        index: usize,
        error: Box<ValidationError>,
    },
}

/// Result type for validation operations
pub type ValidationResult<T> = Result<T, Vec<ValidationError>>;

/// Trait for validatable types
pub trait Validate {
    /// Validate the object and return any errors
    fn validate(&self) -> Vec<ValidationError>;

    /// Check if the object is valid
    fn is_valid(&self) -> bool {
        self.validate().is_empty()
    }
}

impl Validate for DataSet {
    fn validate(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        // Validate name
        if self.name.is_empty() {
            errors.push(ValidationError::NameRequired);
        } else {
            if self.name.len() > MAX_DATASET_NAME_LENGTH {
                errors.push(ValidationError::NameTooLong {
                    max: MAX_DATASET_NAME_LENGTH,
                    actual: self.name.len(),
                });
            }
            if self.name.trim().is_empty() {
                errors.push(ValidationError::NameOnlyWhitespace);
            }
        }

        // Validate field count
        if self.fields.len() > MAX_FIELDS_PER_DATASET {
            errors.push(ValidationError::TooManyFields {
                max: MAX_FIELDS_PER_DATASET,
                actual: self.fields.len(),
            });
        }

        // Validate each field
        for (index, field) in self.fields.iter().enumerate() {
            let field_errors = field.validate();
            for error in field_errors {
                errors.push(ValidationError::FieldError {
                    index,
                    error: Box::new(error),
                });
            }
        }

        errors
    }
}

impl Validate for FieldValue {
    fn validate(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        // Validate label
        if self.label.is_empty() {
            errors.push(ValidationError::LabelRequired);
        } else if self.label.len() > MAX_FIELD_LABEL_LENGTH {
            errors.push(ValidationError::LabelTooLong {
                max: MAX_FIELD_LABEL_LENGTH,
                actual: self.label.len(),
            });
        }

        // Validate dynamic rule if present
        if let super::FieldValueType::Dynamic { rule } = &self.value {
            errors.extend(rule.validate());
        }

        errors
    }
}

impl Validate for DynamicRule {
    fn validate(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        match self {
            DynamicRule::Sequence { increment, .. } => {
                if *increment == 0 {
                    errors.push(ValidationError::SequenceIncrementZero);
                }
            }
            DynamicRule::RandomString { length, charset } => {
                if *length < MIN_RANDOM_STRING_LENGTH || *length > MAX_RANDOM_STRING_LENGTH {
                    errors.push(ValidationError::RandomStringLengthOutOfRange {
                        min: MIN_RANDOM_STRING_LENGTH,
                        max: MAX_RANDOM_STRING_LENGTH,
                        actual: *length,
                    });
                }
                if !charset.has_any_selected() {
                    errors.push(ValidationError::NoCharsetSelected);
                }
            }
            DynamicRule::RandomNumber { min, max } => {
                if min > max {
                    errors.push(ValidationError::RandomNumberRangeInvalid {
                        min: *min,
                        max: *max,
                    });
                }
            }
            DynamicRule::Timestamp { format } => {
                if format.is_empty() {
                    errors.push(ValidationError::TimestampFormatRequired);
                }
            }
            DynamicRule::Uuid => {
                // UUID has no validation requirements
            }
        }

        errors
    }
}

impl CharsetFlags {
    /// Check if at least one character type is selected
    pub fn has_any_selected(&self) -> bool {
        self.uppercase || self.lowercase || self.digits || self.symbols
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FieldType, FieldValueType};

    // ============================================
    // DataSet validation tests
    // ============================================

    #[test]
    fn test_dataset_valid() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Valid Name".to_string(),
            description: None,
            fields: vec![],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        assert!(dataset.is_valid());
        assert!(dataset.validate().is_empty());
    }

    #[test]
    fn test_dataset_name_required() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "".to_string(),
            description: None,
            fields: vec![],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let errors = dataset.validate();
        assert!(errors.contains(&ValidationError::NameRequired));
    }

    #[test]
    fn test_dataset_name_too_long() {
        let long_name = "a".repeat(101);
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: long_name.clone(),
            description: None,
            fields: vec![],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let errors = dataset.validate();
        assert!(errors.contains(&ValidationError::NameTooLong {
            max: 100,
            actual: 101,
        }));
    }

    #[test]
    fn test_dataset_name_only_whitespace() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "   ".to_string(),
            description: None,
            fields: vec![],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let errors = dataset.validate();
        assert!(errors.contains(&ValidationError::NameOnlyWhitespace));
    }

    #[test]
    fn test_dataset_too_many_fields() {
        let fields: Vec<FieldValue> = (0..101)
            .map(|i| FieldValue {
                id: format!("field-{}", i),
                label: format!("Field {}", i),
                value: FieldValueType::Static {
                    value: "test".to_string(),
                },
                field_type: FieldType::Text,
            })
            .collect();

        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Test".to_string(),
            description: None,
            fields,
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let errors = dataset.validate();
        assert!(errors.iter().any(|e| matches!(
            e,
            ValidationError::TooManyFields {
                max: 100,
                actual: 101
            }
        )));
    }

    #[test]
    fn test_dataset_with_invalid_field() {
        let dataset = DataSet {
            id: "test-id".to_string(),
            name: "Valid Name".to_string(),
            description: None,
            fields: vec![FieldValue {
                id: "field-1".to_string(),
                label: "".to_string(), // Invalid: empty label
                value: FieldValueType::Static {
                    value: "test".to_string(),
                },
                field_type: FieldType::Text,
            }],
            tags: vec![],
            is_template: false,
            created_at: "2025-01-01T00:00:00Z".to_string(),
            updated_at: "2025-01-01T00:00:00Z".to_string(),
        };

        let errors = dataset.validate();
        assert!(errors
            .iter()
            .any(|e| matches!(e, ValidationError::FieldError { index: 0, .. })));
    }

    // ============================================
    // FieldValue validation tests
    // ============================================

    #[test]
    fn test_field_value_valid() {
        let field = FieldValue {
            id: "field-1".to_string(),
            label: "Email".to_string(),
            value: FieldValueType::Static {
                value: "test@example.com".to_string(),
            },
            field_type: FieldType::Email,
        };

        assert!(field.is_valid());
    }

    #[test]
    fn test_field_value_label_required() {
        let field = FieldValue {
            id: "field-1".to_string(),
            label: "".to_string(),
            value: FieldValueType::Static {
                value: "test".to_string(),
            },
            field_type: FieldType::Text,
        };

        let errors = field.validate();
        assert!(errors.contains(&ValidationError::LabelRequired));
    }

    #[test]
    fn test_field_value_label_too_long() {
        let long_label = "a".repeat(51);
        let field = FieldValue {
            id: "field-1".to_string(),
            label: long_label,
            value: FieldValueType::Static {
                value: "test".to_string(),
            },
            field_type: FieldType::Text,
        };

        let errors = field.validate();
        assert!(errors.contains(&ValidationError::LabelTooLong {
            max: 50,
            actual: 51,
        }));
    }

    // ============================================
    // DynamicRule validation tests
    // ============================================

    #[test]
    fn test_sequence_valid() {
        let rule = DynamicRule::Sequence {
            prefix: "test+".to_string(),
            suffix: "@example.com".to_string(),
            start: 1,
            increment: 1,
            current: 1,
        };

        assert!(rule.is_valid());
    }

    #[test]
    fn test_sequence_increment_zero() {
        let rule = DynamicRule::Sequence {
            prefix: "test+".to_string(),
            suffix: "@example.com".to_string(),
            start: 1,
            increment: 0,
            current: 1,
        };

        let errors = rule.validate();
        assert!(errors.contains(&ValidationError::SequenceIncrementZero));
    }

    #[test]
    fn test_random_string_valid() {
        let rule = DynamicRule::RandomString {
            length: 10,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: true,
                digits: false,
                symbols: false,
            },
        };

        assert!(rule.is_valid());
    }

    #[test]
    fn test_random_string_length_too_short() {
        let rule = DynamicRule::RandomString {
            length: 0,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let errors = rule.validate();
        assert!(errors.iter().any(|e| matches!(
            e,
            ValidationError::RandomStringLengthOutOfRange {
                min: 1,
                max: 100,
                actual: 0
            }
        )));
    }

    #[test]
    fn test_random_string_length_too_long() {
        let rule = DynamicRule::RandomString {
            length: 101,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let errors = rule.validate();
        assert!(errors.iter().any(|e| matches!(
            e,
            ValidationError::RandomStringLengthOutOfRange {
                min: 1,
                max: 100,
                actual: 101
            }
        )));
    }

    #[test]
    fn test_random_string_no_charset() {
        let rule = DynamicRule::RandomString {
            length: 10,
            charset: CharsetFlags {
                uppercase: false,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let errors = rule.validate();
        assert!(errors.contains(&ValidationError::NoCharsetSelected));
    }

    #[test]
    fn test_random_number_valid() {
        let rule = DynamicRule::RandomNumber { min: 1, max: 100 };

        assert!(rule.is_valid());
    }

    #[test]
    fn test_random_number_equal_min_max() {
        let rule = DynamicRule::RandomNumber { min: 50, max: 50 };

        assert!(rule.is_valid());
    }

    #[test]
    fn test_random_number_invalid_range() {
        let rule = DynamicRule::RandomNumber { min: 100, max: 1 };

        let errors = rule.validate();
        assert!(errors.contains(&ValidationError::RandomNumberRangeInvalid { min: 100, max: 1 }));
    }

    #[test]
    fn test_timestamp_valid() {
        let rule = DynamicRule::Timestamp {
            format: "YYYY-MM-DD".to_string(),
        };

        assert!(rule.is_valid());
    }

    #[test]
    fn test_timestamp_empty_format() {
        let rule = DynamicRule::Timestamp {
            format: "".to_string(),
        };

        let errors = rule.validate();
        assert!(errors.contains(&ValidationError::TimestampFormatRequired));
    }

    #[test]
    fn test_uuid_valid() {
        let rule = DynamicRule::Uuid;

        assert!(rule.is_valid());
    }

    // ============================================
    // CharsetFlags tests
    // ============================================

    #[test]
    fn test_charset_has_any_selected() {
        let charset = CharsetFlags {
            uppercase: true,
            lowercase: false,
            digits: false,
            symbols: false,
        };

        assert!(charset.has_any_selected());
    }

    #[test]
    fn test_charset_none_selected() {
        let charset = CharsetFlags::default();

        assert!(!charset.has_any_selected());
    }
}
