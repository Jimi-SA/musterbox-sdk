//! Configuration normalization into canonical form.

use crate::MusterBoxConfig;

/// Normalize configuration into canonical form.
///
/// This trims whitespace from string fields, resolves defaults,
/// and produces a deterministic representation.
#[must_use]
pub fn normalize_config(config: &MusterBoxConfig) -> MusterBoxConfig {
    let mut normalized = config.clone();

    // Trim game_id and display_name
    normalized.game.game_id = normalized.game.game_id.trim().to_string();
    normalized.game.display_name = normalized.game.display_name.trim().to_string();

    // Ensure schema_version is current
    normalized.schema_version = crate::ConfigSchemaVersion::CURRENT.0;

    normalized
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Environment, GameConfig, LogLevel};

    fn raw_config() -> MusterBoxConfig {
        MusterBoxConfig {
            session: crate::SessionConfig::default(),
            auth: crate::AuthConfig::default(),
            websocket: crate::WebSocketConfig::default(),
            schema_version: 1,
            game: GameConfig {
                game_id: "  test-game  ".into(),
                display_name: "  Test Game  ".into(),
                environment: Environment::Sandbox,
            },
            sdk: crate::SdkConfig::default(),
            transport: crate::TransportConfig::default(),
            events: crate::EventConfig::default(),
            diagnostics: crate::DiagnosticsConfig::default(),
        }
    }

    #[test]
    fn normalization_trims_whitespace() {
        let config = raw_config();
        let normalized = normalize_config(&config);
        assert_eq!(normalized.game.game_id, "test-game");
        assert_eq!(normalized.game.display_name, "Test Game");
    }

    #[test]
    fn normalization_is_idempotent() {
        let config = raw_config();
        let n1 = normalize_config(&config);
        let n2 = normalize_config(&n1);
        assert_eq!(n1.game.game_id, n2.game.game_id);
        assert_eq!(n1.game.display_name, n2.game.display_name);
    }

    #[test]
    fn normalization_preserves_non_string_fields() {
        let config = raw_config();
        let normalized = normalize_config(&config);
        assert_eq!(normalized.sdk.log_level, LogLevel::Info);
        assert_eq!(normalized.game.environment, Environment::Sandbox);
    }
}
