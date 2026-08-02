use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Canonical representation of a protocol message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalMessage {
    /// Protocol version.
    pub version: String,

    /// Message category.
    pub category: String,

    /// Message kind.
    pub kind: String,

    /// Message ID.
    pub id: String,

    /// Timestamp.
    pub timestamp: i64,

    /// The payload as a JSON value.
    pub payload: serde_json::Value,

    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

impl CanonicalMessage {
    /// Creates a new canonical message.
    pub fn new(
        version: impl Into<String>,
        category: impl Into<String>,
        kind: impl Into<String>,
        id: impl Into<String>,
        timestamp: i64,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            version: version.into(),
            category: category.into(),
            kind: kind.into(),
            id: id.into(),
            timestamp,
            payload,
            metadata: None,
        }
    }

    /// Serializes this message to JSON bytes in a deterministic way.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        // First serialize to ensure consistent structure
        let bytes = serde_json::to_vec(self)?;
        // Re-parse to normalize
        let normalized: serde_json::Value = serde_json::from_slice(&bytes)?;
        // Serialize again
        serde_json::to_vec(&normalized)
    }

    /// Computes the JSON Canonicalization Scheme (JCS) hash.
    pub fn canonical_hash(&self) -> Result<String, Box<dyn std::error::Error>> {
        let bytes = self.to_canonical_bytes()?;
        let hash = Sha256::digest(&bytes);
        Ok(format!("{:x}", hash))
    }
}

/// JCS (JSON Canonicalization Scheme) helpers.
pub mod jcs {
    use serde::Serialize;
    use sha2::{Digest, Sha256};

    /// Canonicalize a JSON value according to JCS.
    pub fn canonicalize<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
        // Serialize to JSON
        let bytes = serde_json::to_vec(value)?;
        // Parse back to ensure consistent representation
        let parsed: serde_json::Value = serde_json::from_slice(&bytes)?;
        // Serialize again
        serde_json::to_vec(&parsed)
    }

    /// Compute a JCS-SHA256 fingerprint.
    pub fn fingerprint<T: Serialize>(value: &T) -> Result<String, Box<dyn std::error::Error>> {
        let canonical = canonicalize(value)?;
        let hash = Sha256::digest(&canonical);
        Ok(format!("{:x}", hash))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use serde_json::json;

        #[test]
        fn test_canonicalize_object() {
            let value = json!({"b": 2, "a": 1});
            let canonical = canonicalize(&value).unwrap();
            let parsed: serde_json::Value = serde_json::from_slice(&canonical).unwrap();
            // Keys should be in sorted order
            let keys: Vec<&str> = parsed
                .as_object()
                .unwrap()
                .keys()
                .map(|s| s.as_str())
                .collect();
            assert_eq!(keys, vec!["a", "b"]);
        }

        #[test]
        fn test_fingerprint_deterministic() {
            let value = json!({"test": "data"});
            let fp1 = fingerprint(&value).unwrap();
            let fp2 = fingerprint(&value).unwrap();
            assert_eq!(fp1, fp2);
        }

        #[test]
        fn test_fingerprint_different_data() {
            let v1 = json!({"a": 1});
            let v2 = json!({"a": 2});
            assert_ne!(fingerprint(&v1).unwrap(), fingerprint(&v2).unwrap());
        }
    }
}

/// Maximum payload size for canonical messages.
pub const MAX_CANONICAL_PAYLOAD_SIZE: usize = 1024 * 1024; // 1 MB

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_canonical_message_new() {
        let msg = CanonicalMessage::new(
            "1.0",
            "command",
            "sdk.initialize",
            "msg-1",
            1700000000000,
            json!({"version": "1.0"}),
        );
        assert_eq!(msg.version, "1.0");
        assert_eq!(msg.category, "command");
    }

    #[test]
    fn test_canonical_message_to_bytes() {
        let msg = CanonicalMessage::new(
            "1.0",
            "command",
            "sdk.initialize",
            "msg-1",
            1700000000000,
            json!({"version": "1.0"}),
        );
        let bytes = msg.to_canonical_bytes().unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_canonical_message_hash() {
        let msg = CanonicalMessage::new(
            "1.0",
            "command",
            "sdk.initialize",
            "msg-1",
            1700000000000,
            json!({"version": "1.0"}),
        );
        let hash = msg.canonical_hash().unwrap();
        assert_eq!(hash.len(), 64); // SHA-256 hex length
    }

    #[test]
    fn test_canonical_message_deterministic() {
        let msg1 = CanonicalMessage::new(
            "1.0",
            "command",
            "sdk.initialize",
            "msg-1",
            1700000000000,
            json!({"version": "1.0"}),
        );
        let msg2 = msg1.clone();
        assert_eq!(
            msg1.to_canonical_bytes().unwrap(),
            msg2.to_canonical_bytes().unwrap()
        );
    }

    #[test]
    fn test_max_canonical_payload_size() {
        assert_eq!(MAX_CANONICAL_PAYLOAD_SIZE, 1024 * 1024);
    }
}
