#![forbid(unsafe_code)]
#![allow(
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::use_self,
    clippy::map_unwrap_or,
    clippy::uninlined_format_args,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::derivable_impls,
    clippy::redundant_closure_for_method_calls,
    clippy::match_same_arms,
    clippy::similar_names,
    clippy::option_if_let_else,
    clippy::assigning_clones,
    clippy::map_clone,
    clippy::unnecessary_wraps,
    clippy::doc_markdown,
    clippy::let_unit_value,
    clippy::redundant_clone,
    clippy::return_self_not_must_use,
    clippy::derive_partial_eq_without_eq
)]

pub mod bundle;
pub mod doctor;
pub mod health;
pub mod logging;
pub mod metrics;
pub mod redaction;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsConfig {
    pub enabled: bool,
    pub log_level: LogLevel,
    pub metrics_enabled: bool,
    pub health_check_interval_secs: u64,
    pub bundle_output_dir: Option<String>,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            log_level: LogLevel::Info,
            metrics_enabled: true,
            health_check_interval_secs: 30,
            bundle_output_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Trace,
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LogLevel::Trace => write!(f, "trace"),
            LogLevel::Debug => write!(f, "debug"),
            LogLevel::Info => write!(f, "info"),
            LogLevel::Warn => write!(f, "warn"),
            LogLevel::Error => write!(f, "error"),
        }
    }
}
