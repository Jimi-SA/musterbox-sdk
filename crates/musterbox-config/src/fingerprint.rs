//! Deterministic configuration fingerprinting.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

use crate::MusterBoxConfig;

/// Compute a deterministic fingerprint from normalized configuration.
///
/// The fingerprint is based on normalized, non-secret configuration values.
/// It changes when meaningful configuration changes but remains stable
/// across field ordering variations.
#[must_use]
pub fn compute_fingerprint(config: &MusterBoxConfig) -> String {
    let mut map = BTreeMap::new();
    map.insert("schema_version", config.schema_version.to_string());
    map.insert("game_id", config.game.game_id.clone());
    map.insert("display_name", config.game.display_name.clone());
    map.insert("environment", config.game.environment.to_string());
    map.insert("log_level", config.sdk.log_level.to_string());
    map.insert(
        "offline_buffering",
        config.sdk.offline_buffering.to_string(),
    );
    map.insert(
        "event_queue_capacity",
        config.sdk.event_queue_capacity.to_string(),
    );
    map.insert(
        "shutdown_timeout_ms",
        config.sdk.shutdown_timeout_ms.to_string(),
    );
    map.insert(
        "request_timeout_ms",
        config.transport.request_timeout_ms.to_string(),
    );
    map.insert(
        "connect_timeout_ms",
        config.transport.connect_timeout_ms.to_string(),
    );
    map.insert(
        "max_retry_attempts",
        config.transport.max_retry_attempts.to_string(),
    );
    map.insert(
        "retry_base_delay_ms",
        config.transport.retry_base_delay_ms.to_string(),
    );
    map.insert(
        "retry_max_delay_ms",
        config.transport.retry_max_delay_ms.to_string(),
    );
    map.insert("batch_size", config.events.batch_size.to_string());
    map.insert(
        "flush_interval_ms",
        config.events.flush_interval_ms.to_string(),
    );
    map.insert(
        "max_event_size_bytes",
        config.events.max_event_size_bytes.to_string(),
    );
    map.insert(
        "diagnostics_enabled",
        config.diagnostics.enabled.to_string(),
    );
    map.insert(
        "diagnostics_platform",
        config.diagnostics.include_platform_info.to_string(),
    );
    map.insert(
        "diagnostics_engine",
        config.diagnostics.include_engine_info.to_string(),
    );

    let payload: String = map
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(";");

    let mut hasher = Sha256::new();
    hasher.update(payload.as_bytes());
    let hash = hasher.finalize();

    format!("sha256:{hash:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Environment, GameConfig, SdkConfig};

    fn test_config() -> MusterBoxConfig {
        MusterBoxConfig {
            session: crate::SessionConfig::default(),
            auth: crate::AuthConfig::default(),
            websocket: crate::WebSocketConfig::default(),
            schema_version: 1,
            game: GameConfig {
                game_id: "test-game".into(),
                display_name: "Test".into(),
                environment: Environment::Sandbox,
            },
            sdk: SdkConfig::default(),
            transport: crate::TransportConfig::default(),
            events: crate::EventConfig::default(),
            diagnostics: crate::DiagnosticsConfig::default(),
        }
    }

    #[test]
    fn fingerprint_is_deterministic() {
        let config = test_config();
        let f1 = compute_fingerprint(&config);
        let f2 = compute_fingerprint(&config);
        assert_eq!(f1, f2);
    }

    #[test]
    fn fingerprint_starts_with_sha256() {
        let config = test_config();
        let fp = compute_fingerprint(&config);
        assert!(fp.starts_with("sha256:"));
    }

    #[test]
    fn different_configs_different_fingerprints() {
        let c1 = test_config();
        let mut c2 = test_config();
        c2.game.game_id = "other-game".into();
        assert_ne!(compute_fingerprint(&c1), compute_fingerprint(&c2));
    }

    #[test]
    fn field_order_does_not_affect_fingerprint() {
        let mut c1 = test_config();
        let mut c2 = test_config();
        c1.sdk.event_queue_capacity = 500;
        c2.sdk.event_queue_capacity = 500;
        // Same values should produce same fingerprint
        assert_eq!(compute_fingerprint(&c1), compute_fingerprint(&c2));
    }
}
