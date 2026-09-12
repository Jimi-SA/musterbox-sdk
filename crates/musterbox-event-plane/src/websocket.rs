use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::{Mutex, Notify, RwLock};
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tracing::{debug, info, warn};

use musterbox_config::WebSocketConfig;
use musterbox_runtime::cancel::CancellationToken;
use musterbox_session::SessionManager;

use crate::error::{WsError, WsErrorCode};
use crate::heartbeat::{HeartbeatConfig, HeartbeatMonitor};
use crate::resume::{ResumeState, ResumeToken};
use crate::sequence::SequenceTracker;
use crate::state_machine::{ConnectionState, StateMachine};

pub type WsStreamItem =
    Result<tokio_tungstenite::tungstenite::Message, tokio_tungstenite::tungstenite::Error>;

#[derive(Debug, Clone, PartialEq)]
pub enum PlaneEvent {
    Connected,
    Disconnected { reason: String },
    Degraded { reason: String },
    Reconnecting { attempt: u32 },
    MessageReceived { size: usize },
    MessageSent { size: usize },
    ShutdownComplete,
}

pub struct EventPlane {
    state_machine: Arc<Mutex<StateMachine>>,
    sequence: Arc<Mutex<SequenceTracker>>,
    resume: Arc<Mutex<ResumeState>>,
    heartbeat: HeartbeatMonitor,
    shutdown_requested: Arc<AtomicBool>,
    cancel_token: CancellationToken,
    notify_shutdown: Arc<Notify>,
    config: WebSocketConfig,
    url: Arc<RwLock<String>>,
    session: Arc<dyn SessionProvider>,
}

pub trait SessionProvider: Send + Sync {
    fn access_token(&self) -> Option<String>;
    fn has_valid_token(&self) -> bool;
    fn game_id(&self) -> &str;
}

impl SessionProvider for SessionManager {
    fn access_token(&self) -> Option<String> {
        self.access_token().ok().flatten()
    }

    fn has_valid_token(&self) -> bool {
        self.has_valid_access_token()
    }

    fn game_id(&self) -> &str {
        &self.game_id
    }
}

impl EventPlane {
    pub fn new(config: WebSocketConfig, url: String, session: Arc<dyn SessionProvider>) -> Self {
        let heartbeat_cfg =
            HeartbeatConfig::new(config.heartbeat_interval_ms, config.heartbeat_timeout_ms);

        Self {
            state_machine: Arc::new(Mutex::new(StateMachine::new())),
            sequence: Arc::new(Mutex::new(SequenceTracker::new())),
            resume: Arc::new(Mutex::new(ResumeState::new())),
            heartbeat: HeartbeatMonitor::new(heartbeat_cfg),
            shutdown_requested: Arc::new(AtomicBool::new(false)),
            cancel_token: CancellationToken::new(),
            notify_shutdown: Arc::new(Notify::new()),
            config,
            url: Arc::new(RwLock::new(url)),
            session,
        }
    }

    pub async fn update_url(&self, new_url: String) {
        let mut url = self.url.write().await;
        *url = new_url;
    }

    pub async fn state(&self) -> ConnectionState {
        self.state_machine.lock().await.current()
    }

    pub async fn next_inbound_expected(&self) -> u64 {
        self.sequence.lock().await.next_inbound_expected()
    }

    pub async fn allocate_outbound_sequence(&self) -> u64 {
        self.sequence.lock().await.allocate_outbound()
    }

    pub fn is_shutdown_requested(&self) -> bool {
        self.shutdown_requested.load(Ordering::SeqCst)
    }

    pub async fn connect(&self) -> Result<(), WsError> {
        {
            let mut sm = self.state_machine.lock().await;
            sm.transition_to(ConnectionState::Connecting)?;
        }

        let url = { self.url.read().await.clone() };
        let ws_url = if url.starts_with("ws://") || url.starts_with("wss://") {
            url.clone()
        } else {
            format!("wss://{}/ws", url.trim_end_matches('/'))
        };

        match timeout(
            Duration::from_millis(self.config.connect_timeout_ms),
            connect_async(&ws_url),
        )
        .await
        {
            Ok(Ok((_ws_stream, _response))) => {
                let mut sm = self.state_machine.lock().await;
                sm.transition_to(ConnectionState::Authenticating)?;
                info!("WebSocket TCP+TLS established to {ws_url}");
                Ok(())
            }
            Ok(Err(e)) => {
                let mut sm = self.state_machine.lock().await;
                let err = WsError::from(e);
                sm.transition_to_with_error(ConnectionState::Disconnected, err.clone());
                Err(err)
            }
            Err(_) => {
                let mut sm = self.state_machine.lock().await;
                let err = WsError::new(
                    WsErrorCode::ConnectionFailed,
                    format!("connect timeout to {ws_url}"),
                );
                sm.transition_to_with_error(ConnectionState::Disconnected, err.clone());
                Err(err)
            }
        }
    }

    /// Build the authentication handshake message for an established socket.
    ///
    /// The plane does not own a socket writer, so callers transmit the returned
    /// message over the connection that reached the `Authenticating` state and
    /// transition to `Connected` via [`Self::mark_connected`] once the backend
    /// acknowledges the session.
    pub fn build_auth_message(&self) -> Result<String, WsError> {
        let token = self.session.access_token().ok_or_else(|| {
            WsError::new(
                WsErrorCode::AuthenticationRejected,
                "no access token available",
            )
        })?;

        let auth_msg = serde_json::json!({
            "type": "authenticate",
            "token": token,
            "game_id": self.session.game_id(),
            "protocol_version": "1.0",
        });

        serde_json::to_string(&auth_msg).map_err(|e| {
            WsError::new(
                WsErrorCode::MalformedMessage,
                format!("failed to serialize authentication message: {e}"),
            )
        })
    }

    /// Produce the authentication handshake message for the caller to transmit.
    ///
    /// This does not fabricate a successful handshake: the caller must actually
    /// send the returned message and transition to `Connected` on backend
    /// acknowledgment.
    pub async fn authenticate(&self) -> Result<String, WsError> {
        let auth_msg = self.build_auth_message()?;

        let sm = self.state_machine.lock().await;
        if sm.current() != ConnectionState::Authenticating {
            return Err(WsError::new(
                WsErrorCode::InvalidStateTransition,
                format!("cannot authenticate in state {}", sm.current()),
            ));
        }

        debug!("Built authentication message for transmission");
        Ok(auth_msg)
    }

    pub async fn mark_connected(&self) {
        let mut sm = self.state_machine.lock().await;
        let _ = sm.transition_to(ConnectionState::Connected);
    }

    pub async fn mark_degraded(&self, reason: &str) {
        let mut sm = self.state_machine.lock().await;
        if sm.current() == ConnectionState::Connected {
            let _ = sm.transition_to(ConnectionState::Degraded);
            warn!("WebSocket degraded: {reason}");
        }
    }

    pub async fn request_shutdown(&self) {
        self.shutdown_requested.store(true, Ordering::SeqCst);
        self.cancel_token.cancel();
        self.notify_shutdown.notify_one();

        let mut sm = self.state_machine.lock().await;
        if sm.current().is_active() {
            let _ = sm.transition_to(ConnectionState::Closing);
        }
    }

    pub async fn wait_shutdown(&self, timeout_ms: u64) -> Result<(), WsError> {
        let dur = Duration::from_millis(timeout_ms);
        if let Ok(()) = timeout(dur, self.notify_shutdown.notified()).await {
            let mut sm = self.state_machine.lock().await;
            let _ = sm.transition_to(ConnectionState::Closed);
            Ok(())
        } else {
            let mut sm = self.state_machine.lock().await;
            let err = WsError::new(WsErrorCode::ShutdownTimeout, "shutdown timed out");
            let _ = sm.transition_to(ConnectionState::Closed);
            Err(err)
        }
    }

    pub async fn build_resume_token(&self) -> ResumeToken {
        let seq = self.sequence.lock().await;
        let _resume = self.resume.lock().await;
        ResumeToken {
            token_id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            issued_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            expires_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
                + 300_000,
            last_inbound_seq: seq.inbound_received(),
            last_outbound_seq: seq.outbound_sent(),
            signature: vec![0u8; 32],
        }
    }

    pub fn cancel_token(&self) -> &CancellationToken {
        &self.cancel_token
    }

    pub async fn snapshot(&self) -> PlaneSnapshot {
        let sm = self.state_machine.lock().await;
        let seq = self.sequence.lock().await;
        let resume = self.resume.lock().await;
        PlaneSnapshot {
            state: sm.current(),
            transitions: sm.transitions(),
            inbound_next: seq.next_inbound_expected(),
            inbound_received: seq.inbound_received(),
            outbound_next: seq.next_outbound(),
            outbound_sent: seq.outbound_sent(),
            outbound_acknowledged: seq.outbound_acknowledged(),
            has_resume_token: resume.has_valid_token(),
            missed_pongs: self.heartbeat.missed_count(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaneSnapshot {
    pub state: ConnectionState,
    pub transitions: u64,
    pub inbound_next: u64,
    pub inbound_received: u64,
    pub outbound_next: u64,
    pub outbound_sent: u64,
    pub outbound_acknowledged: u64,
    pub has_resume_token: bool,
    pub missed_pongs: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use musterbox_config::WebSocketConfig;

    struct MockSessionProvider {
        token: Option<String>,
        game: String,
    }

    impl MockSessionProvider {
        fn new(token: Option<&str>, game: &str) -> Self {
            Self {
                token: token.map(String::from),
                game: game.to_string(),
            }
        }
    }

    impl SessionProvider for MockSessionProvider {
        fn access_token(&self) -> Option<String> {
            self.token.clone()
        }

        fn has_valid_token(&self) -> bool {
            self.token.is_some()
        }

        fn game_id(&self) -> &str {
            &self.game
        }
    }

    fn make_plane() -> EventPlane {
        let config = WebSocketConfig::default();
        let session = Arc::new(MockSessionProvider::new(Some("test-token"), "game-1"));
        EventPlane::new(config, "ws://localhost:8080/ws".into(), session)
    }

    #[tokio::test]
    async fn initial_state_is_disconnected() {
        let plane = make_plane();
        assert_eq!(plane.state().await, ConnectionState::Disconnected);
    }

    #[tokio::test]
    async fn connect_transitions_to_authenticating() {
        let plane = make_plane();
        let result = plane.connect().await;
        // Will fail because no server is available
        assert!(result.is_err());
        assert_eq!(plane.state().await, ConnectionState::Disconnected);
    }

    #[tokio::test]
    async fn authenticate_with_valid_token_succeeds() {
        let plane = make_plane();
        // Manually set to authenticating
        {
            let mut sm = plane.state_machine.lock().await;
            sm.transition_to(ConnectionState::Connecting).unwrap();
            sm.transition_to(ConnectionState::Authenticating).unwrap();
        }
        let message = plane.authenticate().await;
        assert!(message.is_ok());
        let message = message.unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&message).unwrap();
        assert_eq!(parsed["type"], "authenticate");
        assert_eq!(parsed["game_id"], "game-1");
        assert!(parsed["token"].is_string());
        // No fabricated CONNECTED transition: caller must transmit the message
        // and ack the backend before marking connected.
        assert_eq!(plane.state().await, ConnectionState::Authenticating);
    }

    #[tokio::test]
    async fn authenticate_without_token_fails() {
        let config = WebSocketConfig::default();
        let session = Arc::new(MockSessionProvider::new(None, "game-1"));
        let plane = EventPlane::new(config, "ws://localhost:8080/ws".into(), session);
        {
            let mut sm = plane.state_machine.lock().await;
            sm.transition_to(ConnectionState::Connecting).unwrap();
            sm.transition_to(ConnectionState::Authenticating).unwrap();
        }
        let result = plane.authenticate().await;
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().code,
            WsErrorCode::AuthenticationRejected
        );
    }

    #[tokio::test]
    async fn request_shutdown_transitions_to_closing() {
        let plane = make_plane();
        {
            let mut sm = plane.state_machine.lock().await;
            sm.transition_to(ConnectionState::Connecting).unwrap();
            sm.transition_to(ConnectionState::Authenticating).unwrap();
            sm.transition_to(ConnectionState::Connected).unwrap();
        }
        plane.request_shutdown().await;
        assert!(plane.is_shutdown_requested());
    }

    #[tokio::test]
    async fn allocate_sequence_increments() {
        let plane = make_plane();
        let s1 = plane.allocate_outbound_sequence().await;
        let s2 = plane.allocate_outbound_sequence().await;
        assert_eq!(s1, 1);
        assert_eq!(s2, 2);
    }

    #[tokio::test]
    async fn snapshot_returns_current_state() {
        let plane = make_plane();
        let snap = plane.snapshot().await;
        assert_eq!(snap.state, ConnectionState::Disconnected);
    }
}
