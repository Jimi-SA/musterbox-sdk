//! Centralized default values for all configuration fields.
//!
//! All defaults are defined here once and used across parsing, CLI output,
//! documentation, and tests.

use crate::{Environment, LogLevel};

/// Default environment.
#[must_use]
pub const fn environment() -> Environment {
    Environment::Sandbox
}

/// Default log level.
#[must_use]
pub const fn log_level() -> LogLevel {
    LogLevel::Info
}

/// Default offline buffering enabled.
#[must_use]
pub const fn offline_buffering() -> bool {
    true
}

/// Default event queue capacity.
#[must_use]
pub const fn event_queue_capacity() -> u32 {
    1000
}

/// Default shutdown timeout in milliseconds.
#[must_use]
pub const fn shutdown_timeout_ms() -> u64 {
    5000
}

/// Default request timeout in milliseconds.
#[must_use]
pub const fn request_timeout_ms() -> u64 {
    10_000
}

/// Default connect timeout in milliseconds.
#[must_use]
pub const fn connect_timeout_ms() -> u64 {
    10_000
}

/// Default maximum retry attempts.
#[must_use]
pub const fn max_retry_attempts() -> u32 {
    5
}

/// Default retry base delay in milliseconds.
#[must_use]
pub const fn retry_base_delay_ms() -> u64 {
    500
}

/// Default retry max delay in milliseconds.
#[must_use]
pub const fn retry_max_delay_ms() -> u64 {
    30_000
}

/// Default batch size.
#[must_use]
pub const fn batch_size() -> u32 {
    25
}

/// Default flush interval in milliseconds.
#[must_use]
pub const fn flush_interval_ms() -> u64 {
    1000
}

/// Default max event size in bytes.
#[must_use]
pub const fn max_event_size_bytes() -> u32 {
    65_536
}

/// Default diagnostics enabled.
#[must_use]
pub const fn diagnostics_enabled() -> bool {
    true
}

/// Default diagnostics include platform info.
#[must_use]
pub const fn diagnostics_include_platform() -> bool {
    true
}

/// Default diagnostics include engine info.
#[must_use]
pub const fn diagnostics_include_engine() -> bool {
    true
}

// ── WebSocket Defaults ────────────────────────────────────────────

#[must_use]
pub const fn ws_connect_timeout_ms() -> u64 {
    10_000
}
#[must_use]
pub const fn ws_heartbeat_interval_ms() -> u64 {
    30_000
}
#[must_use]
pub const fn ws_heartbeat_timeout_ms() -> u64 {
    10_000
}
#[must_use]
pub const fn ws_max_missed_heartbeats() -> u32 {
    3
}
#[must_use]
pub const fn ws_reconnect_delay_ms() -> u64 {
    1_000
}
#[must_use]
pub const fn ws_max_reconnect_attempts() -> u32 {
    5
}
#[must_use]
pub const fn ws_resume_lifetime_secs() -> u64 {
    300
}

// ── Session Defaults ─────────────────────────────────────────────

#[must_use]
pub const fn token_refresh_threshold_percent() -> u8 {
    75
}
#[must_use]
pub fn credential_store_type() -> String {
    "in_memory".to_string()
}

// ── Authentication Defaults ──────────────────────────────────────

/// Whether login requests request a persistent (offline) refresh token.
#[must_use]
pub const fn auth_one_click() -> bool {
    false
}

/// Clock-skew grace applied when deriving token expiry from JWT `exp`
/// claims, in milliseconds.
#[must_use]
pub const fn auth_clock_skew_grace_ms() -> u64 {
    30_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_defaults_are_sensible() {
        assert!(offline_buffering());
        assert!(event_queue_capacity() > 0);
        assert!(shutdown_timeout_ms() > 0);
        assert!(request_timeout_ms() > 0);
        assert!(connect_timeout_ms() > 0);
        assert!(max_retry_attempts() > 0);
        assert!(retry_base_delay_ms() > 0);
        assert!(retry_max_delay_ms() > retry_base_delay_ms());
        assert!(batch_size() > 0);
        assert!(flush_interval_ms() > 0);
        assert!(max_event_size_bytes() > 0);
        assert!(diagnostics_enabled());
    }

    #[test]
    fn retry_policy_is_consistent() {
        assert!(retry_base_delay_ms() <= retry_max_delay_ms());
    }

    #[test]
    fn batch_size_fits_queue() {
        assert!(batch_size() <= event_queue_capacity());
    }

    #[test]
    fn ws_defaults_are_positive() {
        assert!(ws_connect_timeout_ms() > 0);
        assert!(ws_heartbeat_interval_ms() > 0);
        assert!(ws_heartbeat_timeout_ms() > 0);
        assert!(ws_max_missed_heartbeats() > 0);
        assert!(ws_reconnect_delay_ms() > 0);
        assert!(ws_max_reconnect_attempts() > 0);
        assert!(ws_resume_lifetime_secs() > 0);
    }

    #[test]
    fn session_defaults_are_valid() {
        let pct = token_refresh_threshold_percent();
        assert!(pct > 0 && pct < 100);
        assert!(!credential_store_type().is_empty());
    }

    #[test]
    fn auth_defaults_are_valid() {
        assert!(auth_clock_skew_grace_ms() > 0);
        assert!(!auth_one_click());
    }
}
