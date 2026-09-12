//! Production authentication against the MusterBox backend.
//!
//! This module wires the shared backend auth contract ([`crate::contract`])
//! to the native HTTP transport ([`ControlPlaneClient`]). It is **native-only**
//! (gated behind the `native` cargo feature): browser runtimes reuse the same
//! contract through `musterbox-wasm` instead.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use musterbox_transport::{ControlPlaneClient, TransportError, TransportErrorCode};

use crate::contract::{LoginRequest, LoginResponse, RefreshResponse};
use crate::credentials::SessionCredentials;
use crate::error::{SessionError, SessionErrorCode};

/// Re-exported for compatibility with code that imported these from `auth`.
pub use crate::contract::{
    AUTH_LOGIN_PATH, AUTH_LOGOUT_PATH, AUTH_VALIDATE_PATH, AuthSuccess,
    DEFAULT_REFRESH_TOKEN_LIFETIME_MS,
};

/// The authentication capability the SDK depends on.
///
/// Trait methods return boxed futures so the trait remains object-safe and
/// can be used through `Arc<dyn Authenticator>`.
pub trait Authenticator: Send + Sync {
    /// Perform a username/password login against the backend.
    fn login<'a>(
        &'a self,
        request: &'a LoginRequest,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<AuthSuccess, SessionError>> + Send + 'a>>;
    /// Rotate tokens using a refresh token.
    fn refresh<'a>(
        &'a self,
        refresh_token: &'a str,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<SessionCredentials, SessionError>> + Send + 'a>>;
    /// Revoke the server-side session identified by `access_token`.
    fn logout<'a>(
        &'a self,
        access_token: &'a str,
        device_id: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<(), SessionError>> + Send + 'a>>;
}

/// Real [`Authenticator`] backed by the MusterBox HTTP API.
pub struct BackendAuthClient {
    transport: ControlPlaneClient,
    clock_skew_grace_ms: u64,
    default_refresh_lifetime_ms: u64,
    default_device_id: Option<String>,
    default_device_name: Option<String>,
    default_device_os: Option<String>,
    default_location: Option<String>,
    default_one_click: bool,
}

impl BackendAuthClient {
    /// Create a backend auth client over an existing control-plane client.
    ///
    /// `clock_skew_grace_ms` is subtracted from JWT-derived expiries.
    #[must_use]
    pub fn new(
        transport: ControlPlaneClient,
        clock_skew_grace_ms: u64,
        default_refresh_lifetime_ms: u64,
    ) -> Self {
        Self {
            transport,
            clock_skew_grace_ms,
            default_refresh_lifetime_ms,
            default_device_id: None,
            default_device_name: None,
            default_device_os: None,
            default_location: None,
            default_one_click: false,
        }
    }

    /// Set default device metadata merged into every login request.
    #[must_use]
    pub fn with_defaults(mut self, config: &crate::auth::AuthDefaults) -> Self {
        self.default_device_id.clone_from(&config.device_id);
        self.default_device_name.clone_from(&config.device_name);
        self.default_device_os.clone_from(&config.device_os);
        self.default_location.clone_from(&config.location);
        self.default_one_click = config.one_click;
        self
    }

    /// Override the default refresh-token lifetime fallback.
    #[must_use]
    pub fn with_refresh_lifetime(mut self, lifetime_ms: u64) -> Self {
        self.default_refresh_lifetime_ms = lifetime_ms;
        self
    }

    fn build_login_request(&self, request: &LoginRequest) -> LoginRequest {
        let mut out = request.clone();
        if out.one_click.is_none() {
            out.one_click = Some(self.default_one_click);
        }
        if out.device_id.is_none() {
            out.device_id.clone_from(&self.default_device_id);
        }
        if out.device_name.is_none() {
            out.device_name.clone_from(&self.default_device_name);
        }
        if out.device_os.is_none() {
            out.device_os.clone_from(&self.default_device_os);
        }
        if out.location.is_none() {
            out.location.clone_from(&self.default_location);
        }
        out
    }

    fn derive_credentials(
        &self,
        access_token: String,
        refresh_token: String,
        expires_in_secs: u64,
        game_id: &str,
    ) -> SessionCredentials {
        crate::contract::derive_credentials(
            access_token,
            refresh_token,
            expires_in_secs,
            game_id,
            self.clock_skew_grace_ms,
            self.default_refresh_lifetime_ms,
        )
    }
}

impl BackendAuthClient {
    /// Perform a username/password login against the backend.
    async fn login_async(
        &self,
        request: &LoginRequest,
        game_id: &str,
    ) -> Result<AuthSuccess, SessionError> {
        let request = self.build_login_request(request);
        let body = serde_json::to_value(&request).map_err(|e| {
            SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                format!("failed to serialize login request: {e}"),
            )
        })?;

        let mut extra_headers: Vec<(&str, &str)> = Vec::new();
        if let Some(device_id) = request.device_id.as_deref() {
            extra_headers.push(("x-device-id", device_id));
        }

        let response = self
            .transport
            .post_raw_json(AUTH_LOGIN_PATH, &body, &extra_headers, false, None, None)
            .await
            .map_err(map_transport_error)?;

        let login: LoginResponse = serde_json::from_value(response).map_err(|e| {
            SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                format!("login response does not match backend contract: {e}"),
            )
        })?;

        if login.access_token.is_empty() || login.refresh_token.is_empty() {
            return Err(SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                "login response missing access_token or refresh_token",
            ));
        }

        if login.requires_otp {
            return Err(SessionError::new(
                SessionErrorCode::AuthenticationFailed,
                "login requires OTP verification which the SDK does not yet support",
            ));
        }

        let credentials = self.derive_credentials(
            login.access_token,
            login.refresh_token,
            login.expires_in,
            game_id,
        );

        Ok(AuthSuccess {
            credentials,
            requires_otp: false,
            user: login.user,
            message: login.message,
        })
    }

    /// Rotate tokens using a refresh token.
    async fn refresh_async(
        &self,
        refresh_token: &str,
        game_id: &str,
    ) -> Result<SessionCredentials, SessionError> {
        if refresh_token.is_empty() {
            return Err(SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                "refresh token is empty",
            ));
        }

        let body = serde_json::json!({});
        let extra_headers: Vec<(&str, &str)> = vec![("x-refresh-token", refresh_token)];

        let response = self
            .transport
            .post_raw_json(AUTH_VALIDATE_PATH, &body, &extra_headers, false, None, None)
            .await
            .map_err(map_transport_error)?;

        let refresh: RefreshResponse = serde_json::from_value(response).map_err(|e| {
            SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                format!("refresh response does not match backend contract: {e}"),
            )
        })?;

        if refresh.access_token.is_empty() || refresh.refresh_token.is_empty() {
            return Err(SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                "refresh response missing access_token or refresh_token",
            ));
        }

        Ok(self.derive_credentials(
            refresh.access_token,
            refresh.refresh_token,
            refresh.expires_in,
            game_id,
        ))
    }

    /// Revoke the server-side session.
    async fn logout_async(
        &self,
        access_token: &str,
        device_id: Option<&str>,
    ) -> Result<(), SessionError> {
        let body = serde_json::json!({ "device_id": device_id.unwrap_or("") });
        let bearer = if access_token.is_empty() {
            None
        } else {
            Some(format!("Bearer {access_token}"))
        };
        let extra_headers: Vec<(&str, &str)> = bearer
            .as_deref()
            .map_or_else(Vec::new, |value| vec![("authorization", value)]);

        self.transport
            .post_raw_json(AUTH_LOGOUT_PATH, &body, &extra_headers, false, None, None)
            .await
            .map_err(map_transport_error)?;
        Ok(())
    }
}

impl Authenticator for BackendAuthClient {
    fn login<'a>(
        &'a self,
        request: &'a LoginRequest,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<AuthSuccess, SessionError>> + Send + 'a>> {
        Box::pin(self.login_async(request, game_id))
    }

    fn refresh<'a>(
        &'a self,
        refresh_token: &'a str,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<SessionCredentials, SessionError>> + Send + 'a>> {
        Box::pin(self.refresh_async(refresh_token, game_id))
    }

    fn logout<'a>(
        &'a self,
        access_token: &'a str,
        device_id: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<(), SessionError>> + Send + 'a>> {
        Box::pin(self.logout_async(access_token, device_id))
    }
}

/// Client-side default device metadata applied to every auth request.
#[derive(Debug, Clone, Default)]
pub struct AuthDefaults {
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub location: Option<String>,
    pub one_click: bool,
}

/// Synchronous adapter so the real backend can back
/// [`crate::refresh::TokenRefresher`]. It owns a dedicated current-thread
/// runtime so it can block on async transport calls from any caller thread.
pub struct BackendTokenRefresher {
    auth: Arc<dyn Authenticator>,
    runtime: Arc<tokio::runtime::Runtime>,
}

impl BackendTokenRefresher {
    /// Create a refresher over an authenticator, building a dedicated runtime.
    ///
    /// # Errors
    ///
    /// Returns an error when the internal blocking runtime cannot be built.
    pub fn new(auth: Arc<dyn Authenticator>) -> Result<Self, SessionError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| {
                SessionError::new(
                    SessionErrorCode::RefreshFailedTransient,
                    format!("failed to build blocking runtime: {e}"),
                )
            })?;
        Ok(Self {
            auth,
            runtime: Arc::new(runtime),
        })
    }
}

impl crate::refresh::TokenRefresher for BackendTokenRefresher {
    fn refresh_token(
        &self,
        refresh_token: &str,
        game_id: &str,
    ) -> Result<SessionCredentials, SessionError> {
        self.runtime
            .block_on(self.auth.refresh(refresh_token, game_id))
    }
}

/// Map transport failures onto session error codes.
fn map_transport_error(e: TransportError) -> SessionError {
    let code = match e.code {
        TransportErrorCode::AuthenticationRequired | TransportErrorCode::AuthorizationForbidden => {
            SessionErrorCode::AuthenticationFailed
        }
        TransportErrorCode::RateLimitExceeded
        | TransportErrorCode::RequestTimeout
        | TransportErrorCode::ConnectionFailed
        | TransportErrorCode::RequestCancelled => SessionErrorCode::RefreshFailedTransient,
        _ => SessionErrorCode::RefreshFailed,
    };
    SessionError::new(code, e.message).with_source("transport")
}
