use serde::Serialize;
use sha2::{Digest, Sha256};

/// A content fingerprint for protocol messages.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContentFingerprint {
    /// The raw hash bytes.
    hash: [u8; 32],
}

impl ContentFingerprint {
    /// Creates a fingerprint from raw bytes.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let hash = hasher.finalize().into();
        Self { hash }
    }

    /// Creates a fingerprint from a JSON-serializable value.
    pub fn from_json<T: Serialize>(value: &T) -> Result<Self, serde_json::Error> {
        let bytes = serde_json::to_vec(value)?;
        Ok(Self::from_bytes(&bytes))
    }

    /// Returns the hex representation of the fingerprint.
    pub fn to_hex(&self) -> String {
        self.hash
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect()
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.hash
    }

    /// Creates a fingerprint from a hex string.
    pub fn from_hex(hex: &str) -> Result<Self, String> {
        if hex.len() != 64 {
            return Err(format!("Invalid hex length: {} (expected 64)", hex.len()));
        }
        let mut hash = [0u8; 32];
        for (i, chunk) in hex.as_bytes().chunks(2).enumerate() {
            let s = std::str::from_utf8(chunk)
                .map_err(|_| "Invalid UTF-8 in hex string".to_string())?;
            hash[i] = u8::from_str_radix(s, 16)
                .map_err(|e| format!("Invalid hex at position {}: {}", i, e))?;
        }
        Ok(Self { hash })
    }
}

impl std::fmt::Display for ContentFingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

/// An envelope fingerprint that includes metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnvelopeFingerprint {
    /// The content fingerprint.
    content: ContentFingerprint,
    /// Metadata used in the fingerprint.
    metadata_hash: ContentFingerprint,
}

impl EnvelopeFingerprint {
    /// Creates an envelope fingerprint from content and metadata.
    pub fn new(content: &ContentFingerprint, metadata_hash: &ContentFingerprint) -> Self {
        Self {
            content: content.clone(),
            metadata_hash: metadata_hash.clone(),
        }
    }

    /// Returns the content fingerprint.
    pub fn content(&self) -> &ContentFingerprint {
        &self.content
    }

    /// Returns the metadata hash.
    pub fn metadata_hash(&self) -> &ContentFingerprint {
        &self.metadata_hash
    }

    /// Returns the combined hex representation.
    pub fn to_hex(&self) -> String {
        format!("{}:{}", self.content.to_hex(), self.metadata_hash.to_hex())
    }
}

/// Compute a deterministic JSON canonicalization of a value.
pub fn canonicalize_json<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
    // Use a deterministic serializer that sorts keys
    let bytes = serde_json::to_vec(value)?;
    // Re-parse and re-serialize to ensure consistent ordering
    let parsed: serde_json::Value = serde_json::from_slice(&bytes)?;
    let canonical = serde_json::to_vec(&parsed)?;
    Ok(canonical)
}

/// Compute a content fingerprint for a JSON-serializable value.
pub fn fingerprint<T: Serialize>(value: &T) -> Result<ContentFingerprint, Box<dyn std::error::Error>> {
    let canonical = canonicalize_json(value)?;
    Ok(ContentFingerprint::from_bytes(&canonical))
}

/// Maximum size of data that can be fingerprinted.
pub const MAX_FINGERPRINT_SIZE: usize = 1024 * 1024; // 1 MB

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    #[derive(Serialize)]
    struct TestMessage {
        id: String,
        kind: String,
        data: i32,
    }

    #[test]
    fn test_content_fingerprint_from_bytes() {
        let fp = ContentFingerprint::from_bytes(b"hello world");
        assert_eq!(fp.to_hex().len(), 64);
    }

    #[test]
    fn test_content_fingerprint_deterministic() {
        let fp1 = ContentFingerprint::from_bytes(b"test data");
        let fp2 = ContentFingerprint::from_bytes(b"test data");
        assert_eq!(fp1, fp2);
    }

    #[test]
    fn test_content_fingerprint_different_data() {
        let fp1 = ContentFingerprint::from_bytes(b"data1");
        let fp2 = ContentFingerprint::from_bytes(b"data2");
        assert_ne!(fp1, fp2);
    }

    #[test]
    fn test_content_fingerprint_from_json() {
        let msg = TestMessage {
            id: "1".to_string(),
            kind: "test".to_string(),
            data: 42,
        };
        let fp = ContentFingerprint::from_json(&msg).unwrap();
        assert_eq!(fp.to_hex().len(), 64);
    }

    #[test]
    fn test_content_fingerprint_hex_roundtrip() {
        let fp1 = ContentFingerprint::from_bytes(b"roundtrip test");
        let hex = fp1.to_hex();
        let fp2 = ContentFingerprint::from_hex(&hex).unwrap();
        assert_eq!(fp1, fp2);
    }

    #[test]
    fn test_content_fingerprint_from_hex_invalid_length() {
        let result = ContentFingerprint::from_hex("abc");
        assert!(result.is_err());
    }

    #[test]
    fn test_content_fingerprint_display() {
        let fp = ContentFingerprint::from_bytes(b"display test");
        let display = format!("{}", fp);
        assert_eq!(display.len(), 64);
    }

    #[test]
    fn test_envelope_fingerprint() {
        let content = ContentFingerprint::from_bytes(b"content");
        let metadata = ContentFingerprint::from_bytes(b"metadata");
        let env_fp = EnvelopeFingerprint::new(&content, &metadata);
        assert_eq!(env_fp.content(), &content);
        assert_eq!(env_fp.metadata_hash(), &metadata);
        assert!(env_fp.to_hex().contains(':'));
    }

    #[test]
    fn test_canonicalize_json() {
        let msg = TestMessage {
            id: "1".to_string(),
            kind: "test".to_string(),
            data: 42,
        };
        let canonical = canonicalize_json(&msg).unwrap();
        assert!(!canonical.is_empty());
    }

    #[test]
    fn test_fingerprint_function() {
        let msg = TestMessage {
            id: "1".to_string(),
            kind: "test".to_string(),
            data: 42,
        };
        let fp = fingerprint(&msg).unwrap();
        assert_eq!(fp.to_hex().len(), 64);
    }

    #[test]
    fn test_max_fingerprint_size() {
        assert_eq!(MAX_FINGERPRINT_SIZE, 1024 * 1024);
    }
}