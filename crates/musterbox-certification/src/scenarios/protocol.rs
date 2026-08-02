//! PROT-001..006 — protocol and compatibility scenarios.

use musterbox_protocol::{
    CapabilitySet, CompatibilityDecision, CompatibilityOffer, EventEnvelope, EventKind,
    EventSource, MessageId, ProtocolVersion,
};
use musterbox_transport::{ParsedProtocolMessage, TransportErrorCode};

use crate::scenarios::cert;

fn sdk_capabilities() -> CapabilitySet {
    CapabilitySet {
        protocol_versions: vec!["1.0".to_string()],
        categories: vec!["event".to_string(), "command".to_string()],
        features: vec!["batching".to_string(), "heartbeat".to_string()],
        extensions: Vec::new(),
    }
}

/// PROT-001 — Capability negotiation reaches a compatible decision.
pub(crate) fn capability_negotiation() -> crate::runner::CertificationResult {
    cert(
        "PROT-001",
        "protocol",
        "Capability negotiation yields compatibility",
        || {
            let sdk = sdk_capabilities();
            let server = CapabilitySet::with_protocol_version("1.0");
            if !sdk.is_compatible_with(&server) {
                return Err("1.0 SDK rejected a 1.0 server".into());
            }
            let offer = CompatibilityOffer::new("1.0", sdk);
            if offer.protocol_version != "1.0" {
                return Err("offer version mismatch".into());
            }
            if !offer.capabilities.is_compatible_with(&server) {
                return Err("offered capabilities incompatible".into());
            }
            let decision = CompatibilityDecision::Compatible {
                negotiated_version: "1.0".to_string(),
                shared_capabilities: offer.capabilities.clone(),
            };
            if !decision.is_compatible() {
                return Err("decision must be fully compatible".into());
            }
            Ok("negotiated 1.0 with shared capabilities".into())
        },
    )
}

/// PROT-002 — Protocol version compatibility rules.
pub(crate) fn version_compatibility() -> crate::runner::CertificationResult {
    cert(
        "PROT-002",
        "protocol",
        "Protocol version compatibility rules",
        || {
            let current = ProtocolVersion::CURRENT;
            if current.major != 1 || current.minor != 0 {
                return Err("CURRENT is not 1.0".into());
            }
            if !current.is_compatible_with(ProtocolVersion::new(1, 0)) {
                return Err("1.0 must be compatible with itself".into());
            }
            if current.is_compatible_with(ProtocolVersion::new(2, 0)) {
                return Err("major 2 must not be compatible with 1.0".into());
            }
            if current.is_compatible_with(ProtocolVersion::new(0, 9)) {
                return Err("0.9 must not be compatible with 1.0".into());
            }
            if !current.is_exact(ProtocolVersion::new(1, 0)) {
                return Err("is_exact(1.0) must be true".into());
            }
            if current.is_exact(ProtocolVersion::new(1, 1)) {
                return Err("is_exact(1.1) must be false".into());
            }
            Ok("1.0 self-compatible; 0.9 and 2.0 rejected".into())
        },
    )
}

/// PROT-003 — Partial compatibility falls back to shared capabilities.
pub(crate) fn partial_compatibility() -> crate::runner::CertificationResult {
    cert(
        "PROT-003",
        "protocol",
        "Partial compatibility detected",
        || {
            let mut sdk = CapabilitySet::with_protocol_version("1.0");
            sdk.protocol_versions.push("1.1".to_string());
            sdk.categories.push("event".to_string());
            let mut server = CapabilitySet::with_protocol_version("1.1");
            server.categories.push("telemetry".to_string());
            if sdk.is_compatible_with(&server) {
                return Err("server requires category the SDK lacks".into());
            }
            let decision = CompatibilityDecision::PartiallyCompatible {
                fallback_version: "1.0".to_string(),
                compatible_capabilities: sdk,
                incompatible_capabilities: vec!["telemetry".to_string()],
            };
            if !decision.is_partially_compatible() {
                return Err("decision must be partially compatible".into());
            }
            if decision.is_compatible() {
                return Err("partial compatibility must not report full compatibility".into());
            }
            Ok("partial fallback negotiated to 1.0".into())
        },
    )
}

/// PROT-004 — Incompatible versions are rejected outright.
pub(crate) fn incompatible_versions() -> crate::runner::CertificationResult {
    cert(
        "PROT-004",
        "protocol",
        "Incompatible versions rejected",
        || {
            let sdk = CapabilitySet::with_protocol_version("1.0");
            let remote = CapabilitySet::with_protocol_version("9.0");
            if sdk.is_compatible_with(&remote) {
                return Err("9.0 must be incompatible with 1.0".into());
            }
            let decision = CompatibilityDecision::Incompatible {
                reason: "no common protocol version".to_string(),
                supported_versions: vec!["9.0".to_string()],
            };
            if decision.is_compatible() || decision.is_partially_compatible() {
                return Err("incompatible decision must reject".into());
            }
            Ok("no common version -> rejected".into())
        },
    )
}

/// PROT-005 — Message identities and envelopes carry the right metadata.
pub(crate) fn message_id_and_envelope() -> crate::runner::CertificationResult {
    cert(
        "PROT-005",
        "protocol",
        "Message ids and envelope metadata",
        || {
            let message_id = MessageId::new("0e3f80c9-1f2a-4b5c-8d9e-0a1b2c3d4e5f")
                .map_err(|e| format!("message id rejected: {e}"))?;
            let envelope = EventEnvelope::new(
                message_id,
                EventKind::GameplayObservationSubmitted,
                EventSource::GameClient,
                serde_json::json!({"score": 42}),
            );
            if envelope.metadata.source != EventSource::GameClient {
                return Err("source does not match".into());
            }
            if envelope.metadata.event_kind != EventKind::GameplayObservationSubmitted {
                return Err("event kind does not match".into());
            }
            if envelope.metadata.envelope.message_id.to_string().is_empty() {
                return Err("message id missing from metadata".into());
            }
            if envelope.event["score"] != 42 {
                return Err("payload not preserved".into());
            }
            Ok("envelope metadata and payload verified".into())
        },
    )
}

/// PROT-006 — Inbound protocol messages are validated before use.
pub(crate) fn protocol_message_validation() -> crate::runner::CertificationResult {
    cert("PROT-006", "protocol", "Inbound message validation", || {
        let good = serde_json::json!({
            "version": "1.0",
            "category": "response",
            "payload": {"status": "ok"}
        });
        let parsed = ParsedProtocolMessage::from_json(&good)
            .map_err(|e| format!("good message rejected: {e}"))?;
        let validated = parsed
            .validate()
            .map_err(|errors| format!("good message failed validation: {errors:?}"))?;
        if validated.protocol_version() != ProtocolVersion::CURRENT {
            return Err("validated version mismatch".into());
        }
        if validated.category() != "response" {
            return Err("validated category mismatch".into());
        }
        let bad = serde_json::json!({
            "version": "1.0",
            "category": "unknown_type",
            "payload": {}
        });
        match ParsedProtocolMessage::from_json(&bad) {
            Ok(parsed) if parsed.validate().is_err() => {}
            Ok(_) => return Err("unknown category must fail validation".into()),
            Err(e) => return Err(format!("valid envelope failed to parse: {e}")),
        }
        let missing = serde_json::json!({"payload": {}});
        match ParsedProtocolMessage::from_json(&missing) {
            Err(e) if e.code == TransportErrorCode::InvalidResponseFormat => {}
            Err(e) => return Err(format!("unexpected error: {e}")),
            Ok(_) => return Err("message without version must be rejected".into()),
        }
        Ok("valid messages accepted; malformed rejected".into())
    })
}
