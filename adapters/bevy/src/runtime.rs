//! Adapter runtime status — a read-only snapshot of the adapter's per-frame
//! runtime projected next to the core's own status.

use bevy_ecs_macros::Resource;

use musterbox_runtime::TickBudget;
use musterbox_sdk::ShutdownMode;

use crate::plugin::MusterBoxPluginOptions;
use crate::resources::{MusterBoxState, MusterBoxStateValue};

/// Snapshot of the adapter runtime: the plugin's own options projected next to
/// the core's status fields. The core is the single source of truth for every
/// status value; this resource only mirrors it (ADR-092).
///
/// Refreshed every frame by [`crate::systems::musterbox_mirror_state`].
#[derive(Resource, Debug, Clone)]
pub struct MusterBoxRuntimeStatus {
    /// Adapter lifecycle state (projection of the core lifecycle).
    pub lifecycle: MusterBoxStateValue,
    /// Configured per-frame SDK event cap.
    pub max_events_per_frame: usize,
    /// Configured manual-mode tick budget.
    pub tick_budget: TickBudget,
    /// Configured shutdown mode.
    pub shutdown_mode: ShutdownMode,
    /// Core pipeline status string.
    pub pipeline_status: String,
    /// Core command queue depth.
    pub queue_depth: usize,
    /// Core event queue depth.
    pub event_queue_depth: usize,
    /// Core uptime in milliseconds.
    pub uptime_ms: Option<u64>,
}

impl Default for MusterBoxRuntimeStatus {
    fn default() -> Self {
        Self {
            lifecycle: MusterBoxStateValue::Uninitialized,
            max_events_per_frame: 128,
            tick_budget: TickBudget::default(),
            shutdown_mode: ShutdownMode::Graceful,
            pipeline_status: String::new(),
            queue_depth: 0,
            event_queue_depth: 0,
            uptime_ms: None,
        }
    }
}

impl MusterBoxRuntimeStatus {
    /// Refresh from the configured options and the core's status. The adapter's
    /// own options are copied from the plugin; core fields are projected
    /// verbatim.
    pub fn refresh(&mut self, status: &musterbox_sdk::SdkStatus, options: &MusterBoxPluginOptions) {
        self.lifecycle = MusterBoxState::from_sdk_status(status).0;
        self.max_events_per_frame = options.max_events_per_frame;
        self.tick_budget = options.tick_budget.clone();
        self.shutdown_mode = options.shutdown_mode;
        self.pipeline_status = status.pipeline_status.clone();
        self.queue_depth = status.queue_depth;
        self.event_queue_depth = status.event_queue_depth;
        self.uptime_ms = status.uptime_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_sdk::{SdkLifecycleState, SdkStatus};

    fn sdk_status() -> SdkStatus {
        SdkStatus {
            lifecycle: SdkLifecycleState::Running,
            session_authenticated: true,
            queue_depth: 2,
            event_queue_depth: 5,
            uptime_ms: Some(1234),
            pipeline_status: "processing".into(),
        }
    }

    #[test]
    fn default_reflects_plugin_defaults() {
        let status = MusterBoxRuntimeStatus::default();
        assert_eq!(status.lifecycle, MusterBoxStateValue::Uninitialized);
        assert_eq!(status.max_events_per_frame, 128);
    }

    #[test]
    fn refresh_projects_core_status_and_options() {
        let options = MusterBoxPluginOptions {
            max_events_per_frame: 64,
            shutdown_mode: ShutdownMode::Immediate,
            ..MusterBoxPluginOptions::default()
        };
        let mut status = MusterBoxRuntimeStatus::default();
        status.refresh(&sdk_status(), &options);

        assert_eq!(status.lifecycle, MusterBoxStateValue::Running);
        assert_eq!(status.max_events_per_frame, 64);
        assert_eq!(status.shutdown_mode, ShutdownMode::Immediate);
        assert_eq!(status.pipeline_status, "processing");
        assert_eq!(status.queue_depth, 2);
        assert_eq!(status.event_queue_depth, 5);
        assert_eq!(status.uptime_ms, Some(1234));
    }
}
