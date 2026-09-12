//! Configuration error types and stable error codes.
//!
//! Error codes follow the pattern `MBX-CONFIG-NNN` and remain stable
//! once published.

use std::fmt;

/// Stable configuration error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigErrorCode {
    /// File not found.
    FileNotFound,
    /// Unreadable file.
    UnreadableFile,
    /// Invalid TOML syntax.
    InvalidToml,
    /// Invalid JSON syntax.
    InvalidJson,
    /// Unsupported schema version.
    UnsupportedSchemaVersion,
    /// Missing game section.
    MissingGameSection,
    /// Invalid game identifier.
    InvalidGameIdentifier,
    /// Invalid environment value.
    InvalidEnvironment,
    /// Invalid timeout value.
    InvalidTimeout,
    /// Invalid queue capacity.
    InvalidQueueCapacity,
    /// Invalid batch size.
    InvalidBatchSize,
    /// Invalid retry policy.
    InvalidRetryPolicy,
    /// Invalid event size limit.
    InvalidEventSize,
    /// Unknown field detected.
    UnknownField,
    /// Contradictory settings.
    ContradictorySettings,
    /// Suspicious secret material detected.
    SuspiciousSecret,
    /// Deprecated field used.
    DeprecatedField,
    /// Unsafe production configuration.
    UnsafeProductionConfig,
    /// Invalid authentication API base URL.
    InvalidAuthBaseUrl,
}

impl ConfigErrorCode {
    /// Return the stable code string (e.g., `MBX-CONFIG-001`).
    #[must_use]
    pub const fn code_str(&self) -> &'static str {
        match self {
            Self::FileNotFound => "MBX-CONFIG-001",
            Self::UnreadableFile => "MBX-CONFIG-002",
            Self::InvalidToml => "MBX-CONFIG-003",
            Self::InvalidJson => "MBX-CONFIG-004",
            Self::UnsupportedSchemaVersion => "MBX-CONFIG-005",
            Self::MissingGameSection => "MBX-CONFIG-006",
            Self::InvalidGameIdentifier => "MBX-CONFIG-007",
            Self::InvalidEnvironment => "MBX-CONFIG-008",
            Self::InvalidTimeout => "MBX-CONFIG-009",
            Self::InvalidQueueCapacity => "MBX-CONFIG-010",
            Self::InvalidBatchSize => "MBX-CONFIG-011",
            Self::InvalidRetryPolicy => "MBX-CONFIG-012",
            Self::InvalidEventSize => "MBX-CONFIG-013",
            Self::UnknownField => "MBX-CONFIG-014",
            Self::ContradictorySettings => "MBX-CONFIG-015",
            Self::SuspiciousSecret => "MBX-CONFIG-016",
            Self::DeprecatedField => "MBX-CONFIG-017",
            Self::UnsafeProductionConfig => "MBX-CONFIG-018",
            Self::InvalidAuthBaseUrl => "MBX-CONFIG-019",
        }
    }

    /// Human-readable description.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        match self {
            Self::FileNotFound => "configuration file not found",
            Self::UnreadableFile => "configuration file is not readable",
            Self::InvalidToml => "invalid TOML syntax",
            Self::InvalidJson => "invalid JSON syntax",
            Self::UnsupportedSchemaVersion => "unsupported schema version",
            Self::MissingGameSection => "missing [game] section",
            Self::InvalidGameIdentifier => "invalid game identifier",
            Self::InvalidEnvironment => "invalid environment value",
            Self::InvalidTimeout => "invalid timeout value",
            Self::InvalidQueueCapacity => "invalid queue capacity",
            Self::InvalidBatchSize => "invalid batch size",
            Self::InvalidRetryPolicy => "invalid retry policy",
            Self::InvalidEventSize => "invalid event size limit",
            Self::UnknownField => "unknown configuration field",
            Self::ContradictorySettings => "contradictory configuration settings",
            Self::SuspiciousSecret => "suspicious secret material detected",
            Self::DeprecatedField => "deprecated configuration field",
            Self::UnsafeProductionConfig => "unsafe production configuration",
            Self::InvalidAuthBaseUrl => "invalid authentication API base URL",
        }
    }
}

impl fmt::Display for ConfigErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code_str())
    }
}

/// Severity of a configuration diagnostic message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

impl fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error => write!(f, "error"),
            Self::Warning => write!(f, "warning"),
            Self::Info => write!(f, "info"),
        }
    }
}

/// A single diagnostic message from validation or parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: ConfigErrorCode,
    pub path: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub suggestion: Option<String>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} — {} ({})",
            self.code, self.path, self.message, self.severity
        )?;
        if let Some(ref s) = self.suggestion {
            write!(f, "\n  Suggestion: {s}")?;
        }
        Ok(())
    }
}

/// Errors that occur during configuration loading.
#[derive(Debug)]
pub enum ConfigLoadError {
    /// File I/O error.
    Io(std::io::Error),
    /// Parsing error with optional diagnostics.
    Parse {
        message: String,
        diagnostics: Vec<Diagnostic>,
    },
}

impl fmt::Display for ConfigLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Parse {
                message,
                diagnostics,
            } => {
                write!(f, "Parse error: {message}")?;
                for d in diagnostics {
                    write!(f, "\n  {d}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ConfigLoadError {}

impl From<std::io::Error> for ConfigLoadError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_unique() {
        let codes = [
            ConfigErrorCode::FileNotFound,
            ConfigErrorCode::UnreadableFile,
            ConfigErrorCode::InvalidToml,
            ConfigErrorCode::InvalidJson,
            ConfigErrorCode::UnsupportedSchemaVersion,
            ConfigErrorCode::MissingGameSection,
            ConfigErrorCode::InvalidGameIdentifier,
            ConfigErrorCode::InvalidEnvironment,
            ConfigErrorCode::InvalidTimeout,
            ConfigErrorCode::InvalidQueueCapacity,
            ConfigErrorCode::InvalidBatchSize,
            ConfigErrorCode::InvalidRetryPolicy,
            ConfigErrorCode::InvalidEventSize,
            ConfigErrorCode::UnknownField,
            ConfigErrorCode::ContradictorySettings,
            ConfigErrorCode::SuspiciousSecret,
            ConfigErrorCode::DeprecatedField,
            ConfigErrorCode::UnsafeProductionConfig,
            ConfigErrorCode::InvalidAuthBaseUrl,
        ];
        let strings: Vec<&str> = codes.iter().map(ConfigErrorCode::code_str).collect();
        let unique: std::collections::HashSet<&str> = strings.iter().copied().collect();
        assert_eq!(strings.len(), unique.len());
    }

    #[test]
    fn error_codes_have_prefix() {
        let code = ConfigErrorCode::FileNotFound;
        assert!(code.code_str().starts_with("MBX-CONFIG-"));
    }

    #[test]
    fn all_codes_have_descriptions() {
        let codes = [
            ConfigErrorCode::FileNotFound,
            ConfigErrorCode::UnreadableFile,
            ConfigErrorCode::InvalidToml,
            ConfigErrorCode::InvalidJson,
            ConfigErrorCode::UnsupportedSchemaVersion,
            ConfigErrorCode::MissingGameSection,
            ConfigErrorCode::InvalidGameIdentifier,
            ConfigErrorCode::InvalidEnvironment,
            ConfigErrorCode::InvalidTimeout,
            ConfigErrorCode::InvalidQueueCapacity,
            ConfigErrorCode::InvalidBatchSize,
            ConfigErrorCode::InvalidRetryPolicy,
            ConfigErrorCode::InvalidEventSize,
            ConfigErrorCode::UnknownField,
            ConfigErrorCode::ContradictorySettings,
            ConfigErrorCode::SuspiciousSecret,
            ConfigErrorCode::DeprecatedField,
            ConfigErrorCode::UnsafeProductionConfig,
            ConfigErrorCode::InvalidAuthBaseUrl,
        ];
        for code in &codes {
            assert!(!code.description().is_empty());
        }
    }
}
