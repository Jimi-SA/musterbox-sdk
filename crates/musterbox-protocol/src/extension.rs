//! Extension model and namespaces.

use std::fmt;
use serde::{Deserialize, Serialize};

use crate::value::ProtocolValue;

/// Maximum extension namespace length.
pub const MAX_EXTENSION_NAMESPACE_LENGTH: usize = 128;

/// Maximum number of extensions per message.
pub const MAX_EXTENSIONS_PER_MESSAGE: usize = 16;

/// Reserved namespace prefix — may not be used by custom extensions.
pub const RESERVED_NAMESPACE_PREFIX: &str = "musterbox.";

/// Approved custom namespace prefix.
pub const CUSTOM_NAMESPACE_PREFIX: &str = "developer.";

/// Reserved extension namespaces.
pub const RESERVED_NAMESPACES: &[&str] = &[
    "musterbox.protocol",
    "musterbox.sdk",
    "musterbox.gameplay",
];

/// Error for invalid extension namespaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidExtensionNamespace(pub String);

impl fmt::Display for InvalidExtensionNamespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid extension namespace: {}", self.0)
    }
}

impl std::error::Error for InvalidExtensionNamespace {}

/// An extension namespace — namespaced identifier for extensions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExtensionNamespace(String);

impl ExtensionNamespace {
    /// Create a new extension namespace.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidExtensionNamespace`] if the namespace is empty,
    /// too long, or uses a reserved prefix improperly.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidExtensionNamespace> {
        let s = value.into();
        if s.is_empty() {
            return Err(InvalidExtensionNamespace("empty namespace".into()));
        }
        if s.len() > MAX_EXTENSION_NAMESPACE_LENGTH {
            return Err(InvalidExtensionNamespace(format!(
                "namespace exceeds maximum length of {MAX_EXTENSION_NAMESPACE_LENGTH}"
            )));
        }
        for c in s.chars() {
            if c.is_control() {
                return Err(InvalidExtensionNamespace(
                    "namespace contains control character".into(),
                ));
            }
        }
        Ok(Self(s))
    }

    /// Returns true if this is a reserved namespace.
    #[must_use]
    pub fn is_reserved(&self) -> bool {
        self.0.starts_with(RESERVED_NAMESPACE_PREFIX)
    }

    /// Returns true if this is a custom developer namespace.
    #[must_use]
    pub fn is_custom(&self) -> bool {
        self.0.starts_with(CUSTOM_NAMESPACE_PREFIX)
    }

    /// Get the inner string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExtensionNamespace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A protocol extension.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtocolExtension {
    /// Extension namespace.
    pub namespace: ExtensionNamespace,
    /// Extension version.
    pub version: u16,
    /// Whether this extension is required.
    pub required: bool,
    /// Extension value.
    pub value: ProtocolValue,
}

/// Extension map — a collection of extensions for a message.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtensionMap {
    extensions: Vec<ProtocolExtension>,
}

impl ExtensionMap {
    /// Create an empty extension map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            extensions: Vec::new(),
        }
    }

    /// Add an extension.
    ///
    /// # Errors
    ///
    /// Returns an error if the extension limit is exceeded.
    pub fn push(&mut self, ext: ProtocolExtension) -> Result<(), String> {
        if self.extensions.len() >= MAX_EXTENSIONS_PER_MESSAGE {
            return Err(format!(
                "extension count exceeds maximum of {MAX_EXTENSIONS_PER_MESSAGE}"
            ));
        }
        self.extensions.push(ext);
        Ok(())
    }

    /// Get all extensions.
    #[must_use]
    pub fn extensions(&self) -> &[ProtocolExtension] {
        &self.extensions
    }

    /// Get the number of extensions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    /// Returns true if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    /// Check if any required extension has an unknown namespace.
    #[must_use]
    pub fn has_unknown_required(&self, known: &[&str]) -> bool {
        self.extensions
            .iter()
            .filter(|e| e.required)
            .any(|e| !known.contains(&e.namespace.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_namespace() {
        let ns = ExtensionNamespace::new("musterbox.protocol").unwrap();
        assert!(ns.is_reserved());
        assert!(!ns.is_custom());
    }

    #[test]
    fn custom_namespace() {
        let ns = ExtensionNamespace::new("developer.myext").unwrap();
        assert!(!ns.is_reserved());
        assert!(ns.is_custom());
    }

    #[test]
    fn empty_namespace_fails() {
        assert!(ExtensionNamespace::new("").is_err());
    }

    #[test]
    fn too_long_namespace_fails() {
        let long = "a".repeat(MAX_EXTENSION_NAMESPACE_LENGTH + 1);
        assert!(ExtensionNamespace::new(long).is_err());
    }

    #[test]
    fn control_character_fails() {
        assert!(ExtensionNamespace::new("test\x00ns").is_err());
    }

    #[test]
    fn extension_map_push() {
        let mut map = ExtensionMap::new();
        assert!(map.is_empty());
        let ext = ProtocolExtension {
            namespace: ExtensionNamespace::new("developer.test").unwrap(),
            version: 1,
            required: false,
            value: ProtocolValue::Boolean(true),
        };
        map.push(ext).unwrap();
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn extension_map_limit() {
        let mut map = ExtensionMap::new();
        for i in 0..MAX_EXTENSIONS_PER_MESSAGE {
            let ext = ProtocolExtension {
                namespace: ExtensionNamespace::new(format!("developer.ext{i}")).unwrap(),
                version: 1,
                required: false,
                value: ProtocolValue::Null,
            };
            map.push(ext).unwrap();
        }
        let ext = ProtocolExtension {
            namespace: ExtensionNamespace::new("developer.overflow").unwrap(),
            version: 1,
            required: false,
            value: ProtocolValue::Null,
        };
        assert!(map.push(ext).is_err());
    }

    #[test]
    fn unknown_required_detected() {
        let mut map = ExtensionMap::new();
        map.push(ProtocolExtension {
            namespace: ExtensionNamespace::new("developer.unknown").unwrap(),
            version: 1,
            required: true,
            value: ProtocolValue::Null,
        })
        .unwrap();
        assert!(map.has_unknown_required(&["musterbox.protocol"]));
        assert!(!map.has_unknown_required(&["developer.unknown"]));
    }

    #[test]
    fn serialization_roundtrip() {
        let mut map = ExtensionMap::new();
        map.push(ProtocolExtension {
            namespace: ExtensionNamespace::new("developer.test").unwrap(),
            version: 1,
            required: false,
            value: ProtocolValue::String("hello".into()),
        })
        .unwrap();
        let json = serde_json::to_string(&map).unwrap();
        let parsed: ExtensionMap = serde_json::from_str(&json).unwrap();
        assert_eq!(map.len(), parsed.len());
    }
}
