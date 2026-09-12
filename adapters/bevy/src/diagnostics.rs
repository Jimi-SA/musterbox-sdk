//! Diagnostics resource — a snapshot of SDK health and environment integrity.
//!
//! Every field is projected from the certified core: `SdkStatus`,
//! `SessionStatus`, and `security::check_environment_integrity()`. The adapter
//! implements no integrity probing of its own (ADR-092).

use bevy_ecs_macros::Resource;

use musterbox_sdk::{EnvironmentCheckResult, SDK_VERSION};

use crate::resources::{MusterBoxState, MusterBoxStateValue};

/// Diagnostics snapshot for tooling and game-side health UIs.
///
/// `environment` holds the core's `check_environment_integrity()` result. The
/// probe is core-owned and expensive enough to cache: it runs once at startup
/// and afterwards only when [`Self::refresh_environment`] is called explicitly.
#[derive(Resource, Debug, Clone)]
pub struct MusterBoxDiagnostics {
    /// SDK core version (`CARGO_PKG_VERSION` of `musterbox-sdk`).
    pub sdk_version: &'static str,
    /// Adapter lifecycle state (projection of the core lifecycle).
    pub lifecycle: MusterBoxStateValue,
    /// Whether the core session is authenticated.
    pub session_authenticated: bool,
    /// Whether the core holds a valid bearer token.
    pub has_valid_token: bool,
    /// Cached environment integrity result from the core.
    pub environment: Option<EnvironmentCheckResult>,
    /// Core pipeline status string.
    pub pipeline_status: String,
    /// Core command queue depth.
    pub queue_depth: usize,
    /// Core event queue depth.
    pub event_queue_depth: usize,
    /// Core uptime in milliseconds.
    pub uptime_ms: Option<u64>,
}

impl Default for MusterBoxDiagnostics {
    fn default() -> Self {
        Self {
            sdk_version: SDK_VERSION,
            lifecycle: MusterBoxStateValue::Uninitialized,
            session_authenticated: false,
            has_valid_token: false,
            environment: None,
            pipeline_status: String::new(),
            queue_depth: 0,
            event_queue_depth: 0,
            uptime_ms: None,
        }
    }
}

impl MusterBoxDiagnostics {
    /// Refresh all non-environment fields from the core's status and session.
    pub fn refresh(
        &mut self,
        status: &musterbox_sdk::SdkStatus,
        session: &musterbox_sdk::SessionStatus,
    ) {
        self.lifecycle = MusterBoxState::from_sdk_status(status).0;
        self.session_authenticated = status.session_authenticated;
        self.has_valid_token = session.has_valid_token;
        self.pipeline_status = status.pipeline_status.clone();
        self.queue_depth = status.queue_depth;
        self.event_queue_depth = status.event_queue_depth;
        self.uptime_ms = status.uptime_ms;
    }

    /// Run the core's environment-integrity check and cache the result.
    /// Core-owned probing; the adapter only stores what the core returns.
    pub fn refresh_environment(&mut self) {
        self.environment = Some(musterbox_sdk::check_environment_integrity());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::{SdkLifecycleState, SdkStatus, SessionStatus};

    fn status() -> SdkStatus {
        SdkStatus {
            lifecycle: SdkLifecycleState::Running,
            session_authenticated: true,
            queue_depth: 3,
            event_queue_depth: 7,
            uptime_ms: Some(99),
            pipeline_status: "draining".into(),
        }
    }

    fn session() -> SessionStatus {
        SessionStatus {
            authenticated: true,
            has_valid_token: true,
            game_id: "my-game".into(),
            session_id: "sess-1".into(),
        }
    }

    #[test]
    fn default_reflects_sdk_version() {
        let diagnostics = MusterBoxDiagnostics::default();
        assert_eq!(diagnostics.sdk_version, SDK_VERSION);
        assert_eq!(diagnostics.lifecycle, MusterBoxStateValue::Uninitialized);
        assert!(diagnostics.environment.is_none());
    }

    #[test]
    fn refresh_projects_core_state() {
        let mut diagnostics = MusterBoxDiagnostics::default();
        diagnostics.refresh(&status(), &session());
        assert_eq!(diagnostics.lifecycle, MusterBoxStateValue::Running);
        assert!(diagnostics.session_authenticated);
        assert!(diagnostics.has_valid_token);
        assert_eq!(diagnostics.pipeline_status, "draining");
        assert_eq!(diagnostics.queue_depth, 3);
        assert_eq!(diagnostics.uptime_ms, Some(99));
    }

    #[test]
    fn refresh_environment_caches_core_result() {
        let mut diagnostics = MusterBoxDiagnostics::default();
        diagnostics.refresh_environment();
        let result = diagnostics.environment.expect("probe must be cached");
        assert!(
            result.safe || !result.risks.is_empty(),
            "core check must report a level: {}",
            result.level
        );
    }
}
