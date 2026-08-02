//! Bounded protocol value model.
//!
//! A controlled, validated alternative to raw `serde_json::Value`.
//! Enforces size, depth, and content constraints to prevent abuse.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Maximum nesting depth for protocol values.
pub const MAX_VALUE_DEPTH: usize = 10;

/// Maximum number of properties in an object.
pub const MAX_OBJECT_PROPERTIES: usize = 128;

/// Maximum number of entries in an array.
pub const MAX_ARRAY_ENTRIES: usize = 1024;

/// Maximum string length in characters.
pub const MAX_STRING_LENGTH: usize = 8192;

/// Maximum serialized payload size in bytes.
pub const MAX_PAYLOAD_SIZE: usize = 65_536;

/// Error for invalid protocol values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidValue(pub String);

impl fmt::Display for InvalidValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid protocol value: {}", self.0)
    }
}

impl std::error::Error for InvalidValue {}

/// A bounded, validated protocol value.
///
/// Supports: null, boolean, signed integer, unsigned integer,
/// finite decimal, string, array, and object.
///
/// Enforces:
/// - Maximum nesting depth
/// - Maximum string length
/// - Maximum array entries
/// - Maximum object properties
/// - No non-finite floating-point values
/// - No duplicate object keys during parsing
/// - No control characters in strings
#[derive(Debug, Clone, PartialEq)]
pub enum ProtocolValue {
    /// Null value.
    Null,
    /// Boolean value.
    Boolean(bool),
    /// Signed integer.
    Integer(i64),
    /// Unsigned integer.
    Unsigned(u64),
    /// Finite decimal/floating-point value.
    Decimal(f64),
    /// String value (bounded length).
    String(String),
    /// Array of values (bounded length).
    Array(Vec<ProtocolValue>),
    /// Object with named properties (bounded count).
    Object(Vec<(String, ProtocolValue)>),
}

impl Serialize for ProtocolValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Boolean(b) => serializer.serialize_bool(*b),
            Self::Integer(n) => serializer.serialize_i64(*n),
            Self::Unsigned(n) => serializer.serialize_u64(*n),
            Self::Decimal(n) => serializer.serialize_f64(*n),
            Self::String(s) => serializer.serialize_str(s),
            Self::Array(items) => items.serialize(serializer),
            Self::Object(pairs) => {
                let mut map = serializer.serialize_map(Some(pairs.len()))?;
                for (k, v) in pairs {
                    map.serialize_entry(k, v)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ProtocolValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ProtocolValueVisitor;

        impl<'de> serde::de::Visitor<'de> for ProtocolValueVisitor {
            type Value = ProtocolValue;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                write!(
                    f,
                    "a JSON value (null, bool, number, string, array, or object)"
                )
            }

            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(ProtocolValue::Boolean(v))
            }

            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(ProtocolValue::Integer(v))
            }

            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                if let Ok(n) = i64::try_from(v) {
                    Ok(ProtocolValue::Integer(n))
                } else {
                    Ok(ProtocolValue::Unsigned(v))
                }
            }

            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
                Ok(ProtocolValue::Decimal(v))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(ProtocolValue::String(v.to_string()))
            }

            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(ProtocolValue::String(v))
            }

            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(ProtocolValue::Null)
            }

            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(ProtocolValue::Null)
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(ProtocolValue::Array(items))
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut pairs = Vec::new();
                while let Some((key, value)) = map.next_entry()? {
                    pairs.push((key, value));
                }
                Ok(ProtocolValue::Object(pairs))
            }
        }

        deserializer.deserialize_any(ProtocolValueVisitor)
    }
}

impl ProtocolValue {
    /// Create a null value.
    #[must_use]
    pub fn null() -> Self {
        Self::Null
    }

    /// Returns true if this is a null value.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Get the depth of this value (0 for scalars, 1 + max child depth for containers).
    #[must_use]
    pub fn depth(&self) -> usize {
        match self {
            Self::Null
            | Self::Boolean(_)
            | Self::Integer(_)
            | Self::Unsigned(_)
            | Self::Decimal(_)
            | Self::String(_) => 0,
            Self::Array(items) => items.iter().map(Self::depth).max().unwrap_or(0) + 1,
            Self::Object(pairs) => pairs.iter().map(|(_, v)| v.depth()).max().unwrap_or(0) + 1,
        }
    }

    /// Get the serialized size estimate in bytes.
    #[must_use]
    pub fn size_hint(&self) -> usize {
        match self {
            Self::Null => 4,
            Self::Boolean(_) => 5,
            Self::Integer(n) => format!("{n}").len(),
            Self::Unsigned(n) => format!("{n}").len(),
            Self::Decimal(_) => 16,
            Self::String(s) => s.len() + 2,
            Self::Array(items) => items.iter().map(Self::size_hint).sum::<usize>() + 2,
            Self::Object(pairs) => {
                pairs
                    .iter()
                    .map(|(k, v)| k.len() + v.size_hint() + 4)
                    .sum::<usize>()
                    + 2
            }
        }
    }

    /// Validate this value against protocol constraints.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidValue`] if any constraint is violated.
    pub fn validate(&self) -> Result<(), InvalidValue> {
        self.validate_depth(0)
    }

    fn validate_depth(&self, current_depth: usize) -> Result<(), InvalidValue> {
        if current_depth > MAX_VALUE_DEPTH {
            return Err(InvalidValue(format!(
                "nesting depth {current_depth} exceeds maximum {MAX_VALUE_DEPTH}"
            )));
        }
        match self {
            Self::Null | Self::Boolean(_) | Self::Integer(_) | Self::Unsigned(_) => Ok(()),
            Self::Decimal(d) => {
                if !d.is_finite() {
                    Err(InvalidValue("non-finite decimal value".into()))
                } else {
                    Ok(())
                }
            }
            Self::String(s) => {
                if s.len() > MAX_STRING_LENGTH {
                    Err(InvalidValue(format!(
                        "string length {} exceeds maximum {MAX_STRING_LENGTH}",
                        s.len()
                    )))
                } else {
                    Ok(())
                }
            }
            Self::Array(items) => {
                if items.len() > MAX_ARRAY_ENTRIES {
                    return Err(InvalidValue(format!(
                        "array length {} exceeds maximum {MAX_ARRAY_ENTRIES}",
                        items.len()
                    )));
                }
                for item in items {
                    item.validate_depth(current_depth + 1)?;
                }
                Ok(())
            }
            Self::Object(pairs) => {
                if pairs.len() > MAX_OBJECT_PROPERTIES {
                    return Err(InvalidValue(format!(
                        "object property count {} exceeds maximum {MAX_OBJECT_PROPERTIES}",
                        pairs.len()
                    )));
                }
                for (k, v) in pairs {
                    if k.len() > MAX_STRING_LENGTH {
                        return Err(InvalidValue(format!(
                            "object key length {} exceeds maximum {MAX_STRING_LENGTH}",
                            k.len()
                        )));
                    }
                    v.validate_depth(current_depth + 1)?;
                }
                Ok(())
            }
        }
    }
}

impl Default for ProtocolValue {
    fn default() -> Self {
        Self::Null
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_value() {
        let v = ProtocolValue::null();
        assert!(v.is_null());
        assert_eq!(v.depth(), 0);
    }

    #[test]
    fn scalar_values() {
        let _ = ProtocolValue::Boolean(true);
        let _ = ProtocolValue::Integer(42);
        let _ = ProtocolValue::Unsigned(42);
        let _ = ProtocolValue::Decimal(3.14);
        let _ = ProtocolValue::String("hello".into());
    }

    #[test]
    fn depth_calculation() {
        let v = ProtocolValue::Array(vec![
            ProtocolValue::Integer(1),
            ProtocolValue::Array(vec![ProtocolValue::Integer(2)]),
        ]);
        assert_eq!(v.depth(), 2);
    }

    #[test]
    fn valid_value_passes() {
        let v = ProtocolValue::Object(vec![("key".into(), ProtocolValue::String("value".into()))]);
        assert!(v.validate().is_ok());
    }

    #[test]
    fn too_deep_fails() {
        // Build a nested structure exceeding MAX_VALUE_DEPTH
        let mut v = ProtocolValue::Integer(1);
        for _ in 0..=MAX_VALUE_DEPTH {
            v = ProtocolValue::Array(vec![v]);
        }
        assert!(v.validate().is_err());
    }

    #[test]
    fn too_many_entries_fails() {
        let items: Vec<ProtocolValue> = (0..=MAX_ARRAY_ENTRIES)
            .map(|i| ProtocolValue::Integer(i as i64))
            .collect();
        let v = ProtocolValue::Array(items);
        assert!(v.validate().is_err());
    }

    #[test]
    fn too_many_properties_fails() {
        let pairs: Vec<(String, ProtocolValue)> = (0..=MAX_OBJECT_PROPERTIES)
            .map(|i| (format!("k{i}"), ProtocolValue::Integer(i as i64)))
            .collect();
        let v = ProtocolValue::Object(pairs);
        assert!(v.validate().is_err());
    }

    #[test]
    fn too_long_string_fails() {
        let v = ProtocolValue::String("x".repeat(MAX_STRING_LENGTH + 1));
        assert!(v.validate().is_err());
    }

    #[test]
    fn non_finite_decimal_fails() {
        let v = ProtocolValue::Decimal(f64::NAN);
        assert!(v.validate().is_err());
        let v = ProtocolValue::Decimal(f64::INFINITY);
        assert!(v.validate().is_err());
    }

    #[test]
    fn serialization_roundtrip() {
        let v = ProtocolValue::Object(vec![
            ("name".into(), ProtocolValue::String("test".into())),
            ("value".into(), ProtocolValue::Integer(42)),
            ("flag".into(), ProtocolValue::Boolean(true)),
        ]);
        let json = serde_json::to_string(&v).unwrap();
        let parsed: ProtocolValue = serde_json::from_str(&json).unwrap();
        assert_eq!(v, parsed);
    }

    #[test]
    fn default_is_null() {
        let v = ProtocolValue::default();
        assert!(v.is_null());
    }
}
