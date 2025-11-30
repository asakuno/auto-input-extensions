//! Individual value generation rules implementation

use crate::models::CharsetFlags;
use chrono::{Local, Timelike, Datelike};
use rand::Rng;
use uuid::Uuid;
use regex::Regex;
use once_cell::sync::Lazy;

use super::{GenerateResult, GeneratorError};

use crate::models::{MAX_RANDOM_STRING_LENGTH, MIN_RANDOM_STRING_LENGTH};

// Character sets for random string generation
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()_+-=[]{}|;:,.<>?";

/// Generate a random string based on charset flags
pub fn generate_random_string(
    length: u32,
    charset: &CharsetFlags,
) -> Result<GenerateResult, GeneratorError> {
    // Validate length
    if length < MIN_RANDOM_STRING_LENGTH || length > MAX_RANDOM_STRING_LENGTH {
        return Err(GeneratorError::InvalidLength(length));
    }

    // Build charset
    let mut chars = String::new();
    if charset.uppercase {
        chars.push_str(UPPERCASE);
    }
    if charset.lowercase {
        chars.push_str(LOWERCASE);
    }
    if charset.digits {
        chars.push_str(DIGITS);
    }
    if charset.symbols {
        chars.push_str(SYMBOLS);
    }

    if chars.is_empty() {
        return Err(GeneratorError::EmptyCharset);
    }

    let chars: Vec<char> = chars.chars().collect();
    let mut rng = rand::thread_rng();
    let value: String = (0..length)
        .map(|_| {
            let idx = rng.gen_range(0..chars.len());
            chars[idx]
        })
        .collect();

    Ok(GenerateResult {
        value,
        new_sequence_state: None,
    })
}

/// Generate a random number within a range
pub fn generate_random_number(min: i64, max: i64) -> Result<GenerateResult, GeneratorError> {
    if min > max {
        return Err(GeneratorError::InvalidRange { min, max });
    }

    let mut rng = rand::thread_rng();
    let value = if min == max {
        min
    } else {
        rng.gen_range(min..=max)
    };

    Ok(GenerateResult {
        value: value.to_string(),
        new_sequence_state: None,
    })
}

// サポートするトークンの定義
static VALID_TOKENS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:YYYY|MM|DD|HH|mm|ss|[^A-Za-z])*$").unwrap()
});

/// Generate a timestamp based on format string
///
/// Supported format tokens:
/// - YYYY: 4-digit year
/// - MM: 2-digit month (01-12)
/// - DD: 2-digit day (01-31)
/// - HH: 2-digit hour (00-23)
/// - mm: 2-digit minute (00-59)
/// - ss: 2-digit second (00-59)
pub fn generate_timestamp(format: &str) -> Result<GenerateResult, GeneratorError> {
    // フォーマット文字列の検証
    if !VALID_TOKENS.is_match(format) {
        return Err(GeneratorError::InvalidTimestampFormat(format.to_string()));
    }

    // 空文字列チェック
    if format.is_empty() {
        return Err(GeneratorError::InvalidTimestampFormat(
            "Format string cannot be empty".to_string()
        ));
    }

    let now = Local::now();

    // トークンを順番に処理（長いトークンから先に処理）
    let value = format
        .replace("YYYY", &format!("{:04}", now.year()))
        .replace("MM", &format!("{:02}", now.month()))
        .replace("DD", &format!("{:02}", now.day()))
        .replace("HH", &format!("{:02}", now.hour()))
        .replace("mm", &format!("{:02}", now.minute()))
        .replace("ss", &format!("{:02}", now.second()));

    Ok(GenerateResult {
        value,
        new_sequence_state: None,
    })
}

/// Generate a UUID v4
pub fn generate_uuid() -> Result<GenerateResult, GeneratorError> {
    let uuid = Uuid::new_v4();
    Ok(GenerateResult {
        value: uuid.to_string(),
        new_sequence_state: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_string_length() {
        let charset = CharsetFlags {
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: false,
        };

        for length in [1, 10, 50, 100] {
            let result = generate_random_string(length, &charset).unwrap();
            assert_eq!(result.value.len(), length as usize);
        }
    }

    #[test]
    fn test_random_string_charset_uppercase() {
        let charset = CharsetFlags {
            uppercase: true,
            lowercase: false,
            digits: false,
            symbols: false,
        };

        let result = generate_random_string(100, &charset).unwrap();
        assert!(result.value.chars().all(|c| UPPERCASE.contains(c)));
    }

    #[test]
    fn test_random_string_charset_lowercase() {
        let charset = CharsetFlags {
            uppercase: false,
            lowercase: true,
            digits: false,
            symbols: false,
        };

        let result = generate_random_string(100, &charset).unwrap();
        assert!(result.value.chars().all(|c| LOWERCASE.contains(c)));
    }

    #[test]
    fn test_random_string_charset_digits() {
        let charset = CharsetFlags {
            uppercase: false,
            lowercase: false,
            digits: true,
            symbols: false,
        };

        let result = generate_random_string(100, &charset).unwrap();
        assert!(result.value.chars().all(|c| DIGITS.contains(c)));
    }

    #[test]
    fn test_random_string_charset_symbols() {
        let charset = CharsetFlags {
            uppercase: false,
            lowercase: false,
            digits: false,
            symbols: true,
        };

        let result = generate_random_string(100, &charset).unwrap();
        assert!(result.value.chars().all(|c| SYMBOLS.contains(c)));
    }

    #[test]
    fn test_random_number_range() {
        for _ in 0..100 {
            let result = generate_random_number(1, 10).unwrap();
            let num: i64 = result.value.parse().unwrap();
            assert!(num >= 1 && num <= 10);
        }
    }

    #[test]
    fn test_timestamp_format_tokens() {
        let result = generate_timestamp("YYYY-MM-DD").unwrap();
        let now = Local::now();

        // Verify year is correct
        assert!(result.value.starts_with(&format!("{:04}", now.year())));
    }

    #[test]
    fn test_uuid_format() {
        let result = generate_uuid().unwrap();

        // Parse as UUID to verify format
        let parsed = Uuid::parse_str(&result.value);
        assert!(parsed.is_ok());

        // Verify it's version 4
        assert_eq!(parsed.unwrap().get_version_num(), 4);
    }

    #[test]
    fn test_invalid_format_string() {
        let result = generate_timestamp("MMMMM");
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_format_string() {
        let result = generate_timestamp("");
        assert!(result.is_err());
    }

    #[test]
    fn test_mixed_valid_invalid_tokens() {
        let result = generate_timestamp("YYYY-ZZ-DD");
        assert!(result.is_err());
    }
}
