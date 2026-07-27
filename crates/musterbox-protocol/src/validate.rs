use crate::id::MessageId;
use crate::timestamp::ProtocolTimestamp;
use crate::value::ProtocolValue;

/// Validation error for protocol messages.
#[derive(Debug, Clone)]
pub struct ValidationError {
    /// The field path where the error occurred.
    pub path: String,

    /// The error message.
    pub message: String,

    /// The error kind.
    pub kind: ValidationErrorKind,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "validation error at {}: {}", self.path, self.message)
    }
}

impl std::error::Error for ValidationError {}

/// The kind of validation error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationErrorKind {
    /// Missing required field.
    MissingRequired,

    /// Invalid format.
    InvalidFormat,

    /// Value out of range.
    OutOfRange,

    /// String too long.
    StringTooLong,

    /// Payload too large.
    PayloadTooLarge,

    /// Invalid timestamp.
    InvalidTimestamp,

    /// Invalid ID format.
    InvalidId,

    /// Invalid value.
    InvalidValue,

    /// Invalid extension.
    InvalidExtension,
}

/// Result type for validation operations.
pub type ValidationResult<T> = Result<T, Vec<ValidationError>>;

/// Validates a protocol timestamp.
pub fn validate_timestamp(ts: &ProtocolTimestamp, path: &str) -> ValidationResult<()> {
    let mut errors = Vec::new();

    // Timestamp must be positive
    if ts.as_millis() <= 0 {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "Timestamp must be positive".to_string(),
            kind: ValidationErrorKind::InvalidTimestamp,
        });
    }

    // Timestamp must be in reasonable range (not too far in the future)
    let now = ProtocolTimestamp::now();
    let max_future = 365 * 24 * 60 * 60 * 1000; // 1 year in milliseconds
    if ts.as_millis() > now.as_millis() + max_future {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "Timestamp is too far in the future".to_string(),
            kind: ValidationErrorKind::InvalidTimestamp,
        });
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Validates a message ID.
pub fn validate_message_id(id: &MessageId, path: &str) -> ValidationResult<()> {
    let mut errors = Vec::new();

    if id.as_str().is_empty() {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "ID cannot be empty".to_string(),
            kind: ValidationErrorKind::InvalidId,
        });
    }

    if id.as_str().len() > 128 {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "ID exceeds maximum length of 128 characters".to_string(),
            kind: ValidationErrorKind::StringTooLong,
        });
    }

    // Check for control characters
    if id.as_str().chars().any(|c| c.is_control()) {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "ID contains control characters".to_string(),
            kind: ValidationErrorKind::InvalidFormat,
        });
    }

    // Check for path traversal
    if id.as_str().contains('/') || id.as_str().contains('\\') {
        errors.push(ValidationError {
            path: path.to_string(),
            message: "ID contains path separator characters".to_string(),
            kind: ValidationErrorKind::InvalidFormat,
        });
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Validates a bounded protocol value.
pub fn validate_value(value: &ProtocolValue, path: &str) -> ValidationResult<()> {
    let mut errors = Vec::new();

    match value {
        ProtocolValue::String(s) => {
            if s.len() > 8192 {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!(
                        "String value too long: {} bytes (max 8192)",
                        s.len()
                    ),
                    kind: ValidationErrorKind::StringTooLong,
                });
            }
        }
        ProtocolValue::Array(arr) => {
            if arr.len() > 1024 {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!(
                        "Array too large: {} elements (max 1024)",
                        arr.len()
                    ),
                    kind: ValidationErrorKind::OutOfRange,
                });
            }
            // Recursively validate array elements
            for (i, item) in arr.iter().enumerate() {
                let mut item_errors = validate_value(item, &format!("{}.{}", path, i));
                if let Err(ref mut errs) = item_errors {
                    errors.append(errs);
                }
            }
        }
        ProtocolValue::Object(map) => {
            if map.len() > 128 {
                errors.push(ValidationError {
                    path: path.to_string(),
                    message: format!(
                        "Object too large: {} properties (max 128)",
                        map.len()
                    ),
                    kind: ValidationErrorKind::OutOfRange,
                });
            }
            // Recursively validate object values
            for (key, val) in map.iter() {
                let mut val_errors = validate_value(val, &format!("{}.{}", path, key));
                if let Err(ref mut errs) = val_errors {
                    errors.append(errs);
                }
            }
        }
        _ => {} // Other types are always valid
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Validates payload size.
pub fn validate_payload_size(
    size: usize,
    max_size: usize,
    path: &str,
) -> ValidationResult<()> {
    if size > max_size {
        Err(vec![ValidationError {
            path: path.to_string(),
            message: format!(
                "Payload too large: {} bytes (max {})",
                size, max_size
            ),
            kind: ValidationErrorKind::PayloadTooLarge,
        }])
    } else {
        Ok(())
    }
}

/// Maximum string length for protocol values.
pub const MAX_STRING_LENGTH: usize = 8192;

/// Maximum array length for protocol values.
pub const MAX_ARRAY_LENGTH: usize = 1024;

/// Maximum object property count for protocol values.
pub const MAX_OBJECT_PROPERTIES: usize = 128;

/// Maximum nesting depth for protocol values.
pub const MAX_NESTING_DEPTH: usize = 10;

/// Maximum total payload size.
pub const MAX_TOTAL_PAYLOAD_SIZE: usize = 65536;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_timestamp_valid() {
        let ts = ProtocolTimestamp::now();
        assert!(validate_timestamp(&ts, "timestamp").is_ok());
    }

    #[test]
    fn test_validate_timestamp_zero() {
        let ts = ProtocolTimestamp::from_millis(0);
        assert!(validate_timestamp(&ts, "timestamp").is_err());
    }

    #[test]
    fn test_validate_timestamp_negative() {
        let ts = ProtocolTimestamp::from_millis(-1000);
        assert!(validate_timestamp(&ts, "timestamp").is_err());
    }

    #[test]
    fn test_validate_message_id_valid() {
        let id = MessageId::new("test-id-123").unwrap();
        assert!(validate_message_id(&id, "id").is_ok());
    }

    #[test]
    fn test_validate_message_id_empty() {
        let result = MessageId::new("");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_message_id_control_chars() {
        let result = MessageId::new("test\x00id");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_message_id_path_separator() {
        let id = MessageId::new("test/id").unwrap();
        assert!(validate_message_id(&id, "id").is_err());
    }

    #[test]
    fn test_validate_value_string() {
        let value = ProtocolValue::String("hello".to_string());
        assert!(validate_value(&value, "test").is_ok());
    }

    #[test]
    fn test_validate_value_string_too_long() {
        let long_string = "x".repeat(8193);
        let value = ProtocolValue::String(long_string);
        assert!(validate_value(&value, "test").is_err());
    }

    #[test]
    fn test_validate_value_array() {
        let value = ProtocolValue::Array(vec![
            ProtocolValue::Integer(1),
            ProtocolValue::Integer(2),
        ]);
        assert!(validate_value(&value, "test").is_ok());
    }

    #[test]
    fn test_validate_value_object() {
        let map = vec![("key".to_string(), ProtocolValue::String("value".to_string()))];
        let value = ProtocolValue::Object(map);
        assert!(validate_value(&value, "test").is_ok());
    }

    #[test]
    fn test_validate_payload_size_ok() {
        assert!(validate_payload_size(100, 1000, "payload").is_ok());
    }

    #[test]
    fn test_validate_payload_size_too_large() {
        assert!(validate_payload_size(2000, 1000, "payload").is_err());
    }

    #[test]
    fn test_validation_error_display() {
        let err = ValidationError {
            path: "test.field".to_string(),
            message: "invalid value".to_string(),
            kind: ValidationErrorKind::InvalidValue,
        };
        let display = format!("{}", err);
        assert!(display.contains("test.field"));
        assert!(display.contains("invalid value"));
    }

    #[test]
    fn test_max_constants() {
        assert_eq!(MAX_STRING_LENGTH, 8192);
        assert_eq!(MAX_ARRAY_LENGTH, 1024);
        assert_eq!(MAX_OBJECT_PROPERTIES, 128);
        assert_eq!(MAX_NESTING_DEPTH, 10);
        assert_eq!(MAX_TOTAL_PAYLOAD_SIZE, 65536);
    }
}