use std::collections::HashMap;

use musterbox_config::{
    DiagnosticsConfig, Environment, EventConfig, GameConfig, MusterBoxConfig, SdkConfig,
    SessionConfig, TransportConfig, UnvalidatedConfig, ValidationMode, WebSocketConfig,
};
use musterbox_protocol::{EventEnvelope, EventKind, EventSource};
use musterbox_sdk::{PlayerContext, SdkStatus};

pub struct ConfigFixture {
    pub raw: MusterBoxConfig,
    pub validated: Option<musterbox_config::ValidatedConfig>,
}

pub struct EventFixture {
    pub event_type: String,
    pub payload: Vec<u8>,
    pub envelope: Option<serde_json::Value>,
}

pub struct SessionFixture {
    pub game_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in_ms: u64,
}

pub struct FixtureGenerator;

impl FixtureGenerator {
    pub fn generate_config() -> MusterBoxConfig {
        MusterBoxConfig {
            schema_version: 1,
            game: GameConfig {
                game_id: "fixture-test-game".into(),
                display_name: "Fixture Test".into(),
                environment: Environment::Sandbox,
            },
            sdk: SdkConfig {
                log_level: musterbox_config::LogLevel::Info,
                offline_buffering: true,
                event_queue_capacity: 256,
                shutdown_timeout_ms: 1000,
            },
            events: EventConfig {
                batch_size: 10,
                flush_interval_ms: 500,
                max_event_size_bytes: 65536,
            },
            websocket: WebSocketConfig {
                url_override: None,
                wallet_url_override: None,
                connect_timeout_ms: 5000,
                heartbeat_interval_ms: 30000,
                heartbeat_timeout_ms: 10000,
                max_missed_heartbeats: 3,
                reconnect_delay_ms: 1000,
                max_reconnect_attempts: 3,
                resume_lifetime_secs: 300,
            },
            session: SessionConfig {
                token_refresh_threshold_percent: 80,
                credential_store_type: "in_memory".into(),
            },
            auth: musterbox_config::AuthConfig::default(),
            transport: TransportConfig::default(),
            diagnostics: DiagnosticsConfig::default(),
        }
    }

    pub fn generate_validated_config() -> musterbox_sdk::ValidatedConfig {
        let raw = Self::generate_config();
        let unvalidated = UnvalidatedConfig::new(raw);
        unvalidated.validate(ValidationMode::Standard).unwrap()
    }

    pub fn generate_event(event_type: &str) -> EventFixture {
        let payload = serde_json::json!({
            "event_type": event_type,
            "timestamp_ms": 1700000000000u64,
            "data": {
                "key": "value",
                "count": 42,
            }
        });
        let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();

        let envelope = serde_json::json!({
            "protocol_version": "1.0",
            "message_id": uuid::Uuid::new_v4().to_string(),
            "event_kind": event_type,
            "source": "testkit",
            "event": payload,
        });

        EventFixture {
            event_type: event_type.to_string(),
            payload: payload_bytes,
            envelope: Some(envelope),
        }
    }

    pub fn generate_session(game_id: &str) -> SessionFixture {
        SessionFixture {
            game_id: game_id.to_string(),
            access_token: format!("fixture-access-{game_id}"),
            refresh_token: format!("fixture-refresh-{game_id}"),
            expires_in_ms: 3600000,
        }
    }

    pub fn generate_protocol_envelope(kind: &str, payload: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "protocol_version": "1.0",
            "message_id": uuid::Uuid::new_v4().to_string(),
            "kind": kind,
            "payload": payload,
            "timestamp_ms": 1700000000000u64,
        })
    }

    pub fn generate_player_context() -> PlayerContext {
        let mut metadata = HashMap::new();
        metadata.insert("platform".into(), "test".into());
        metadata.insert("engine".into(), "testkit".into());

        PlayerContext {
            player_id: Some("fixture-player-1".into()),
            display_name: Some("Fixture Player".into()),
            metadata,
        }
    }

    pub fn generate_large_payload(size_bytes: usize) -> Vec<u8> {
        let mut payload = Vec::with_capacity(size_bytes);
        let pattern = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        let pattern_len = pattern.len();
        payload.extend_from_slice(br#"{"data":""#);
        while payload.len() < size_bytes.saturating_sub(2) {
            let remaining = size_bytes.saturating_sub(payload.len() + 2);
            let take = remaining.min(pattern_len);
            payload.extend_from_slice(&pattern[..take]);
        }
        payload.extend_from_slice(b"\"}");
        payload.truncate(size_bytes);
        payload
    }

    pub fn generate_malformed_event() -> Vec<u8> {
        b"not-valid-json-at-all!!![[]]".to_vec()
    }

    pub fn generate_sdk_status() -> SdkStatus {
        SdkStatus {
            lifecycle: musterbox_sdk::SdkLifecycleState::Running,
            session_authenticated: true,
            queue_depth: 0,
            event_queue_depth: 0,
            uptime_ms: Some(12345),
            pipeline_status: "active".into(),
        }
    }

    pub fn generate_event_envelope(event_type: EventKind) -> EventEnvelope<serde_json::Value> {
        let message_id =
            musterbox_protocol::MessageId::new(uuid::Uuid::new_v4().to_string().as_str())
                .unwrap_or_else(|_| panic!("valid uuid"));
        EventEnvelope::new(
            message_id,
            event_type,
            EventSource::Testkit,
            serde_json::json!({"test": true}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_config_is_valid() {
        let config = FixtureGenerator::generate_config();
        assert_eq!(config.game.game_id, "fixture-test-game");
        assert_eq!(config.schema_version, 1);
    }

    #[test]
    fn generate_validated_config_passes_validation() {
        let validated = FixtureGenerator::generate_validated_config();
        assert_eq!(validated.inner().game.game_id, "fixture-test-game");
    }

    #[test]
    fn generate_event_returns_fixture() {
        let fixture = FixtureGenerator::generate_event("test.event");
        assert_eq!(fixture.event_type, "test.event");
        assert!(!fixture.payload.is_empty());
        assert!(fixture.envelope.is_some());
    }

    #[test]
    fn generate_session_returns_fixture() {
        let fixture = FixtureGenerator::generate_session("game-42");
        assert_eq!(fixture.game_id, "game-42");
        assert_eq!(fixture.access_token, "fixture-access-game-42");
        assert_eq!(fixture.expires_in_ms, 3600000);
    }

    #[test]
    fn generate_protocol_envelope_includes_kind() {
        let envelope = FixtureGenerator::generate_protocol_envelope(
            "sdk.initialize",
            serde_json::json!({"version": "1.0"}),
        );
        assert_eq!(envelope["kind"], "sdk.initialize");
        assert_eq!(envelope["payload"]["version"], "1.0");
        assert!(envelope["message_id"].is_string());
    }

    #[test]
    fn generate_player_context_has_defaults() {
        let ctx = FixtureGenerator::generate_player_context();
        assert_eq!(ctx.player_id.as_deref(), Some("fixture-player-1"));
        assert!(ctx.metadata.contains_key("platform"));
    }

    #[test]
    fn generate_large_payload_respects_size() {
        let payload = FixtureGenerator::generate_large_payload(1024);
        assert_eq!(payload.len(), 1024);
    }

    #[test]
    fn generate_large_payload_small_size() {
        let payload = FixtureGenerator::generate_large_payload(10);
        assert_eq!(payload.len(), 10);
    }

    #[test]
    fn generate_malformed_event_is_not_valid_json() {
        let data = FixtureGenerator::generate_malformed_event();
        let parsed: Result<serde_json::Value, _> = serde_json::from_slice(&data);
        assert!(parsed.is_err());
    }

    #[test]
    fn generate_sdk_status_has_running_state() {
        let status = FixtureGenerator::generate_sdk_status();
        assert!(matches!(
            status.lifecycle,
            musterbox_sdk::SdkLifecycleState::Running
        ));
        assert!(status.session_authenticated);
    }

    #[test]
    fn generate_event_envelope_uses_testkit_source() {
        use musterbox_protocol::EventSource;
        let envelope = FixtureGenerator::generate_event_envelope(EventKind::SdkInitialized);
        assert_eq!(envelope.metadata.source, EventSource::Testkit);
    }

    #[test]
    fn generate_config_contains_all_sections() {
        let config = FixtureGenerator::generate_config();
        assert!(config.sdk.event_queue_capacity > 0);
        assert!(config.transport.request_timeout_ms > 0);
        assert!(config.events.batch_size > 0);
        assert!(config.websocket.connect_timeout_ms > 0);
        assert!(config.session.token_refresh_threshold_percent > 0);
    }

    #[test]
    fn generate_event_payload_is_valid_json() {
        let fixture = FixtureGenerator::generate_event("score.update");
        let parsed: Result<serde_json::Value, _> = serde_json::from_slice(&fixture.payload);
        assert!(parsed.is_ok());
        let value = parsed.unwrap();
        assert_eq!(value["event_type"], "score.update");
    }

    #[test]
    fn config_fixture_struct() {
        let fixture = ConfigFixture {
            raw: FixtureGenerator::generate_config(),
            validated: None,
        };
        assert_eq!(fixture.raw.game.game_id, "fixture-test-game");
    }

    #[test]
    fn session_fixture_struct() {
        let fixture = FixtureGenerator::generate_session("test");
        assert_eq!(fixture.game_id, "test");
    }
}
