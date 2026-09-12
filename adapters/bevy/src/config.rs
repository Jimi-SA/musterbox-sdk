//! Configuration seam — delegates validation to the certified config crate.

use bevy_ecs_macros::Resource;
use musterbox_config::{UnvalidatedConfig, ValidatedConfig, ValidationMode};

use crate::error::MusterBoxAdapterError;

/// The validated configuration resource consumed by the startup system.
///
/// Created by [`MusterBoxPlugin`](crate::MusterBoxPlugin) at app build time via
/// the certified `musterbox-config` crate. The adapter performs no config
/// parsing or validation of its own.
#[derive(Resource, Debug, Clone)]
pub struct MusterBoxConfigResource(pub ValidatedConfig);

/// Validate an unvalidated configuration using the certified config crate.
///
/// # Errors
///
/// Returns [`MusterBoxAdapterError::InvalidConfig`] when validation fails.
pub fn validate_config(
    config: UnvalidatedConfig,
    mode: ValidationMode,
) -> Result<ValidatedConfig, MusterBoxAdapterError> {
    config
        .validate(mode)
        .map_err(|result| MusterBoxAdapterError::InvalidConfig {
            message: result
                .errors()
                .into_iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_accepts_well_formed_config() {
        let raw = musterbox_config::MusterBoxConfig::from_json_str(
            r#"{"schema_version":1,"game":{"game_id":"g","display_name":"G","environment":"sandbox"}}"#,
        )
        .expect("json parses");
        assert!(validate_config(UnvalidatedConfig::new(raw), ValidationMode::Standard).is_ok());
    }

    #[test]
    fn validate_rejects_empty_game_id() {
        let raw = musterbox_config::MusterBoxConfig::from_json_str(
            r#"{"schema_version":1,"game":{"game_id":"","display_name":"G","environment":"sandbox"}}"#,
        )
        .expect("json parses");
        let error =
            validate_config(UnvalidatedConfig::new(raw), ValidationMode::Standard).unwrap_err();
        assert!(error.to_string().contains("game_id"));
    }
}
