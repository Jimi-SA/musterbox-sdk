//! Backend authentication wire contract.
//!
//! This module is the single source of truth for the client half of the
//! verified backend auth contract. It is deliberately **platform-neutral**:
//! it contains no networking, no filesystem, and no async runtime usage, so it
//! can be shared verbatim between the native runtime (`musterbox-transport`
//! based) and the WebAssembly runtime (`musterbox-wasm`).
//!
//! The backend endpoints:
//! * `POST /user/login`       — credentials exchange, returns access/refresh
//!   tokens (camelCase: `accessToken`, `refreshToken`, `expiresIn`, `user`,
//!   `requiresOTP`).
//! * `POST /auth/validate`    — refresh-token rotation (`x-refresh-token`
//!   header, no body).
//! * `POST /user/s/logout`    — server-side session revocation (bearer access
//!   token, `{ device_id }` body).
//!
//! The client never verifies token signatures — the backend is the identity
//! owner. Token lifetime is derived from the backend `expiresIn` value and,
//! when present, from JWT `exp` claims (with clock-skew grace).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::credentials::{SessionCredentials, unix_now_ms};
use crate::jwt::decode_claims;

/// Backend login endpoint (relative to the auth API base URL).
pub const AUTH_LOGIN_PATH: &str = "/user/login";
/// Backend refresh/validate endpoint.
pub const AUTH_VALIDATE_PATH: &str = "/auth/validate";
/// Backend logout endpoint.
pub const AUTH_LOGOUT_PATH: &str = "/user/s/logout";

/// Client-side fallback refresh-token lifetime (ms) when the backend omits it
/// and the token has no decodable JWT `exp`; overestimation fails gracefully.
pub const DEFAULT_REFRESH_TOKEN_LIFETIME_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Wire-format login request. Field names follow the backend DTO exactly
/// (mixed casing: `oneClick`, `device_id`, ...).
#[derive(Debug, Clone, Serialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
    #[serde(skip_serializing_if = "Option::is_none", rename = "oneClick")]
    pub one_click: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_os: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

impl LoginRequest {
    #[must_use]
    pub fn new(identifier: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            password: password.into(),
            one_click: None,
            device_id: None,
            device_name: None,
            device_os: None,
            location: None,
        }
    }
}

/// Backend login response (camelCase on the wire).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginResponse {
    #[serde(default)]
    pub message: Option<String>,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub user: serde_json::Value,
    #[serde(default, rename = "requiresOTP")]
    pub requires_otp: bool,
}

/// Backend refresh/validate response (camelCase on the wire).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

/// Outcome of a successful login.
#[derive(Debug, Clone)]
pub struct AuthSuccess {
    /// Session credentials derived from the backend response.
    pub credentials: SessionCredentials,
    /// Whether the backend requires further (OTP) verification.
    pub requires_otp: bool,
    /// Backend user object.
    pub user: serde_json::Value,
    /// Optional backend message (e.g. "Login successful").
    pub message: Option<String>,
}

/// Derive [`SessionCredentials`] from a backend token exchange, applying
/// clock-skew grace to JWT-derived expiries.
///
/// This is the single credential-derivation path used by every platform
/// authenticator so that expiry and session-identity semantics stay identical
/// between the native and WebAssembly runtimes.
#[must_use]
pub fn derive_credentials(
    access_token: String,
    refresh_token: String,
    expires_in_secs: u64,
    game_id: &str,
    clock_skew_grace_ms: u64,
    default_refresh_lifetime_ms: u64,
) -> SessionCredentials {
    let issued_at_ms = unix_now_ms();
    let default_access_lifetime_ms = expires_in_secs.saturating_mul(1000);

    let access_claims = decode_claims(&access_token).ok();
    let access_expires_at_ms = access_claims
        .as_ref()
        .map(|c| c.access_token_expiry_ms(clock_skew_grace_ms, default_access_lifetime_ms))
        .unwrap_or_else(|| issued_at_ms.saturating_add(default_access_lifetime_ms));

    let session_id = access_claims
        .and_then(|c| c.session_id)
        .and_then(|s| Uuid::parse_str(&s).ok())
        .unwrap_or_else(Uuid::new_v4);

    let refresh_expires_at_ms = decode_claims(&refresh_token)
        .ok()
        .and_then(|c| c.exp)
        .map(|exp| exp.saturating_mul(1000).saturating_sub(clock_skew_grace_ms))
        .unwrap_or_else(|| issued_at_ms.saturating_add(default_refresh_lifetime_ms));

    SessionCredentials {
        access_token,
        refresh_token,
        resume_token: None,
        game_id: game_id.to_string(),
        session_id,
        issued_at_ms,
        access_token_expires_at_ms: access_expires_at_ms,
        refresh_token_expires_at_ms: refresh_expires_at_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_request_serializes_with_backend_field_names() {
        let request = LoginRequest::new("player@example.com", "hunter2");
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(json["identifier"], "player@example.com");
        assert_eq!(json["password"], "hunter2");
        assert!(json.get("oneClick").is_none());
    }

    #[test]
    fn login_request_with_one_click_renames_field() {
        let mut request = LoginRequest::new("player", "pw");
        request.one_click = Some(true);
        let json = serde_json::to_value(&request).unwrap();
        assert_eq!(json["oneClick"], true);
    }

    #[test]
    fn login_response_deserializes_camel_case() {
        let raw = serde_json::json!({
            "message": "Login successful",
            "accessToken": "a.b.c",
            "refreshToken": "r.s.t",
            "expiresIn": 3600,
            "user": { "id": "u1" },
            "requiresOTP": true,
        });
        let login: LoginResponse = serde_json::from_value(raw).unwrap();
        assert_eq!(login.access_token, "a.b.c");
        assert_eq!(login.expires_in, 3600);
        assert!(login.requires_otp);
    }

    #[test]
    fn login_response_missing_otp_defaults_false() {
        let raw = serde_json::json!({
            "accessToken": "a",
            "refreshToken": "r",
            "expiresIn": 60,
            "user": {},
        });
        let login: LoginResponse = serde_json::from_value(raw).unwrap();
        assert!(!login.requires_otp);
        assert!(login.message.is_none());
    }

    #[test]
    fn refresh_response_deserializes_camel_case() {
        let raw = serde_json::json!({
            "accessToken": "new-access",
            "refreshToken": "new-refresh",
            "expiresIn": 1800,
        });
        let refresh: RefreshResponse = serde_json::from_value(raw).unwrap();
        assert_eq!(refresh.access_token, "new-access");
        assert_eq!(refresh.expires_in, 1800);
    }

    #[test]
    fn derive_credentials_assigns_unique_session_id() {
        let a = derive_credentials(
            "access".into(),
            "refresh".into(),
            60,
            "game-1",
            0,
            3_600_000,
        );
        let b = derive_credentials(
            "access".into(),
            "refresh".into(),
            60,
            "game-1",
            0,
            3_600_000,
        );
        assert_ne!(a.session_id, b.session_id);
        assert_eq!(a.game_id, "game-1");
        assert_eq!(a.access_token_expires_at_ms, a.issued_at_ms + 60_000);
    }

    #[test]
    fn derive_credentials_keeps_refresh_fallback() {
        let creds = derive_credentials("a".into(), "r".into(), 60, "g", 0, 7_000);
        assert_eq!(
            creds.refresh_token_expires_at_ms,
            creds.issued_at_ms + 7_000
        );
    }
}
