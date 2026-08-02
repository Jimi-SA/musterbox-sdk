use musterbox_protocol::version::ProtocolVersion;

use crate::error::{TransportError, TransportErrorCode};

#[derive(Debug)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl ValidationError {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedProtocolMessage {
    pub raw: serde_json::Value,
    pub protocol_version: ProtocolVersion,
    pub message_category: String,
}

impl ParsedProtocolMessage {
    pub fn from_json(json: &serde_json::Value) -> Result<Self, TransportError> {
        let version = extract_protocol_version(json)?;
        let category = extract_message_category(json)?;
        Ok(Self {
            raw: json.clone(),
            protocol_version: version,
            message_category: category,
        })
    }

    pub fn validate(&self) -> Result<ValidatedProtocolMessage, Vec<ValidationError>> {
        let mut errors = Vec::new();

        if let Some(v) = self.raw.get("version").and_then(|v| v.as_str()) {
            if v.is_empty() || v.len() > 16 {
                errors.push(ValidationError::new(
                    "version",
                    "invalid protocol version format",
                ));
            }
        }

        if let Some(cat) = self.raw.get("category").and_then(|c| c.as_str()) {
            let valid = ["command", "event", "response", "acknowledgement"];
            if !valid.contains(&cat) {
                errors.push(ValidationError::new(
                    "category",
                    format!("unknown category: {}", cat),
                ));
            }
        }

        if let Some(payload) = self.raw.get("payload") {
            let size = estimate_json_size(payload);
            if size > 65536 {
                errors.push(ValidationError::new(
                    "payload",
                    "payload exceeds maximum size",
                ));
            }
        }

        if errors.is_empty() {
            let inner_payload = self.raw.get("payload").cloned().unwrap_or(self.raw.clone());
            Ok(ValidatedProtocolMessage {
                version: self.protocol_version,
                category: self.message_category.clone(),
                payload: inner_payload,
            })
        } else {
            Err(errors)
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedProtocolMessage {
    pub version: ProtocolVersion,
    pub category: String,
    pub payload: serde_json::Value,
}

impl ValidatedProtocolMessage {
    pub fn protocol_version(&self) -> ProtocolVersion {
        self.version
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn payload(&self) -> &serde_json::Value {
        &self.payload
    }

    pub fn into_payload(self) -> serde_json::Value {
        self.payload
    }

    pub fn deserialize<T: serde::de::DeserializeOwned>(&self) -> Result<T, TransportError> {
        serde_json::from_value(self.payload.clone()).map_err(|e| {
            TransportError::new(
                TransportErrorCode::InvalidResponseFormat,
                format!("failed to deserialize validated payload: {}", e),
            )
        })
    }
}

fn extract_protocol_version(json: &serde_json::Value) -> Result<ProtocolVersion, TransportError> {
    let version_str = json
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            TransportError::new(
                TransportErrorCode::InvalidResponseFormat,
                "response missing protocol version",
            )
        })?;

    let parts: Vec<&str> = version_str.split('.').collect();
    if parts.len() < 2 {
        return Err(TransportError::new(
            TransportErrorCode::InvalidResponseFormat,
            format!("invalid protocol version format: {}", version_str),
        ));
    }

    let major: u16 = parts[0].parse().map_err(|_| {
        TransportError::new(
            TransportErrorCode::InvalidResponseFormat,
            format!("invalid major version: {}", parts[0]),
        )
    })?;
    let minor: u16 = parts[1].parse().map_err(|_| {
        TransportError::new(
            TransportErrorCode::InvalidResponseFormat,
            format!("invalid minor version: {}", parts[1]),
        )
    })?;

    Ok(ProtocolVersion::new(major, minor))
}

fn extract_message_category(json: &serde_json::Value) -> Result<String, TransportError> {
    json.get("category")
        .and_then(|c| c.as_str())
        .map(String::from)
        .ok_or_else(|| {
            TransportError::new(
                TransportErrorCode::InvalidResponseFormat,
                "response missing message category",
            )
        })
}

fn estimate_json_size(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Null => 4,
        serde_json::Value::Bool(_) => 5,
        serde_json::Value::Number(n) => n.to_string().len(),
        serde_json::Value::String(s) => s.len() + 2,
        serde_json::Value::Array(arr) => arr.iter().map(estimate_json_size).sum::<usize>() + 2,
        serde_json::Value::Object(map) => {
            map.iter()
                .map(|(k, v)| k.len() + 3 + estimate_json_size(v))
                .sum::<usize>()
                + 2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_message() {
        let json = serde_json::json!({
            "version": "1.0",
            "category": "response",
            "payload": {"status": "ok"}
        });
        let parsed = ParsedProtocolMessage::from_json(&json).unwrap();
        assert_eq!(parsed.protocol_version.major, 1);
        assert_eq!(parsed.protocol_version.minor, 0);
        assert_eq!(parsed.message_category, "response");
    }

    #[test]
    fn rejects_missing_version() {
        let json = serde_json::json!({"category": "response"});
        let result = ParsedProtocolMessage::from_json(&json);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            TransportErrorCode::InvalidResponseFormat
        );
    }

    #[test]
    fn rejects_missing_category() {
        let json = serde_json::json!({"version": "1.0"});
        let result = ParsedProtocolMessage::from_json(&json);
        assert!(result.is_err());
    }

    #[test]
    fn validates_successfully() {
        let json = serde_json::json!({
            "version": "1.0",
            "category": "response",
            "payload": {"status": "ok"}
        });
        let parsed = ParsedProtocolMessage::from_json(&json).unwrap();
        let validated = parsed.validate().unwrap();
        assert_eq!(validated.category(), "response");
    }

    #[test]
    fn validates_unknown_category() {
        let json = serde_json::json!({
            "version": "1.0",
            "category": "unknown_type",
            "payload": {}
        });
        let parsed = ParsedProtocolMessage::from_json(&json).unwrap();
        let result = parsed.validate();
        assert!(result.is_err());
    }

    #[test]
    fn deserializes_validated_message() {
        #[derive(serde::Deserialize)]
        struct TestPayload {
            status: String,
            code: u16,
        }

        let json = serde_json::json!({
            "version": "1.0",
            "category": "response",
            "payload": {"status": "ok", "code": 200}
        });
        let parsed = ParsedProtocolMessage::from_json(&json).unwrap();
        let validated = parsed.validate().unwrap();
        let payload: TestPayload = validated.deserialize().unwrap();
        assert_eq!(payload.status, "ok");
        assert_eq!(payload.code, 200);
    }
}
