//! TOML and JSON configuration parsing.

use crate::MusterBoxConfig;
use crate::error::{ConfigErrorCode, ConfigLoadError, Diagnostic, DiagnosticSeverity};

/// Parse configuration from TOML.
///
/// # Errors
///
/// Returns [`ConfigLoadError`] on parse failure.
pub fn parse_toml(contents: &str) -> Result<MusterBoxConfig, ConfigLoadError> {
    match toml::from_str::<MusterBoxConfig>(contents) {
        Ok(config) => Ok(config),
        Err(e) => Err(ConfigLoadError::Parse {
            message: e.message().to_string(),
            diagnostics: vec![Diagnostic {
                code: ConfigErrorCode::InvalidToml,
                path: "root".into(),
                severity: DiagnosticSeverity::Error,
                message: e.message().to_string(),
                suggestion: None,
            }],
        }),
    }
}

/// Parse configuration from JSON.
///
/// # Errors
///
/// Returns [`ConfigLoadError`] on parse failure.
pub fn parse_json(contents: &str) -> Result<MusterBoxConfig, ConfigLoadError> {
    match serde_json::from_str::<MusterBoxConfig>(contents) {
        Ok(config) => Ok(config),
        Err(e) => Err(ConfigLoadError::Parse {
            message: e.to_string(),
            diagnostics: vec![Diagnostic {
                code: ConfigErrorCode::InvalidJson,
                path: "root".into(),
                severity: DiagnosticSeverity::Error,
                message: e.to_string(),
                suggestion: None,
            }],
        }),
    }
}

/// Load configuration from a file path.
///
/// # Errors
///
/// Returns [`ConfigLoadError`] on I/O or parse failure.
pub fn load_from_path(path: &std::path::Path) -> Result<MusterBoxConfig, ConfigLoadError> {
    let contents = std::fs::read_to_string(path)?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("toml");
    match ext {
        "json" => parse_json(&contents),
        _ => parse_toml(&contents),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::expect_used)]
    fn parse_minimal_toml() {
        let toml = r#"
schema_version = 1

[game]
game_id = "test-game"
"#;
        let config = parse_toml(toml).expect("should parse");
        assert_eq!(config.schema_version, 1);
        assert_eq!(config.game.game_id, "test-game");
    }

    #[test]
    fn parse_invalid_toml() {
        let toml = "this is not [valid toml";
        let result = parse_toml(toml);
        assert!(result.is_err());
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn parse_minimal_json() {
        let json = r#"{"schema_version": 1, "game": {"game_id": "test"}}"#;
        let config = parse_json(json).expect("should parse");
        assert_eq!(config.game.game_id, "test");
    }

    #[test]
    fn parse_invalid_json() {
        let json = "{invalid json}";
        let result = parse_json(json);
        assert!(result.is_err());
    }
}
