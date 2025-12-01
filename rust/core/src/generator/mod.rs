//! Dynamic value generation
//!
//! This module generates dynamic values like sequences, random strings,
//! timestamps, and UUIDs.
//!
//! It also provides dataset field auto-generation from detected form fields.

mod rules;
mod dataset_generator;

pub use rules::*;
pub use dataset_generator::*;

use crate::models::DynamicRule;
use thiserror::Error;

/// Result of generating a dynamic value
#[derive(Debug, Clone, PartialEq)]
pub struct GenerateResult {
    /// The generated value
    pub value: String,
    /// For sequences, the new sequence state (current value after increment)
    pub new_sequence_state: Option<i64>,
}

/// Errors that can occur during value generation
#[derive(Debug, Error, PartialEq)]
pub enum GeneratorError {
    #[error("Invalid random string length: {0} (must be between 1 and 100)")]
    InvalidLength(u32),

    #[error("No charset selected for random string generation")]
    EmptyCharset,

    #[error("Invalid number range: min ({min}) must be less than or equal to max ({max})")]
    InvalidRange { min: i64, max: i64 },

    #[error("Invalid timestamp format: {0}")]
    InvalidTimestampFormat(String),

    #[error("Sequence overflow: current value {current} with increment {increment} would exceed i64 range")]
    SequenceOverflow { current: i64, increment: i64 },
}

/// Dynamic value generator
pub struct DynamicValueGenerator;

impl DynamicValueGenerator {
    /// Generate a dynamic value based on the rule
    ///
    /// # Arguments
    /// * `rule` - The dynamic rule to apply
    /// * `sequence_state` - For sequence rules, the current state (if any). If None, uses rule's current value.
    ///
    /// # Returns
    /// A GenerateResult with the generated value and new sequence state (if applicable)
    pub fn generate(
        rule: &DynamicRule,
        sequence_state: Option<i64>,
    ) -> Result<GenerateResult, GeneratorError> {
        match rule {
            DynamicRule::Sequence {
                prefix,
                suffix,
                increment,
                current,
                ..
            } => {
                let current_value = sequence_state.unwrap_or(*current);

                // オーバーフローチェック
                let new_state = current_value.checked_add(*increment)
                    .ok_or(GeneratorError::SequenceOverflow {
                        current: current_value,
                        increment: *increment,
                    })?;

                let value = format!("{}{}{}", prefix, current_value, suffix);

                Ok(GenerateResult {
                    value,
                    new_sequence_state: Some(new_state),
                })
            }
            DynamicRule::RandomString { length, charset } => {
                rules::generate_random_string(*length, charset)
            }
            DynamicRule::RandomNumber { min, max } => rules::generate_random_number(*min, *max),
            DynamicRule::Timestamp { format } => rules::generate_timestamp(format),
            DynamicRule::Uuid => rules::generate_uuid(),
        }
    }

    /// Reset a sequence rule to its start value
    ///
    /// Returns a new DynamicRule with the current value reset to start
    pub fn reset_sequence(rule: &DynamicRule) -> DynamicRule {
        match rule {
            DynamicRule::Sequence {
                prefix,
                suffix,
                start,
                increment,
                ..
            } => DynamicRule::Sequence {
                prefix: prefix.clone(),
                suffix: suffix.clone(),
                start: *start,
                increment: *increment,
                current: *start,
            },
            // For non-sequence rules, return a clone
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CharsetFlags;

    // ========================================
    // Task 5.1: Sequence generation tests
    // ========================================

    #[test]
    fn test_sequence_generation_basic() {
        let rule = DynamicRule::Sequence {
            prefix: "test+".to_string(),
            suffix: "@example.com".to_string(),
            start: 1,
            increment: 1,
            current: 1,
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value, "test+1@example.com");
        assert_eq!(result.new_sequence_state, Some(2));
    }

    #[test]
    fn test_sequence_generation_with_state() {
        let rule = DynamicRule::Sequence {
            prefix: "user".to_string(),
            suffix: "".to_string(),
            start: 1,
            increment: 1,
            current: 1,
        };

        // Use external sequence state
        let result = DynamicValueGenerator::generate(&rule, Some(10)).unwrap();
        assert_eq!(result.value, "user10");
        assert_eq!(result.new_sequence_state, Some(11));
    }

    #[test]
    fn test_sequence_generation_custom_increment() {
        let rule = DynamicRule::Sequence {
            prefix: "id_".to_string(),
            suffix: "".to_string(),
            start: 100,
            increment: 10,
            current: 100,
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value, "id_100");
        assert_eq!(result.new_sequence_state, Some(110));
    }

    #[test]
    fn test_sequence_generation_negative_increment() {
        let rule = DynamicRule::Sequence {
            prefix: "countdown_".to_string(),
            suffix: "".to_string(),
            start: 10,
            increment: -1,
            current: 10,
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value, "countdown_10");
        assert_eq!(result.new_sequence_state, Some(9));
    }

    #[test]
    fn test_sequence_reset() {
        let rule = DynamicRule::Sequence {
            prefix: "test+".to_string(),
            suffix: "@example.com".to_string(),
            start: 1,
            increment: 1,
            current: 50, // Current is different from start
        };

        let reset = DynamicValueGenerator::reset_sequence(&rule);

        if let DynamicRule::Sequence { current, start, .. } = reset {
            assert_eq!(current, start);
            assert_eq!(current, 1);
        } else {
            panic!("Expected Sequence rule");
        }
    }

    #[test]
    fn test_sequence_reset_non_sequence_returns_clone() {
        let rule = DynamicRule::Uuid;
        let reset = DynamicValueGenerator::reset_sequence(&rule);
        assert_eq!(reset, DynamicRule::Uuid);
    }

    // ========================================
    // Task 5.2: Random value generation tests
    // ========================================

    #[test]
    fn test_random_string_lowercase_only() {
        let rule = DynamicRule::RandomString {
            length: 10,
            charset: CharsetFlags {
                uppercase: false,
                lowercase: true,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 10);
        assert!(result.value.chars().all(|c| c.is_ascii_lowercase()));
        assert!(result.new_sequence_state.is_none());
    }

    #[test]
    fn test_random_string_uppercase_only() {
        let rule = DynamicRule::RandomString {
            length: 8,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 8);
        assert!(result.value.chars().all(|c| c.is_ascii_uppercase()));
    }

    #[test]
    fn test_random_string_digits_only() {
        let rule = DynamicRule::RandomString {
            length: 6,
            charset: CharsetFlags {
                uppercase: false,
                lowercase: false,
                digits: true,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 6);
        assert!(result.value.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn test_random_string_mixed_charset() {
        let rule = DynamicRule::RandomString {
            length: 20,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: true,
                digits: true,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 20);
        assert!(result.value.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn test_random_string_with_symbols() {
        let rule = DynamicRule::RandomString {
            length: 50,
            charset: CharsetFlags {
                uppercase: false,
                lowercase: false,
                digits: false,
                symbols: true,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 50);
        // All characters should be symbols
        let symbols = "!@#$%^&*()_+-=[]{}|;:,.<>?";
        assert!(result.value.chars().all(|c| symbols.contains(c)));
    }

    #[test]
    fn test_random_string_minimum_length() {
        let rule = DynamicRule::RandomString {
            length: 1,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 1);
    }

    #[test]
    fn test_random_string_maximum_length() {
        let rule = DynamicRule::RandomString {
            length: 100,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: true,
                digits: true,
                symbols: true,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value.len(), 100);
    }

    #[test]
    fn test_random_string_invalid_length_zero() {
        let rule = DynamicRule::RandomString {
            length: 0,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(result, Err(GeneratorError::InvalidLength(0))));
    }

    #[test]
    fn test_random_string_invalid_length_too_long() {
        let rule = DynamicRule::RandomString {
            length: 101,
            charset: CharsetFlags {
                uppercase: true,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(result, Err(GeneratorError::InvalidLength(101))));
    }

    #[test]
    fn test_random_string_empty_charset() {
        let rule = DynamicRule::RandomString {
            length: 10,
            charset: CharsetFlags {
                uppercase: false,
                lowercase: false,
                digits: false,
                symbols: false,
            },
        };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(result, Err(GeneratorError::EmptyCharset)));
    }

    #[test]
    fn test_random_number_basic() {
        let rule = DynamicRule::RandomNumber { min: 1, max: 100 };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        let num: i64 = result.value.parse().unwrap();
        assert!(num >= 1 && num <= 100);
        assert!(result.new_sequence_state.is_none());
    }

    #[test]
    fn test_random_number_same_min_max() {
        let rule = DynamicRule::RandomNumber { min: 42, max: 42 };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        assert_eq!(result.value, "42");
    }

    #[test]
    fn test_random_number_negative_range() {
        let rule = DynamicRule::RandomNumber {
            min: -100,
            max: -50,
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        let num: i64 = result.value.parse().unwrap();
        assert!(num >= -100 && num <= -50);
    }

    #[test]
    fn test_random_number_invalid_range() {
        let rule = DynamicRule::RandomNumber { min: 100, max: 1 };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(
            result,
            Err(GeneratorError::InvalidRange { min: 100, max: 1 })
        ));
    }

    // ========================================
    // Task 5.3: Timestamp and UUID tests
    // ========================================

    #[test]
    fn test_timestamp_iso_date() {
        let rule = DynamicRule::Timestamp {
            format: "YYYY-MM-DD".to_string(),
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        // Should match pattern like "2025-01-15"
        let parts: Vec<&str> = result.value.split('-').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].len(), 4); // Year
        assert_eq!(parts[1].len(), 2); // Month
        assert_eq!(parts[2].len(), 2); // Day
        assert!(result.new_sequence_state.is_none());
    }

    #[test]
    fn test_timestamp_datetime_slash() {
        let rule = DynamicRule::Timestamp {
            format: "YYYY/MM/DD HH:mm:ss".to_string(),
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        // Should match pattern like "2025/01/15 14:30:45"
        assert!(result.value.contains('/'));
        assert!(result.value.contains(':'));
    }

    #[test]
    fn test_timestamp_custom_format() {
        let rule = DynamicRule::Timestamp {
            format: "DD/MM/YYYY".to_string(),
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        let parts: Vec<&str> = result.value.split('/').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].len(), 2); // Day
        assert_eq!(parts[1].len(), 2); // Month
        assert_eq!(parts[2].len(), 4); // Year
    }

    #[test]
    fn test_timestamp_time_only() {
        let rule = DynamicRule::Timestamp {
            format: "HH:mm:ss".to_string(),
        };

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        let parts: Vec<&str> = result.value.split(':').collect();
        assert_eq!(parts.len(), 3);
    }

    #[test]
    fn test_uuid_generation() {
        let rule = DynamicRule::Uuid;

        let result = DynamicValueGenerator::generate(&rule, None).unwrap();
        // UUID v4 format: xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx
        let parts: Vec<&str> = result.value.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 4);
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 12);
        // Version should be 4
        assert!(parts[2].starts_with('4'));
        assert!(result.new_sequence_state.is_none());
    }

    #[test]
    fn test_uuid_uniqueness() {
        let rule = DynamicRule::Uuid;

        let result1 = DynamicValueGenerator::generate(&rule, None).unwrap();
        let result2 = DynamicValueGenerator::generate(&rule, None).unwrap();

        assert_ne!(result1.value, result2.value);
    }

    #[test]
    fn test_sequence_overflow_positive() {
        let rule = DynamicRule::Sequence {
            prefix: "id_".to_string(),
            suffix: "".to_string(),
            start: i64::MAX - 5,
            increment: 10,
            current: i64::MAX - 5,
        };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(result, Err(GeneratorError::SequenceOverflow { .. })));
    }

    #[test]
    fn test_sequence_overflow_negative() {
        let rule = DynamicRule::Sequence {
            prefix: "id_".to_string(),
            suffix: "".to_string(),
            start: i64::MIN + 5,
            increment: -10,
            current: i64::MIN + 5,
        };

        let result = DynamicValueGenerator::generate(&rule, None);
        assert!(matches!(result, Err(GeneratorError::SequenceOverflow { .. })));
    }
}
