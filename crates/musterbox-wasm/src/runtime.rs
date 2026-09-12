//! The WebAssembly runtime core.
//!
//! `WasmRuntime` owns the same building blocks as the native SDK — a
//! manual-mode [`SdkRuntime`], a [`SessionManager`], and the shared auth
//! contract — wired to browser platform services (`HttpTransport`,
//! `KvStorage`, `Clock`, `WebSocketTransport`) injected at `init`.
//!
//! The core is deliberately **platform-neutral**: it contains no JS types, so
//! it is host-testable with deterministic test doubles. The wasm32-gated
//! [`crate::api`] module constructs the real browser services and exposes the
//! JS surface.

use std::cell::RefCell;
use std::sync::Arc;

use musterbox_runtime::{DeliveryClass, RuntimeState, SdkRuntime, TickBudget, TickResult};
use musterbox_session::{SessionCredentials, SessionManager};
use serde_json::{Value, json};

use crate::auth::{BrowserAuthClient, BrowserAuthDefaults};
use crate::config::{CredentialStoreKind, WasmConfig};
use crate::error::{WasmError, WasmErrorCode, from_session_error};
use crate::platform::{Clock, HttpTransport, KvStorage, WebSocketTransport};
use crate::storage::KvCredentialStore;

/// Event envelope type submitted through the browser pipeline.
pub const EVENT_TYPE_KEY: &str = "musterbox.event";

/// Max events returned by a single `pollEvents` call.
pub const MAX_POLL_EVENTS: usize = 256;

// The initialized browser runtime (set by `init`, cleared by `shutdown`).
//
// Confined to a single thread: `WasmRuntime` owns `dyn HttpTransport` /
// `dyn WebSocketTransport` trait objects that are deliberately not `Send`
// (browser futures and `Closure`s are single-threaded).
thread_local! {
    static RUNTIME: RefCell<Option<Arc<WasmRuntime>>> = const { RefCell::new(None) };
}

/// A validated, started, ready-to-use browser runtime.
pub struct WasmRuntime {
    config: WasmConfig,
    sdk: SdkRuntime,
    session: SessionManager,
    auth: BrowserAuthClient,
    http: Arc<dyn HttpTransport>,
    ws: Arc<dyn WebSocketTransport>,
    clock: Arc<dyn Clock>,
    max_event_size_bytes: u64,
    request_timeout_ms: u64,
}

impl WasmRuntime {
    /// Build a runtime from validated configuration and platform services.
    ///
    /// # Errors
    ///
    /// Returns `InitializationFailed` when configuration is invalid.
    pub fn init(
        config: WasmConfig,
        http: Arc<dyn HttpTransport>,
        ws: Arc<dyn WebSocketTransport>,
        kv: Arc<dyn KvStorage>,
        clock: Arc<dyn Clock>,
    ) -> Result<Arc<Self>, WasmError> {
        let validated = config
            .validate()
            .map_err(|message| WasmError::new(WasmErrorCode::InvalidConfig, message))?;

        let sdk = SdkRuntime::new(config.runtime_options()).map_err(|e| {
            WasmError::new(
                WasmErrorCode::InitializationFailed,
                format!("failed to build runtime: {e}"),
            )
        })?;

        let store = Arc::new(KvCredentialStore::new(Arc::clone(&kv)));
        let session = SessionManager::new(
            store,
            validated.inner().game.game_id.clone(),
            validated.inner().session.token_refresh_threshold_percent,
        );

        let auth = BrowserAuthClient::new(
            Arc::clone(&http),
            config.resolved_auth_base_url(),
            config.clock_skew_grace_ms,
        )
        .with_defaults(BrowserAuthDefaults {
            device_id: config.device_id.clone(),
            device_name: config.device_name.clone(),
            device_os: config.device_os.clone(),
            location: config.location.clone(),
            one_click: config.one_click,
        });

        Ok(Arc::new(Self {
            config,
            sdk,
            session,
            auth,
            http,
            ws,
            clock,
            max_event_size_bytes: validated.inner().events.max_event_size_bytes as u64,
            request_timeout_ms: validated.inner().transport.request_timeout_ms,
        }))
    }

    /// The configuration this runtime was built with.
    #[must_use]
    pub fn config(&self) -> &WasmConfig {
        &self.config
    }

    /// The credential store kind configured at init.
    #[must_use]
    pub fn credential_store_kind(&self) -> CredentialStoreKind {
        self.config.credential_store
    }

    /// Whether the runtime is started (commands accepted).
    #[must_use]
    pub fn is_started(&self) -> bool {
        matches!(self.state(), RuntimeState::Running | RuntimeState::Degraded)
    }

    /// Current runtime lifecycle state.
    #[must_use]
    pub fn state(&self) -> RuntimeState {
        self.sdk.handle().get_state()
    }

    /// Start the manual-mode runtime.
    ///
    /// # Errors
    ///
    /// Returns `AlreadyRunning` when the runtime is already started.
    pub fn start(&self) -> Result<(), WasmError> {
        let controller = self.sdk.controller();
        controller.start().map_err(|e| {
            WasmError::new(
                WasmErrorCode::AlreadyRunning,
                format!("failed to start runtime: {e}"),
            )
        })
    }

    /// Authenticate with username/password against the MusterBox backend.
    ///
    /// # Errors
    ///
    /// Returns a session-mapped [`WasmError`] on failure.
    pub async fn authenticate(&self, identifier: &str, password: &str) -> Result<Value, WasmError> {
        if identifier.trim().is_empty() || password.is_empty() {
            return Err(WasmError::new(
                WasmErrorCode::InvalidEventPayload,
                "identifier and password must be non-empty",
            ));
        }
        let game_id = self.config.game_id.clone();
        let request = musterbox_session::LoginRequest::new(identifier, password);
        let success = self
            .auth
            .login(&request, &game_id, self.request_timeout_ms)
            .await
            .map_err(|e| from_session_error(&e))?;
        self.session
            .store_credentials(&success.credentials)
            .map_err(|e| from_session_error(&e))?;
        self.emit_sdk_event("session-opened");
        Ok(session_json(&success.credentials))
    }

    /// Rotate credentials using the stored refresh token.
    ///
    /// # Errors
    ///
    /// Returns `SessionNotAuthenticated` when no credentials exist.
    pub async fn refresh(&self) -> Result<(), WasmError> {
        let creds = self
            .session
            .credentials()
            .map_err(|e| from_session_error(&e))?
            .ok_or_else(|| {
                WasmError::new(
                    WasmErrorCode::SessionNotAuthenticated,
                    "no stored credentials to refresh",
                )
            })?;
        if creds.refresh_token_expired() {
            return Err(WasmError::new(
                WasmErrorCode::RefreshFailed,
                "refresh token has expired, re-authentication required",
            ));
        }
        let game_id = creds.game_id.clone();
        let new_creds = self
            .auth
            .refresh(&creds.refresh_token, &game_id, self.request_timeout_ms)
            .await
            .map_err(|e| from_session_error(&e))?;
        self.session
            .store_credentials(&new_creds)
            .map_err(|e| from_session_error(&e))?;
        self.emit_sdk_event("session-refreshed");
        Ok(())
    }

    /// Log out: revoke the server-side session, then clear local credentials.
    ///
    /// # Errors
    ///
    /// Returns a mapped error when the server revocation fails; local
    /// credentials are still cleared on failure.
    ///
    /// # Security
    ///
    /// The returned access token is the short-lived bearer credential for the
    /// authenticated MusterBox session. It is exposed only to the page that
    /// owns the session so that host applications can call authenticated
    /// platform endpoints (e.g. the Game SDK Match surfaces). Refuse to log,
    /// persist, or transmit it beyond the session surface.
    pub fn get_access_token(&self) -> Result<String, WasmError> {
        self.session
            .access_token()
            .map_err(|e| from_session_error(&e))?
            .ok_or_else(|| {
                WasmError::new(
                    WasmErrorCode::SessionNotAuthenticated,
                    "no authenticated session: call authenticate() first",
                )
            })
    }

    pub async fn logout(&self) -> Result<(), WasmError> {
        let access_token = self
            .session
            .access_token()
            .ok()
            .flatten()
            .unwrap_or_default();
        let result = self
            .auth
            .logout(
                &access_token,
                self.config.device_id.as_deref(),
                self.request_timeout_ms,
            )
            .await;
        // Local cleanup happens regardless of server revocation outcome.
        let _ = self.session.logout();
        if let Err(e) = result {
            self.emit_sdk_event("session-logout-failed");
            return Err(from_session_error(&e));
        }
        self.emit_sdk_event("session-closed");
        Ok(())
    }

    /// Submit a gameplay event through the pipeline.
    ///
    /// The event is validated (size, payload) and enqueued as a command; the
    /// host drains it by calling [`WasmRuntime::tick`] and reading
    /// [`WasmRuntime::poll_events`].
    ///
    /// # Errors
    ///
    /// Returns `NotRunning`, `PipelineFull`, `EventTooLarge`, or
    /// `InvalidEventPayload` on rejection.
    pub fn submit_event(&self, kind: &str, payload_json: &str) -> Result<Value, WasmError> {
        if kind.trim().is_empty() {
            return Err(WasmError::new(
                WasmErrorCode::InvalidEventPayload,
                "event type must be non-empty",
            ));
        }
        let payload: Value = serde_json::from_str(payload_json).map_err(|e| {
            WasmError::new(
                WasmErrorCode::InvalidEventPayload,
                format!("payload is not valid JSON: {e}"),
            )
        })?;
        if payload_json.len() as u64 > self.max_event_size_bytes {
            return Err(WasmError::new(
                WasmErrorCode::EventTooLarge,
                format!(
                    "event payload of {} bytes exceeds limit of {} bytes",
                    payload_json.len(),
                    self.max_event_size_bytes
                ),
            ));
        }

        let envelope = json!({
            "type": kind,
            "payload": payload,
            "emittedAtMs": self.clock.now_ms(),
        });
        let command = envelope.to_string();

        match self.sdk.handle().submit_command(command) {
            Ok(musterbox_runtime::SubmitResult::Accepted) => {
                self.emit_sdk_event("event-queued");
                Ok(json!({ "accepted": true }))
            }
            Ok(musterbox_runtime::SubmitResult::QueueFull) => Err(WasmError::new(
                WasmErrorCode::PipelineFull,
                "event pipeline is at capacity",
            )),
            Ok(musterbox_runtime::SubmitResult::RuntimeStopping) => Err(WasmError::new(
                WasmErrorCode::ShutdownTimeout,
                "runtime is stopping",
            )),
            Ok(musterbox_runtime::SubmitResult::RuntimeNotRunning) => Err(WasmError::new(
                WasmErrorCode::NotRunning,
                "runtime is not started; call start() first",
            )),
            Ok(musterbox_runtime::SubmitResult::InvalidCommand(message)) => {
                Err(WasmError::new(WasmErrorCode::InvalidEventPayload, message))
            }
            Err(e) => Err(WasmError::new(
                WasmErrorCode::Internal,
                format!("command submission failed: {e}"),
            )),
        }
    }

    /// Advance the manual-mode runtime by one tick.
    ///
    /// # Errors
    ///
    /// Returns a mapped error when the tick cannot run.
    pub fn tick(&self) -> Result<TickResult, WasmError> {
        if !self.is_started() {
            return Err(WasmError::new(
                WasmErrorCode::NotRunning,
                "runtime is not started; call start() first",
            ));
        }
        self.sdk
            .controller()
            .tick(TickBudget::default())
            .map_err(|e| WasmError::new(WasmErrorCode::Internal, format!("tick failed: {e}")))
    }

    /// Poll up to `maximum` emitted events (JSON array).
    #[must_use]
    pub fn poll_events(&self, maximum: usize) -> Value {
        let maximum = maximum.clamp(1, MAX_POLL_EVENTS);
        let events: Vec<Value> = self
            .sdk
            .handle()
            .poll_events(maximum)
            .into_iter()
            .map(|event| event_to_json(&event))
            .collect();
        Value::Array(events)
    }

    /// Current status as a JSON object.
    #[must_use]
    pub fn get_status(&self) -> Value {
        let handle = self.sdk.handle();
        let health = handle.health();
        let session = self.session.credentials().ok().flatten();

        json!({
            "initialized": true,
            "state": state_str(self.state()),
            "started": self.is_started(),
            "healthStatus": health_status_str(health.compute_status()),
            "environment": self.config.environment.to_string(),
            "authenticated": session.is_some(),
            "session": session.map(|c| session_json(&c)),
            "uptimeMs": health.uptime_ms,
            "version": env!("CARGO_PKG_VERSION"),
            "credentialStore": serde_json::to_value(self.config.credential_store).ok(),
        })
    }

    /// Diagnostics snapshot as a JSON object.
    #[must_use]
    pub fn get_diagnostics(&self) -> Value {
        let mut value = serde_json::to_value(self.sdk.handle().diagnostics())
            .unwrap_or_else(|_| json!({ "error": "failed to serialize diagnostics" }));
        if let Some(obj) = value.as_object_mut() {
            obj.insert(
                "platform".to_string(),
                json!({ "runtime": "browser", "credentialStore": self.credential_store_kind_str() }),
            );
        }
        value
    }

    /// Gracefully shut down the runtime.
    ///
    /// # Errors
    ///
    /// Returns a mapped error on shutdown failure.
    pub fn shutdown(&self) -> Result<(), WasmError> {
        let controller = self.sdk.controller();
        controller.shutdown(false).map_err(|e| {
            WasmError::new(
                WasmErrorCode::ShutdownTimeout,
                format!("shutdown failed: {e}"),
            )
        })
    }

    fn credential_store_kind_str(&self) -> &'static str {
        match self.config.credential_store {
            CredentialStoreKind::Memory => "memory",
            CredentialStoreKind::LocalStorage => "localStorage",
            CredentialStoreKind::SessionStorage => "sessionStorage",
        }
    }

    fn emit_sdk_event(&self, tag: &str) {
        self.sdk.handle().emit_sdk_event(tag);
    }

    /// Access the underlying transport handles (for host tests).
    #[must_use]
    pub fn http(&self) -> Arc<dyn HttpTransport> {
        Arc::clone(&self.http)
    }

    #[must_use]
    pub fn websocket(&self) -> Arc<dyn WebSocketTransport> {
        Arc::clone(&self.ws)
    }
}

/// Serialize credentials into a redacted status view.
#[must_use]
pub fn session_json(credentials: &SessionCredentials) -> Value {
    json!({
        "sessionId": credentials.session_id.to_string(),
        "gameId": credentials.game_id,
        "accessTokenExpiresAtMs": credentials.access_token_expires_at_ms,
        "refreshTokenExpiresAtMs": credentials.refresh_token_expires_at_ms,
        "issuedAtMs": credentials.issued_at_ms,
    })
}

#[must_use]
fn state_str(state: RuntimeState) -> &'static str {
    match state {
        RuntimeState::Uninitialized => "uninitialized",
        RuntimeState::Starting => "starting",
        RuntimeState::Running => "running",
        RuntimeState::Degraded => "degraded",
        RuntimeState::Stopping => "stopping",
        RuntimeState::Stopped => "stopped",
        RuntimeState::Failed => "failed",
    }
}

#[must_use]
fn health_status_str(status: musterbox_runtime::HealthStatus) -> &'static str {
    use musterbox_runtime::HealthStatus;
    match status {
        HealthStatus::Healthy => "healthy",
        HealthStatus::Degraded => "degraded",
        HealthStatus::Unhealthy => "unhealthy",
        HealthStatus::Stopping => "stopping",
        HealthStatus::Stopped => "stopped",
    }
}

/// Map a runtime `QueuedEvent` onto the browser JSON shape.
#[must_use]
pub fn event_to_json(event: &musterbox_runtime::QueuedEvent) -> Value {
    let class = match event.delivery_class {
        DeliveryClass::Critical => "critical",
        DeliveryClass::Operational => "operational",
        DeliveryClass::Diagnostic => "diagnostic",
    };
    let mut object = json!({
        "deliveryClass": class,
        "emittedAtMs": event.emitted_at_ms,
    });
    // The pipeline prefixes command echoes with `command-processed:`.
    if let Some(rest) = event.payload.strip_prefix("command-processed:") {
        match serde_json::from_str::<Value>(rest) {
            Ok(value) => {
                object["event"] = value;
            }
            Err(_) => {
                object["event"] = Value::String(event.payload.clone());
            }
        }
    } else {
        object["event"] = Value::String(event.payload.clone());
    }
    object
}

/// Global runtime access used by the wasm-bindgen API surface.
#[cfg(target_arch = "wasm32")]
pub(crate) fn global_runtime() -> Result<Arc<WasmRuntime>, WasmError> {
    RUNTIME.with(|slot| {
        slot.borrow().clone().ok_or_else(|| {
            WasmError::new(WasmErrorCode::InitializationFailed, "SDK not initialized")
        })
    })
}

/// Store the global runtime (used by the wasm API surface).
#[cfg(target_arch = "wasm32")]
pub(crate) fn set_global_runtime(runtime: Arc<WasmRuntime>) -> Result<(), WasmError> {
    RUNTIME.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_some() {
            return Err(WasmError::new(
                WasmErrorCode::AlreadyRunning,
                "SDK is already initialized; call shutdown() first",
            ));
        }
        *slot = Some(runtime);
        Ok(())
    })
}

/// Clear the global runtime after shutdown.
#[cfg(target_arch = "wasm32")]
pub(crate) fn clear_global_runtime() {
    RUNTIME.with(|slot| *slot.borrow_mut() = None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::SystemClock;
    use crate::transport::test::{MockHttpTransport, MockWebSocketTransport};

    fn test_runtime(config: WasmConfig) -> Arc<WasmRuntime> {
        WasmRuntime::init(
            config,
            MockHttpTransport::new(),
            MockWebSocketTransport::new(),
            Arc::new(crate::platform::MemoryKvStorage::new()),
            Arc::new(SystemClock),
        )
        .expect("runtime must init")
    }

    fn sample_config() -> WasmConfig {
        WasmConfig {
            game_id: "game-1".into(),
            ..WasmConfig::default()
        }
    }

    #[test]
    fn init_then_start_shutdown() {
        let rt = test_runtime(sample_config());
        assert_eq!(rt.state(), RuntimeState::Uninitialized);
        rt.start().unwrap();
        assert!(rt.is_started());
        rt.shutdown().unwrap();
        assert_eq!(rt.state(), RuntimeState::Stopped);
    }

    #[test]
    fn start_twice_fails() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        assert!(rt.start().is_err());
    }

    #[test]
    fn submit_before_start_rejected() {
        let rt = test_runtime(sample_config());
        let result = rt.submit_event("score", r#"{"points":10}"#);
        assert_eq!(result.unwrap_err().code, WasmErrorCode::NotRunning);
    }

    #[test]
    fn submit_tick_poll_roundtrip() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        rt.submit_event("score", r#"{"points":10}"#)
            .expect("submit accepted");
        let tick = rt.tick().unwrap();
        assert_eq!(tick.commands_processed, 1);
        let events = rt.poll_events(10);
        let array = events.as_array().unwrap();
        let command = array
            .iter()
            .find(|event| event["event"]["type"] == "score")
            .expect("command echo must be present");
        assert_eq!(command["event"]["type"], "score");
        assert_eq!(command["event"]["payload"]["points"], 10);
    }

    #[test]
    fn submit_rejects_invalid_json() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        let result = rt.submit_event("score", "not json");
        assert_eq!(result.unwrap_err().code, WasmErrorCode::InvalidEventPayload);
    }

    #[test]
    fn submit_rejects_empty_type() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        let result = rt.submit_event("", "{}");
        assert_eq!(result.unwrap_err().code, WasmErrorCode::InvalidEventPayload);
    }

    #[test]
    fn submit_rejects_oversized_payload() {
        let config = WasmConfig {
            max_event_size_bytes: 32,
            ..sample_config()
        };
        let rt = test_runtime(config);
        rt.start().unwrap();
        let result = rt.submit_event("score", r#"{"points":123456789012345678901234567890}"#);
        assert_eq!(result.unwrap_err().code, WasmErrorCode::EventTooLarge);
    }

    #[test]
    fn pipeline_full_is_reported() {
        let config = WasmConfig {
            event_queue_capacity: 4,
            ..sample_config()
        };
        let rt = test_runtime(config);
        rt.start().unwrap();
        for _ in 0..4 {
            rt.submit_event("score", "{}").unwrap();
        }
        let result = rt.submit_event("score", "{}");
        assert_eq!(result.unwrap_err().code, WasmErrorCode::PipelineFull);
    }

    #[test]
    fn status_reflects_lifecycle() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        let status = rt.get_status();
        assert_eq!(status["state"], "running");
        assert_eq!(status["environment"], "sandbox");
        assert_eq!(status["authenticated"], false);
        assert_eq!(status["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn diagnostics_shape() {
        let rt = test_runtime(sample_config());
        rt.start().unwrap();
        let diagnostics = rt.get_diagnostics();
        assert_eq!(diagnostics["runtime_mode"], "manual");
        assert_eq!(diagnostics["platform"]["runtime"], "browser");
        assert_eq!(diagnostics["sdk_version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn event_to_json_copies_raw_payload() {
        let event = musterbox_runtime::QueuedEvent {
            payload: "sdk-started".to_string(),
            delivery_class: DeliveryClass::Operational,
            emitted_at_ms: 42,
        };
        let value = event_to_json(&event);
        assert_eq!(value["event"], "sdk-started");
        assert_eq!(value["deliveryClass"], "operational");
        assert_eq!(value["emittedAtMs"], 42);
    }

    #[test]
    fn session_json_omits_tokens() {
        let creds = SessionCredentials::new(
            "access-token".into(),
            "refresh-token".into(),
            None,
            "game-1".into(),
            300_000,
            3_600_000,
        );
        let value = session_json(&creds);
        assert!(value.get("accessToken").is_none());
        assert!(value.get("refreshToken").is_none());
        assert_eq!(value["gameId"], "game-1");
    }
}
