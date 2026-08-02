//! Edge-case verification — musterbox-transport (24 tests).

use std::time::Duration;

use musterbox_config::Environment;
use musterbox_transport::{
    ControlPlaneClient, CorrelationId, DefaultEndpointResolver, EndpointResolver, IdempotencyKey,
    IdempotencyTracker, ParsedProtocolMessage, RetryPolicy, RetryState, TransportError,
    TransportErrorCode, redact::redact_header_value, redact::redact_json_body,
    redact::redact_url,
};

#[test]
fn correlation_id_unique_and_serializable() {
    let a = CorrelationId::new();
    let b = CorrelationId::new();
    assert_ne!(a.to_string(), b.to_string());
    assert_eq!(a.as_uuid().get_version(), Some(uuid::Version::Random));
    assert!(!a.to_string().is_empty());
}

#[test]
fn correlation_id_from_uuid_roundtrip() {
    let u = uuid::Uuid::new_v4();
    let c = CorrelationId::from_uuid(u);
    assert_eq!(*c.as_uuid(), u);
    assert_eq!(CorrelationId::from(u), u.into());
}

#[test]
fn idempotency_key_is_v4() {
    let k = IdempotencyKey::new();
    assert_eq!(k.as_uuid().get_version(), Some(uuid::Version::Random));
}

#[test]
fn idempotency_key_accepts_only_random_uuids() {
    let k = IdempotencyKey::from_uuid(uuid::Uuid::nil());
    assert_ne!(k.as_uuid().get_version(), Some(uuid::Version::Random));
}

#[test]
fn idempotency_tracker_stable_per_operation() {
    let t = IdempotencyTracker::new();
    let k1 = t.get_or_create_key("submit_event");
    let k2 = t.get_or_create_key("submit_event");
    assert_eq!(k1, k2);
    assert_eq!(t.len(), 1);
}

#[test]
fn idempotency_tracker_remove_creates_new() {
    let t = IdempotencyTracker::new();
    let k1 = t.get_or_create_key("op");
    t.remove_key("op");
    assert!(t.get_key("op").is_none());
    let k2 = t.get_or_create_key("op");
    assert_ne!(k1, k2);
}

#[test]
fn retry_policy_delay_bounded() {
    let p = RetryPolicy::new(5, Duration::from_millis(100), Duration::from_millis(1000));
    let d0 = p.delay_for_attempt(0);
    assert!(d0 >= Duration::from_millis(100));
    assert!(p.delay_for_attempt(100) <= Duration::from_millis(1500));
}

#[test]
fn retry_policy_do_not_retry() {
    let p = RetryPolicy::new(3, Duration::from_millis(10), Duration::from_millis(100));
    let err = TransportError::new(TransportErrorCode::AuthorizationForbidden, "nope");
    assert!(matches!(p.retry_decision(err), musterbox_transport::RetryDecision::DoNotRetry(_)));
}

#[test]
fn retry_state_tracks_attempts() {
    let mut s = RetryState::new(RetryPolicy::new(3, Duration::from_millis(1), Duration::from_millis(5)));
    assert!(s.should_retry());
    s.record_attempt();
    assert_eq!(s.attempt(), 1);
    let err = TransportError::new(TransportErrorCode::ConnectionFailed, "down");
    let decision = s.evaluate(err);
    assert!(matches!(decision, musterbox_transport::RetryDecision::RetryAfterDelay(_)));
}

#[test]
fn transport_error_builder_with_source() {
    let io = std::io::Error::new(std::io::ErrorKind::TimedOut, "io");
    let e = TransportError::new(TransportErrorCode::RequestTimeout, "slow")
        .with_source(io);
    assert_eq!(e.code_str(), "MBX-HTTP-001");
    assert!(e.is_retryable());
    assert!(e.source.is_some());
}

#[test]
fn transport_error_codes_unique() {
    let codes = [
        TransportErrorCode::RequestTimeout,
        TransportErrorCode::ConnectionFailed,
        TransportErrorCode::TlsHandshakeFailed,
        TransportErrorCode::InvalidResponseFormat,
        TransportErrorCode::ProtocolVersionMismatch,
        TransportErrorCode::RateLimitExceeded,
        TransportErrorCode::IdempotencyCollision,
        TransportErrorCode::AuthenticationRequired,
        TransportErrorCode::AuthorizationForbidden,
        TransportErrorCode::PayloadTooLarge,
        TransportErrorCode::RetryExhausted,
        TransportErrorCode::RequestCancelled,
        TransportErrorCode::EndpointResolutionFailed,
        TransportErrorCode::InvalidIdempotencyKey,
    ];
    let set: std::collections::HashSet<_> = codes.iter().map(TransportErrorCode::code).collect();
    assert_eq!(set.len(), codes.len());
}

#[test]
fn parsed_message_from_valid_json() {
    let json = serde_json::json!({
        "version": "1.0",
        "category": "event",
        "payload": { "k": "v" }
    });
    let m = ParsedProtocolMessage::from_json(&json).unwrap();
    assert_eq!(m.protocol_version.to_string(), "1.0");
    assert_eq!(m.message_category, "event");
    assert!(m.validate().is_ok());
}

#[test]
fn parsed_message_missing_version_err() {
    let json = serde_json::json!({ "category": "event" });
    let err = ParsedProtocolMessage::from_json(&json).unwrap_err();
    assert_eq!(err.code_str(), "MBX-HTTP-004");
}

#[test]
fn parsed_message_missing_category_err() {
    let json = serde_json::json!({ "version": "1.0" });
    assert!(ParsedProtocolMessage::from_json(&json).is_err());
}

#[test]
fn parsed_message_rejects_bad_category() {
    let json = serde_json::json!({ "version": "1.0", "category": "telepathy", "payload": {} });
    let m = ParsedProtocolMessage::from_json(&json).unwrap();
    let errors = m.validate().unwrap_err();
    assert!(errors.iter().any(|e| e.path == "category"));
}

#[test]
fn parsed_message_rejects_oversize_payload() {
    let big = "x".repeat(70_000);
    let json = serde_json::json!({ "version": "1.0", "category": "event", "payload": big });
    let m = ParsedProtocolMessage::from_json(&json).unwrap();
    let errors = m.validate().unwrap_err();
    assert!(errors.iter().any(|e| e.path == "payload"));
}

#[test]
fn parsed_message_rejects_empty_version() {
    let json = serde_json::json!({ "version": "", "category": "event", "payload": {} });
    assert!(ParsedProtocolMessage::from_json(&json).is_err());
}

#[test]
fn parsed_message_deserialize_payload() {
    #[derive(serde::Deserialize)]
    struct GameId { game_id: String }
    let json = serde_json::json!({ "version": "1.0", "category": "response", "payload": { "game_id": "abc" } });
    let m = ParsedProtocolMessage::from_json(&json).unwrap().validate().unwrap();
    let out: GameId = m.deserialize().unwrap();
    assert_eq!(out.game_id, "abc");
}

#[test]
fn redact_sensitive_headers_case_insensitive() {
    assert_eq!(redact_header_value("Authorization", "Bearer sekret"), "[REDACTED]");
    assert_eq!(redact_header_value("x-api-key", "k123"), "[REDACTED]");
    assert_eq!(redact_header_value("X-Request-Id", "req-1"), "req-1");
}

#[test]
fn redact_url_credentials() {
    let url = "https://user:pass@api.example.com/v1/events";
    let redacted = redact_url(url);
    assert!(!redacted.contains("pass"));
    assert!(redacted.contains("[REDACTED]"));
    let plain = redact_url("https://api.example.com/v1/events");
    assert_eq!(plain, "https://api.example.com/v1/events");
}

#[test]
fn redact_json_body_masks_sensitive_fields() {
    let body = serde_json::json!({ "token": "abc", "public": 1 });
    let out = redact_json_body(&body);
    assert_eq!(out["token"], "[REDACTED]");
    assert_eq!(out["public"], 1);
}

#[test]
fn endpoint_resolver_local_default() {
    let r = DefaultEndpointResolver::new(Environment::Local);
    let url = r.resolve_control_plane_url("/v1/health").unwrap();
    assert_eq!(url, "http://localhost:8081/v1/health");
    assert_eq!(r.environment(), Environment::Local);
}

#[test]
fn endpoint_resolver_custom_override() {
    let r = DefaultEndpointResolver::with_base_url(Environment::Local, "https://proxy.example.com".to_string()).with_override("/v1/events", "http://127.0.0.1:9000");
    let url = r.resolve_control_plane_url("/v1/events/batch").unwrap();
    assert_eq!(url, "http://127.0.0.1:9000/batch");
}

#[test]
fn client_user_agent_format() {
    let ua = ControlPlaneClient::user_agent();
    assert!(ua.contains("MusterBox-SDK/"), "got: {ua}");
    assert!(ua.contains("protocol"), "got: {ua}");
}

#[test]
fn client_debug_hides_secrets() {
    let client = ControlPlaneClient::new(
        Box::new(DefaultEndpointResolver::new(Environment::Local)),
        &musterbox_config::TransportConfig::default(),
    )
    .unwrap();
    let debug_str = format!("{client:?}");
    assert!(!debug_str.contains("api_key"));
    assert!(!debug_str.contains("token"));
    assert!(debug_str.contains("request_timeout"));
}
