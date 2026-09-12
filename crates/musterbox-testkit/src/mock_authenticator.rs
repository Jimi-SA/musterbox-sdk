//! Offline [`Authenticator`] for tests and harnesses.
//!
//! The SDK owns session state and talks to a real backend in production; the
//! mock below stands in for that backend so contract tests and reference
//! examples exercise the full session lifecycle without a live stack.

use std::future::Future;
use std::pin::Pin;

use musterbox_session::{
    AuthSuccess, Authenticator, LoginRequest, SessionCredentials, SessionError,
};
use uuid::Uuid;

/// Configurable offline authenticator.
///
/// Login always succeeds (optionally requiring OTP); refresh rotates tokens;
/// logout records the revoked access token. Failures can be injected by
/// toggling the corresponding behavior flags.
#[allow(clippy::struct_excessive_bools)]
pub struct MockAuthenticator {
    /// Return `requires_otp = true` from every login.
    pub require_otp: bool,
    /// Fail login requests with a session error.
    pub fail_login: bool,
    /// Fail refresh requests with a session error.
    pub fail_refresh: bool,
    /// Fail logout requests with a session error.
    pub fail_logout: bool,
    /// Access-token lifetime in milliseconds.
    pub access_lifetime_ms: u64,
    /// Refresh-token lifetime in milliseconds.
    pub refresh_lifetime_ms: u64,
    /// Access tokens recorded via [`Self::logout`].
    pub revoked: Mutex<Vec<String>>,
}

use std::sync::Mutex;

impl Default for MockAuthenticator {
    fn default() -> Self {
        Self {
            require_otp: false,
            fail_login: false,
            fail_refresh: false,
            fail_logout: false,
            access_lifetime_ms: 300_000,
            refresh_lifetime_ms: 3_600_000,
            revoked: Mutex::new(Vec::new()),
        }
    }
}

impl MockAuthenticator {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn credentials(&self, identifier: &str, game_id: &str) -> SessionCredentials {
        SessionCredentials::new(
            format!("access:{identifier}"),
            format!("refresh:{identifier}"),
            None,
            game_id.to_string(),
            self.access_lifetime_ms,
            self.refresh_lifetime_ms,
        )
    }
}

impl Authenticator for MockAuthenticator {
    fn login<'a>(
        &'a self,
        request: &'a LoginRequest,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<AuthSuccess, SessionError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail_login {
                return Err(SessionError::new(
                    musterbox_session::SessionErrorCode::AuthenticationFailed,
                    "mock login rejected",
                ));
            }
            Ok(AuthSuccess {
                credentials: self.credentials(&request.identifier, game_id),
                requires_otp: self.require_otp,
                user: serde_json::json!({
                    "id": "mock-user",
                    "identifier": request.identifier,
                }),
                message: Some("Mock login successful".to_string()),
            })
        })
    }

    fn refresh<'a>(
        &'a self,
        refresh_token: &'a str,
        game_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<SessionCredentials, SessionError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail_refresh {
                return Err(SessionError::new(
                    musterbox_session::SessionErrorCode::RefreshFailedTransient,
                    "mock refresh rejected",
                ));
            }
            let identifier = refresh_token.strip_prefix("refresh:").unwrap_or("rotated");
            Ok(SessionCredentials::new(
                format!("access:{identifier}:rotated"),
                format!("refresh:{identifier}:rotated"),
                None,
                game_id.to_string(),
                self.access_lifetime_ms,
                self.refresh_lifetime_ms,
            ))
        })
    }

    fn logout<'a>(
        &'a self,
        access_token: &'a str,
        _device_id: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<(), SessionError>> + Send + 'a>> {
        Box::pin(async move {
            if self.fail_logout {
                return Err(SessionError::new(
                    musterbox_session::SessionErrorCode::RefreshFailedTransient,
                    "mock logout rejected",
                ));
            }
            self.revoked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(access_token.to_string());
            Ok(())
        })
    }
}

/// Deterministic credentials with a fixed session id, for golden-value tests.
#[must_use]
pub fn fixed_session_credentials(
    session_id: Uuid,
    game_id: &str,
    access_lifetime_ms: u64,
) -> SessionCredentials {
    let mut creds = SessionCredentials::new(
        "access:fixed".to_string(),
        "refresh:fixed".to_string(),
        None,
        game_id.to_string(),
        access_lifetime_ms,
        3_600_000,
    );
    creds.session_id = session_id;
    creds
}
