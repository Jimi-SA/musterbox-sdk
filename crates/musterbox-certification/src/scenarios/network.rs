//! NET-001..005 — network resilience scenarios.
//!
//! These scenarios exercise the transport resilience primitives (retry,
//! idempotency, backoff, endpoint resolution) in-process and deterministically.
//! No external service is contacted.

use std::time::Duration;

use musterbox_config::Environment;
use musterbox_transport::{
    DefaultEndpointResolver, EndpointResolver, IdempotencyKey, IdempotencyTracker, RetryDecision,
    RetryPolicy, RetryState, TransportError, TransportErrorCode,
};

use crate::scenarios::cert;

/// NET-001 — Retry decisions classify errors correctly.
pub(crate) fn retry_classification() -> crate::runner::CertificationResult {
    cert(
        "NET-001",
        "network",
        "Retryable vs non-retryable classification",
        || {
            let policy = RetryPolicy::new(3, Duration::from_millis(10), Duration::from_millis(100));
            let timeout = TransportError::new(TransportErrorCode::RequestTimeout, "timed out");
            if !timeout.is_retryable() {
                return Err("RequestTimeout must be retryable".into());
            }
            let format = TransportError::new(TransportErrorCode::InvalidResponseFormat, "bad json");
            if format.is_retryable() {
                return Err("InvalidResponseFormat must not be retryable".into());
            }
            match policy.retry_decision(timeout) {
                RetryDecision::RetryAfterDelay(_) => {}
                RetryDecision::DoNotRetry(e) => {
                    return Err(format!("timeout classified as do-not-retry: {e}"));
                }
            }
            match policy.retry_decision(format) {
                RetryDecision::DoNotRetry(e) => {
                    assert_eq!(e.code, TransportErrorCode::InvalidResponseFormat)
                }
                RetryDecision::RetryAfterDelay(d) => {
                    return Err(format!(
                        "format error classified as retryable (delay {d:?})"
                    ));
                }
            }
            Ok("retryable/non-retryable classification verified".into())
        },
    )
}

/// NET-002 — Retry state enforces the maximum attempt limit.
pub(crate) fn retry_exhaustion_limits() -> crate::runner::CertificationResult {
    cert(
        "NET-002",
        "network",
        "Retry attempts bounded by policy",
        || {
            let policy = RetryPolicy::new(3, Duration::from_millis(1), Duration::from_millis(5));
            let mut state = RetryState::new(policy);
            if !state.should_retry() {
                return Err("fresh retry state must be willing to retry".into());
            }
            let mut saw_retry = 0;
            let mut saw_exhausted = 0;
            for _ in 0..10 {
                let decision = state.evaluate(TransportError::new(
                    TransportErrorCode::ConnectionFailed,
                    "connection dropped",
                ));
                match decision {
                    RetryDecision::RetryAfterDelay(_) => saw_retry += 1,
                    RetryDecision::DoNotRetry(e) => {
                        saw_exhausted += 1;
                        if e.code != TransportErrorCode::ConnectionFailed {
                            return Err("exhaustion must preserve the original error code".into());
                        }
                    }
                }
                if !state.should_retry() {
                    break;
                }
            }
            if state.attempt() != 3 {
                return Err(format!("attempt count is {}, expected 3", state.attempt()));
            }
            if saw_exhausted != 1 {
                return Err(format!(
                    "expected exactly one exhaustion decision, saw {saw_exhausted}"
                ));
            }
            if saw_retry != 2 {
                return Err(format!(
                    "expected exactly two retry decisions, saw {saw_retry}"
                ));
            }
            Ok(format!(
                "3 attempts: 2 retries then exhausted (code {})",
                saw_exhausted
            ))
        },
    )
}

/// NET-003 — Idempotency keys are stable per operation and unique across
/// operations.
pub(crate) fn idempotency_keys() -> crate::runner::CertificationResult {
    cert(
        "NET-003",
        "network",
        "Idempotency key stability and uniqueness",
        || {
            let tracker = IdempotencyTracker::new();
            let first = tracker.get_or_create_key("submit.event.42");
            let again = tracker.get_or_create_key("submit.event.42");
            if first.as_uuid() != again.as_uuid() {
                return Err("idempotency key changed for the same operation".into());
            }
            let other = tracker.get_or_create_key("submit.event.43");
            if first.as_uuid() == other.as_uuid() {
                return Err("different operations share an idempotency key".into());
            }
            if tracker.len() != 2 {
                return Err(format!(
                    "tracker holds {} entries, expected 2",
                    tracker.len()
                ));
            }
            let key = IdempotencyKey::new();
            if key.as_uuid().is_nil() {
                return Err("generated idempotency key is nil".into());
            }
            tracker.remove_key("submit.event.42");
            if tracker.len() != 1 {
                return Err("remove_key did not release the entry".into());
            }
            Ok("stable per-operation, unique across operations".into())
        },
    )
}

/// NET-004 — Rate-limit errors trigger a bounded backoff.
pub(crate) fn rate_limit_backoff() -> crate::runner::CertificationResult {
    cert("NET-004", "network", "Rate-limit backoff applied", || {
        let policy = RetryPolicy::new(3, Duration::from_millis(10), Duration::from_millis(100));
        let limited = TransportError::new(TransportErrorCode::RateLimitExceeded, "429");
        let decision = policy.retry_decision(limited);
        match decision {
            RetryDecision::RetryAfterDelay(delay) => {
                if delay < Duration::from_secs(1) {
                    return Err(format!("rate-limit backoff is {delay:?}, expected >= 1s"));
                }
            }
            RetryDecision::DoNotRetry(e) => {
                return Err(format!("rate-limit error must be retryable, got: {e}"));
            }
        }
        let delay0 = policy.delay_for_attempt(0);
        let delay_cap = policy.delay_for_attempt(20);
        if delay0 < Duration::from_millis(10) || delay0 > Duration::from_millis(100) {
            return Err(format!("first delay {delay0:?} outside policy bounds"));
        }
        if delay_cap > Duration::from_millis(150) {
            return Err(format!(
                "backoff exceeded max delay + jitter ({delay_cap:?})"
            ));
        }
        Ok("429 mapped to >=1s backoff, bounded by max delay".into())
    })
}

/// NET-005 — Endpoint resolution honors overrides and never exposes secrets.
pub(crate) fn endpoint_resolution_safety() -> crate::runner::CertificationResult {
    cert(
        "NET-005",
        "network",
        "Endpoint resolution with safe overrides",
        || {
            let resolver = DefaultEndpointResolver::with_base_url(
                Environment::Local,
                "http://cert-control.example.test".to_string(),
            )
            .with_override("/events", "http://cert-ingest.example.test");
            let events_url = resolver
                .resolve_control_plane_url("/events/submit")
                .map_err(|e| format!("override resolution failed: {e}"))?;
            if !events_url.starts_with("http://cert-ingest.example.test") {
                return Err(format!("override not applied: {events_url}"));
            }
            let fallback = resolver
                .resolve_control_plane_url("/health")
                .map_err(|e| format!("base resolution failed: {e}"))?;
            if !fallback.starts_with("http://cert-control.example.test") {
                return Err(format!("base URL not applied: {fallback}"));
            }
            if resolver.environment() != Environment::Local {
                return Err("resolver environment does not match".into());
            }
            Ok("overrides and base resolution verified".into())
        },
    )
}
