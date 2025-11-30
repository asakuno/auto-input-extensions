//! Error types for import/export operations

use thiserror::Error;

/// Errors that can occur during import operations
#[derive(Debug, Error)]
pub enum ImportError {
    /// JSON/CSV parse error with location info
    #[error("Parse error at line {line}, column {column}: {message}")]
    ParseError {
        line: usize,
        column: usize,
        message: String,
    },

    /// Validation error for a specific field
    #[error("Validation error for field '{field}': {message}")]
    ValidationError { field: String, message: String },

    /// Unsupported file format
    #[error("Unsupported format: expected JSON or CSV")]
    UnsupportedFormat,

    /// Empty file or no data to import
    #[error("No data to import: file is empty")]
    EmptyData,

    /// JSON-specific parse error
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),

    /// CSV-specific parse error
    #[error("CSV error: {0}")]
    CsvError(String),
}

/// Errors that can occur during parsing of dynamic value notations
#[derive(Debug, Error, PartialEq)]
pub enum ParseError {
    /// Invalid format for a dynamic rule notation
    #[error("Invalid {rule_type} format: {message}")]
    InvalidFormat { rule_type: String, message: String },

    /// Missing required parameter
    #[error("Missing parameter '{param}' for {rule_type}")]
    MissingParameter { rule_type: String, param: String },

    /// Invalid parameter value
    #[error("Invalid value for '{param}': {message}")]
    InvalidValue { param: String, message: String },

    /// Unknown rule type
    #[error("Unknown dynamic rule type: {0}")]
    UnknownRuleType(String),
}

impl ImportError {
    /// Create a parse error with location
    pub fn parse_error(line: usize, column: usize, message: impl Into<String>) -> Self {
        ImportError::ParseError {
            line,
            column,
            message: message.into(),
        }
    }

    /// Create a validation error
    pub fn validation_error(field: impl Into<String>, message: impl Into<String>) -> Self {
        ImportError::ValidationError {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl ParseError {
    /// Create an invalid format error
    pub fn invalid_format(rule_type: impl Into<String>, message: impl Into<String>) -> Self {
        ParseError::InvalidFormat {
            rule_type: rule_type.into(),
            message: message.into(),
        }
    }

    /// Create a missing parameter error
    pub fn missing_parameter(rule_type: impl Into<String>, param: impl Into<String>) -> Self {
        ParseError::MissingParameter {
            rule_type: rule_type.into(),
            param: param.into(),
        }
    }

    /// Create an invalid value error
    pub fn invalid_value(param: impl Into<String>, message: impl Into<String>) -> Self {
        ParseError::InvalidValue {
            param: param.into(),
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_import_error_parse_error() {
        let err = ImportError::parse_error(10, 5, "Unexpected token");
        let msg = format!("{}", err);
        assert!(msg.contains("line 10"));
        assert!(msg.contains("column 5"));
        assert!(msg.contains("Unexpected token"));
    }

    #[test]
    fn test_import_error_validation_error() {
        let err = ImportError::validation_error("name", "Cannot be empty");
        let msg = format!("{}", err);
        assert!(msg.contains("name"));
        assert!(msg.contains("Cannot be empty"));
    }

    #[test]
    fn test_parse_error_invalid_format() {
        let err = ParseError::invalid_format("SEQ", "requires 4 parameters");
        let msg = format!("{}", err);
        assert!(msg.contains("SEQ"));
        assert!(msg.contains("requires 4 parameters"));
    }

    #[test]
    fn test_parse_error_missing_parameter() {
        let err = ParseError::missing_parameter("SEQ", "prefix");
        let msg = format!("{}", err);
        assert!(msg.contains("prefix"));
        assert!(msg.contains("SEQ"));
    }

    #[test]
    fn test_parse_error_invalid_value() {
        let err = ParseError::invalid_value("length", "must be a positive integer");
        let msg = format!("{}", err);
        assert!(msg.contains("length"));
        assert!(msg.contains("must be a positive integer"));
    }
}
