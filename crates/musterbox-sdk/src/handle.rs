use std::sync::{Arc, Mutex};

use musterbox_client::OutboundPipeline;
use musterbox_config::{MusterBoxConfig, ValidatedConfig};
use musterbox_event_plane::EventPlane;
use musterbox_runtime::{
    RuntimeController, RuntimeHandle, RuntimeMode, RuntimeOptions, SdkRuntime, TickBudget,
    TickResult,
};
use musterbox_session::{
    AuthDefaults, AuthSuccess, Authenticator, BackendAuthClient, InMemoryCredentialStore,
    LoginRequest, SessionManager,
};
use musterbox_storage::StorageConfig;
use musterbox_storage::memory::MemoryEventJournal;
use musterbox_transport::{ControlPlaneClient, DefaultEndpointResolver, EndpointResolver};

use crate::EventIdRef;
use crate::error::{SdkError, SdkErrorCode};
use crate::event::LifecycleEvent;
use crate::event::SdkEvent;
use crate::purchase::PurchaseClient;
use crate::status::{SdkLifecycleState, SdkStatus, SessionStatus, ShutdownMode};
use crate::wallet::{WalletStream, WalletStreamState, WalletUpdate};

/// Client-side refresh-token lifetime fallback used when the backend does not
/// return one (see `musterbox_session::auth::DEFAULT_REFRESH_TOKEN_LIFETIME_MS`).
use musterbox_session::auth::DEFAULT_REFRESH_TOKEN_LIFETIME_MS;

/// Backend API prefix appended to the environment control-plane base URL when
/// no explicit `auth.base_url_override` is configured.
const AUTH_API_PREFIX: &str = "/api/v1";

#[allow(dead_code)]
struct SdkInner {
    runtime: SdkRuntime,
    handle: RuntimeHandle,
    controller: RuntimeController,
    session: Arc<SessionManager>,
    auth: Arc<dyn Authenticator>,
    purchase: Arc<PurchaseClient>,
    pipeline: OutboundPipeline,
    wallet: WalletStream,
    config: ValidatedConfig,
    blocking_runtime: Arc<tokio::runtime::Runtime>,
    session_id: Mutex<Option<String>>,
}

pub struct MusterBoxSdk {
    inner: Arc<SdkInner>,
}

impl MusterBoxSdk {
    pub fn initialize(config: ValidatedConfig) -> Result<Self, SdkError> {
        let auth = build_authenticator(config.inner())?;
        Self::initialize_with_authenticator(config, auth)
    }

    /// Internal constructor allowing tests and the testkit to inject a mock
    /// authenticator. Not part of the public API contract.
    #[doc(hidden)]
    pub fn initialize_with_authenticator(
        config: ValidatedConfig,
        auth: Arc<dyn Authenticator>,
    ) -> Result<Self, SdkError> {
        let inner_cfg = config.inner();
        let runtime_opts = runtime_options_from_config(inner_cfg);
        let runtime =
            SdkRuntime::new(runtime_opts).map_err(|e| SdkError::InitializationFailed {
                code: SdkErrorCode::InitializationFailed,
                message: e.to_string(),
            })?;
        let handle = runtime.handle();
        let controller = runtime.controller();

        let clock = Arc::new(musterbox_storage::ManualStorageClock::new(0));
        let storage_cfg = StorageConfig::default();
        let journal = MemoryEventJournal::new(storage_cfg, clock);

        let session = Arc::new(SessionManager::new(
            Arc::new(InMemoryCredentialStore::new()),
            inner_cfg.game.game_id.clone(),
            inner_cfg.session.token_refresh_threshold_percent,
        ));

        let blocking_runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| SdkError::InitializationFailed {
                code: SdkErrorCode::InitializationFailed,
                message: format!("failed to build blocking runtime: {e}"),
            })?;

        let ws_url = inner_cfg
            .websocket
            .url_override
            .clone()
            .unwrap_or_else(|| "ws://localhost:8080/ws".to_string());

        let plane = Arc::new(EventPlane::new(
            inner_cfg.websocket.clone(),
            ws_url,
            Arc::clone(&session) as Arc<dyn musterbox_event_plane::SessionProvider>,
        ));

        let pipeline = OutboundPipeline::new(
            Arc::new(journal),
            plane,
            Arc::clone(&session),
            inner_cfg.events.clone(),
        );

        let wallet = WalletStream::new(
            wallet_url(inner_cfg),
            Arc::clone(&session),
            inner_cfg.websocket.connect_timeout_ms,
            inner_cfg.websocket.reconnect_delay_ms,
            inner_cfg.websocket.max_reconnect_attempts,
        );

        let purchase =
            PurchaseClient::from_session(&resolve_backend_root(inner_cfg), Arc::clone(&session))?;

        Ok(Self {
            inner: Arc::new(SdkInner {
                runtime,
                handle,
                controller,
                session: Arc::clone(&session),
                auth,
                purchase: Arc::new(purchase),
                pipeline,
                wallet,
                config,
                blocking_runtime: Arc::new(blocking_runtime),
                session_id: Mutex::new(None),
            }),
        })
    }

    pub fn start(&self) -> Result<(), SdkError> {
        let state = self.inner.handle.get_state();
        if state.accepts_commands() {
            return Err(SdkError::AlreadyRunning {
                code: SdkErrorCode::AlreadyRunning,
            });
        }
        self.inner
            .controller
            .start()
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;
        Ok(())
    }

    pub fn shutdown(&self, mode: ShutdownMode) -> Result<(), SdkError> {
        let immediate = matches!(mode, ShutdownMode::Immediate);
        self.inner
            .controller
            .shutdown(immediate)
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;
        Ok(())
    }

    pub fn status(&self) -> SdkStatus {
        let health = self.inner.handle.health();
        let session_auth = self.inner.session.has_valid_access_token();
        SdkStatus {
            lifecycle: SdkLifecycleState::from(&health.lifecycle_state),
            session_authenticated: session_auth,
            queue_depth: health.command_queue.depth,
            event_queue_depth: health.event_queue.depth,
            uptime_ms: health.uptime_ms,
            pipeline_status: "configured".to_string(),
        }
    }

    /// Authenticate against the MusterBox backend with credentials.
    ///
    /// Synchronous entry point that blocks on a dedicated runtime so it is
    /// callable from FFI and engine adapters. Prefer [`Self::authenticate_async`]
    /// from async contexts.
    pub fn authenticate(&self, identifier: &str, password: &str) -> Result<AuthSuccess, SdkError> {
        self.inner
            .blocking_runtime
            .block_on(self.authenticate_async(identifier, password))
    }

    /// Authenticate against the MusterBox backend with credentials.
    ///
    /// The SDK is the sole authentication client: it exchanges credentials
    /// for backend tokens over the transport layer, derives session state
    /// (session id, token expiries with clock-skew grace), and stores the
    /// resulting credentials in the session manager. Engines never perform
    /// HTTP authentication themselves.
    pub async fn authenticate_async(
        &self,
        identifier: &str,
        password: &str,
    ) -> Result<AuthSuccess, SdkError> {
        let state = self.inner.handle.get_state();
        if !state.accepts_commands() {
            return Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            });
        }

        let request = LoginRequest::new(identifier.to_string(), password.to_string());
        let game_id = self.inner.session.game_id.clone();
        let success = self
            .inner
            .auth
            .login(&request, &game_id)
            .await
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;

        self.inner
            .session
            .store_credentials(&success.credentials)
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;

        *self.inner.session_id.lock().unwrap() = Some(success.credentials.session_id.to_string());
        self.inner.handle.emit_sdk_event("session-authenticated");
        Ok(success)
    }

    /// Log out the current session.
    ///
    /// Best-effort server-side revocation, then an authoritative local
    /// credential clear. Local state is always cleared even when the network
    /// revoke fails.
    pub fn logout(&self) -> Result<(), SdkError> {
        self.inner.blocking_runtime.block_on(self.logout_async())
    }

    /// Asynchronous form of [`Self::logout`].
    pub async fn logout_async(&self) -> Result<(), SdkError> {
        let device_id = self.inner.config.inner().auth.device_id.clone();
        let creds = self
            .inner
            .session
            .credentials()
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;

        if let Some(creds) = creds {
            if !creds.access_token.is_empty() {
                if let Err(e) = self
                    .inner
                    .auth
                    .logout(&creds.access_token, device_id.as_deref())
                    .await
                {
                    tracing::warn!(
                        error_code = %e.code,
                        "server-side logout failed; clearing local session"
                    );
                }
            }
        }

        self.inner
            .session
            .logout()
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;
        *self.inner.session_id.lock().unwrap() = None;
        self.inner.handle.emit_sdk_event("session-logged-out");
        Ok(())
    }

    /// Refresh the access token when the stored session is close to expiry.
    ///
    /// Returns `true` when a refresh was performed, `false` when the session
    /// is still fresh or no session exists. An expired refresh token yields
    /// `Ok(false)` with a `session-expired` event; callers should then
    /// re-authenticate.
    pub fn refresh_session(&self) -> Result<bool, SdkError> {
        self.inner
            .blocking_runtime
            .block_on(self.refresh_session_async())
    }

    /// Asynchronous form of [`Self::refresh_session`].
    pub async fn refresh_session_async(&self) -> Result<bool, SdkError> {
        let creds = self
            .inner
            .session
            .credentials()
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;

        let Some(creds) = creds else {
            return Ok(false);
        };

        if creds.refresh_token_expired() {
            self.inner.handle.emit_sdk_event("session-expired");
            return Ok(false);
        }

        if !creds.should_refresh(self.inner.session.threshold_pct()) {
            return Ok(false);
        }

        let game_id = self.inner.session.game_id.clone();
        let new_creds = self
            .inner
            .auth
            .refresh(&creds.refresh_token, &game_id)
            .await
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;

        self.inner
            .session
            .store_credentials(&new_creds)
            .map_err(|e| SdkError::SessionError {
                code: e.code,
                message: e.message,
            })?;
        self.inner.handle.emit_sdk_event("session-refreshed");
        Ok(true)
    }

    pub fn session_status(&self) -> SessionStatus {
        let authenticated = self.inner.session.has_valid_access_token();
        let session_id = self
            .inner
            .session
            .credentials()
            .ok()
            .flatten()
            .map(|c| c.session_id.to_string())
            .or_else(|| self.inner.session_id.lock().unwrap().clone())
            .unwrap_or_default();
        SessionStatus {
            authenticated,
            has_valid_token: authenticated,
            game_id: self.inner.session.game_id.clone(),
            session_id,
        }
    }

    /// The SDK's secure-purchase client.
    ///
    /// The returned client is the only path engine adapters are allowed to use
    /// for purchases: it reads its bearer token from the SDK session and owns
    /// the HTTP transport, the endpoint paths and the environment pre-flight.
    /// Adaptors that hold a caller-supplied token instead should construct
    /// [`PurchaseClient::new`] directly; both delegate to SDK-core transport.
    pub fn purchase_client(&self) -> Arc<PurchaseClient> {
        Arc::clone(&self.inner.purchase)
    }

    pub fn submit_event(&self, event_type: &str, payload: &[u8]) -> Result<EventIdRef, SdkError> {
        let state = self.inner.handle.get_state();
        if !state.accepts_commands() {
            return Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            });
        }

        let max_bytes = self.inner.config.inner().events.max_event_size_bytes as usize;
        if payload.len() > max_bytes {
            return Err(SdkError::EventTooLarge {
                code: SdkErrorCode::EventTooLarge,
                max_bytes,
            });
        }

        if payload.is_empty() {
            return Err(SdkError::InvalidEventPayload {
                code: SdkErrorCode::InvalidEventPayload,
                message: "payload cannot be empty".into(),
            });
        }

        if event_type.is_empty() {
            return Err(SdkError::InvalidEventPayload {
                code: SdkErrorCode::InvalidEventPayload,
                message: "event_type cannot be empty".into(),
            });
        }

        let id = uuid::Uuid::new_v4().to_string();
        let submitted = self
            .inner
            .handle
            .submit_command(format!("event:{}:{}", event_type, id))
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })?;

        match submitted {
            musterbox_runtime::SubmitResult::Accepted => Ok(EventIdRef(id)),
            musterbox_runtime::SubmitResult::QueueFull => Err(SdkError::PipelineFull {
                code: SdkErrorCode::PipelineFull,
                capacity: self.inner.handle.health().command_queue.capacity,
            }),
            _ => Err(SdkError::NotRunning {
                code: SdkErrorCode::NotRunning,
            }),
        }
    }

    pub fn poll_event(&self) -> Option<SdkEvent> {
        let qe = self.inner.handle.poll_event()?;
        Some(SdkEvent::Lifecycle(LifecycleEvent {
            state: "event".into(),
            message: qe.payload,
            timestamp_ms: qe.emitted_at_ms,
        }))
    }

    pub fn poll_events(&self, max: usize) -> Vec<SdkEvent> {
        self.inner
            .handle
            .poll_events(max)
            .into_iter()
            .map(|qe| {
                SdkEvent::Lifecycle(LifecycleEvent {
                    state: "event".into(),
                    message: qe.payload,
                    timestamp_ms: qe.emitted_at_ms,
                })
            })
            .collect()
    }

    pub fn tick(&self, budget: TickBudget) -> Result<TickResult, SdkError> {
        self.inner
            .controller
            .tick(budget)
            .map_err(|e| SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: e.to_string(),
            })
    }

    pub fn diagnostics_json(&self) -> serde_json::Value {
        let diag = self.inner.handle.diagnostics();
        serde_json::json!(diag)
    }

    /// Start the real-time wallet balance stream.
    ///
    /// `access_token` should be the caller's real backend JWT; it seeds the
    /// SDK session so the wallet gateway authenticates. Connects to the wallet
    /// gateway in the background; balance and transaction updates are buffered
    /// and drained via [`Self::poll_wallet_updates`].
    pub fn start_wallet_stream(&self, access_token: Option<&str>) -> bool {
        if let Some(token) = access_token {
            if !token.is_empty() {
                let _ = self.inner.session.authenticate(
                    token.to_string(),
                    String::new(),
                    None,
                    3_600_000,
                    3_600_000,
                );
            }
        }
        self.inner.wallet.start()
    }

    /// Stop the real-time wallet balance stream.
    pub fn stop_wallet_stream(&self) -> bool {
        self.inner.wallet.stop()
    }

    /// Drain up to `max` buffered wallet updates.
    pub fn poll_wallet_updates(&self, max: usize) -> Vec<WalletUpdate> {
        self.inner.wallet.poll_updates(max)
    }

    /// Current wallet stream state.
    pub fn wallet_stream_state(&self) -> WalletStreamState {
        self.inner.wallet.state()
    }
}

/// Resolve the wallet gateway URL from configuration.
///
/// Prefers an explicit `wallet_url_override`. Otherwise derives the wallet
/// URL from the main `url_override` by bumping the port by one (the backend
/// convention: wallet gateway on `PORT + 1`).
fn wallet_url(cfg: &MusterBoxConfig) -> String {
    if let Some(url) = &cfg.websocket.wallet_url_override {
        if !url.is_empty() {
            return url.clone();
        }
    }
    let base = cfg
        .websocket
        .url_override
        .clone()
        .unwrap_or_else(|| "ws://localhost:8080/ws".to_string());
    bump_port(&base).unwrap_or_else(|| "ws://localhost:8081/ws".to_string())
}

/// Replace the port in a `ws(s)://host:port/...` URL with `port + 1`.
fn bump_port(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    let rest = &url[scheme_end + 3..];
    let host_end = rest.find(['/', ':', '?', '#'])?;
    let host = &rest[..host_end];
    let tail = &rest[host_end..];
    if let Some(after_colon) = tail.strip_prefix(':') {
        let port_end = after_colon
            .find(['/', '?', '#'])
            .unwrap_or(after_colon.len());
        let port_str = &after_colon[..port_end];
        let port_rest = &after_colon[port_end..];
        let port: u32 = port_str.parse().ok()?;
        Some(format!("{scheme}://{host}:{}{port_rest}", port + 1))
    } else {
        let default = if scheme == "wss" { 443 } else { 80 };
        Some(format!("{scheme}://{host}:{default}{tail}"))
    }
}

fn runtime_options_from_config(cfg: &MusterBoxConfig) -> RuntimeOptions {
    RuntimeOptions {
        mode: RuntimeMode::Manual,
        command_queue_capacity: cfg.sdk.event_queue_capacity as usize,
        event_queue_capacity: (cfg.sdk.event_queue_capacity as usize).saturating_mul(2),
        shutdown_timeout: std::time::Duration::from_millis(cfg.sdk.shutdown_timeout_ms),
        ..RuntimeOptions::default()
    }
}

/// Build the SDK's authentication client from configuration.
///
/// The auth base URL is either the explicit `auth.base_url_override` or the
/// environment control-plane base URL plus the `/api/v1` backend prefix.
/// Device metadata from the `[auth]` section is applied to every request.
fn build_authenticator(cfg: &MusterBoxConfig) -> Result<Arc<dyn Authenticator>, SdkError> {
    let auth_base = resolve_auth_base_url(cfg);

    let resolver: Box<dyn EndpointResolver> = Box::new(DefaultEndpointResolver::with_base_url(
        cfg.game.environment,
        auth_base,
    ));

    let transport = ControlPlaneClient::new(resolver, &cfg.transport).map_err(|e| {
        SdkError::InitializationFailed {
            code: SdkErrorCode::InitializationFailed,
            message: format!("failed to build auth transport: {e}"),
        }
    })?;

    let defaults = AuthDefaults {
        device_id: cfg.auth.device_id.clone(),
        device_name: cfg.auth.device_name.clone(),
        device_os: cfg.auth.device_os.clone(),
        location: cfg.auth.location.clone(),
        one_click: cfg.auth.one_click,
    };

    let client = BackendAuthClient::new(
        transport,
        cfg.auth.clock_skew_grace_ms,
        DEFAULT_REFRESH_TOKEN_LIFETIME_MS,
    )
    .with_defaults(&defaults);

    Ok(Arc::new(client))
}

/// The auth API base URL: the explicit `auth.base_url_override`, or the
/// environment control-plane base URL plus the `/api/v1` backend prefix.
fn resolve_auth_base_url(cfg: &MusterBoxConfig) -> String {
    cfg.auth.base_url_override.clone().unwrap_or_else(|| {
        let control_plane =
            DefaultEndpointResolver::new(cfg.game.environment).control_plane_base_url();
        format!("{control_plane}{AUTH_API_PREFIX}")
    })
}

/// The backend root URL used to build the SDK purchase client. Strips a
/// trailing `/api/v1` (the auth base URL convention) so purchase endpoint
/// paths can be declared once with the full `/api/v1/...` prefix in SDK core.
fn resolve_backend_root(cfg: &MusterBoxConfig) -> String {
    let auth_base = resolve_auth_base_url(cfg);
    auth_base
        .trim_end_matches('/')
        .trim_end_matches(AUTH_API_PREFIX)
        .to_string()
}
