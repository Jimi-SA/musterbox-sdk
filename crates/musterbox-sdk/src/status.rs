use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShutdownMode {
    Graceful,
    Immediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SdkLifecycleState {
    Uninitialized,
    Starting,
    Running,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdkStatus {
    pub lifecycle: SdkLifecycleState,
    pub session_authenticated: bool,
    pub queue_depth: usize,
    pub event_queue_depth: usize,
    pub uptime_ms: Option<u64>,
    pub pipeline_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionStatus {
    pub authenticated: bool,
    pub has_valid_token: bool,
    pub game_id: String,
    /// SDK-owned session identifier. Empty until a session has been
    /// established via [`crate::MusterBoxSdk::authenticate`]. The SDK is the
    /// sole owner of session state; consumers (e.g. the FFI boundary) must
    /// read it from here rather than fabricate one.
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerContext {
    pub player_id: Option<String>,
    pub display_name: Option<String>,
    pub metadata: std::collections::HashMap<String, String>,
}

impl PlayerContext {
    pub fn new() -> Self {
        Self {
            player_id: None,
            display_name: None,
            metadata: std::collections::HashMap::new(),
        }
    }
}

impl Default for PlayerContext {
    fn default() -> Self {
        Self::new()
    }
}

impl From<&musterbox_runtime::RuntimeState> for SdkLifecycleState {
    fn from(s: &musterbox_runtime::RuntimeState) -> Self {
        match s {
            musterbox_runtime::RuntimeState::Uninitialized => Self::Uninitialized,
            musterbox_runtime::RuntimeState::Starting => Self::Starting,
            musterbox_runtime::RuntimeState::Running => Self::Running,
            musterbox_runtime::RuntimeState::Degraded => Self::Degraded,
            musterbox_runtime::RuntimeState::Stopping => Self::Stopping,
            musterbox_runtime::RuntimeState::Stopped => Self::Stopped,
            musterbox_runtime::RuntimeState::Failed => Self::Failed,
        }
    }
}
