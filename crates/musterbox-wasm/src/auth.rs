//! Browser authentication client.
//!
//! This is the WebAssembly counterpart of the native
//! [`musterbox_session::auth::BackendAuthClient`]. It implements the same
//! verified backend auth contract ([`musterbox_session::contract`]) and the
//! same credential-derivation rules, but performs HTTP through the platform
//! [`HttpTransport`] trait (browser `fetch`) instead of `reqwest`. No business
//! logic is duplicated — the contract module is the single source of truth.

use std::sync::Arc;

use musterbox_session::contract::{
    AUTH_LOGIN_PATH, AUTH_LOGOUT_PATH, AUTH_VALIDATE_PATH, AuthSuccess,
    DEFAULT_REFRESH_TOKEN_LIFETIME_MS, LoginRequest, LoginResponse, RefreshResponse,
    derive_credentials,
};
use musterbox_session::{SessionCredentials, SessionError, SessionErrorCode};

use crate::platform::{HttpRequest, HttpResponse, HttpTransport};

/// Default device metadata applied to every auth request.
#[derive(Debug, Clone, Default)]
pub struct BrowserAuthDefaults {
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub device_os: Option<String>,
    pub location: Option<String>,
    pub one_click: bool,
}

/// Real browser [`Authenticator`]-equivalent backed by the MusterBox HTTP API.
pub struct BrowserAuthClient {
    http: Arc<dyn HttpTransport>,
    base_url: String,
    clock_skew_grace_ms: u64,
    default_refresh_lifetime_ms: u64,
    defaults: BrowserAuthDefaults,
}

impl BrowserAuthClient {
    /// Create a client over a platform HTTP transport.
    #[must_use]
    pub fn new(
        http: Arc<dyn HttpTransport>,
        base_url: impl Into<String>,
        clock_skew_grace_ms: u64,
    ) -> Self {
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            clock_skew_grace_ms,
            default_refresh_lifetime_ms: DEFAULT_REFRESH_TOKEN_LIFETIME_MS,
            defaults: BrowserAuthDefaults::default(),
        }
    }

    /// Apply default device metadata merged into every login request.
    #[must_use]
    pub fn with_defaults(mut self, defaults: BrowserAuthDefaults) -> Self {
        self.defaults = defaults;
        self
    }

    /// Override the default refresh-token lifetime fallback.
    #[must_use]
    pub fn with_refresh_lifetime(mut self, lifetime_ms: u64) -> Self {
        self.default_refresh_lifetime_ms = lifetime_ms;
        self
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn build_login_request(&self, request: &LoginRequest) -> LoginRequest {
        let mut out = request.clone();
        if out.one_click.is_none() {
            out.one_click = Some(self.defaults.one_click);
        }
        if out.device_id.is_none() {
            out.device_id.clone_from(&self.defaults.device_id);
        }
        if out.device_name.is_none() {
            out.device_name.clone_from(&self.defaults.device_name);
        }
        if out.device_os.is_none() {
            out.device_os.clone_from(&self.defaults.device_os);
        }
        if out.location.is_none() {
            out.location.clone_from(&self.defaults.location);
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
        derive_credentials(
            access_token,
            refresh_token,
            expires_in_secs,
            game_id,
            self.clock_skew_grace_ms,
            self.default_refresh_lifetime_ms,
        )
    }

    async fn post(
        &self,
        path: &str,
        body: serde_json::Value,
        headers: &[(&str, &str)],
        timeout_ms: u64,
    ) -> Result<HttpResponse, SessionError> {
        let request = HttpRequest {
            url: self.endpoint(path),
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            body,
            timeout_ms,
        };
        let response = self.http.post_json(&request).await.map_err(|message| {
            SessionError::new(SessionErrorCode::RefreshFailedTransient, message)
                .with_source("transport")
        })?;
        if response.is_success() {
            return Ok(response);
        }
        // Non-2xx: map the status onto the session taxonomy.
        let status = response.status;
        let message = response
            .json()
            .ok()
            .and_then(|body| {
                body.get("message")
                    .and_then(|m| m.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("backend rejected request (HTTP {status})"));
        let code = match status {
            401 | 403 => SessionErrorCode::AuthenticationFailed,
            429 => SessionErrorCode::RefreshFailedTransient,
            408 | 502 | 503 | 504 => SessionErrorCode::RefreshFailedTransient,
            _ => SessionErrorCode::RefreshFailed,
        };
        Err(SessionError::new(code, message).with_source("transport"))
    }

    /// Perform a username/password login against the backend.
    pub async fn login(
        &self,
        request: &LoginRequest,
        game_id: &str,
        timeout_ms: u64,
    ) -> Result<AuthSuccess, SessionError> {
        let request = self.build_login_request(request);
        let body = serde_json::to_value(&request).map_err(|e| {
            SessionError::new(
                SessionErrorCode::InvalidCredentialFormat,
                format!("failed to serialize login request: {e}"),
            )
        })?;

        let extra_headers: Vec<(&str, &str)> = request
            .device_id
            .as_deref()
            .map_or_else(Vec::new, |id| vec![("x-device-id", id)]);

        let response = self
            .post(AUTH_LOGIN_PATH, body, &extra_headers, timeout_ms)
            .await?;
        let login: LoginResponse = serde_json::from_slice(&response.body).map_err(|e| {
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
    pub async fn refresh(
        &self,
        refresh_token: &str,
        game_id: &str,
        timeout_ms: u64,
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
            .post(AUTH_VALIDATE_PATH, body, &extra_headers, timeout_ms)
            .await?;
        let refresh: RefreshResponse = serde_json::from_slice(&response.body).map_err(|e| {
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
    pub async fn logout(
        &self,
        access_token: &str,
        device_id: Option<&str>,
        timeout_ms: u64,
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

        self.post(AUTH_LOGOUT_PATH, body, &extra_headers, timeout_ms)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{HttpRequest, HttpResponse};

    /// A scriptable test transport that serves canned responses by URL.
    struct ScriptedTransport {
        responses: std::sync::Mutex<std::collections::HashMap<String, HttpResponse>>,
        calls: std::sync::Mutex<Vec<HttpRequest>>,
    }

    impl ScriptedTransport {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                responses: std::sync::Mutex::new(std::collections::HashMap::new()),
                calls: std::sync::Mutex::new(Vec::new()),
            })
        }

        fn on(&self, path: &str, response: HttpResponse) {
            self.responses
                .lock()
                .unwrap()
                .insert(path.to_string(), response);
        }

        fn calls(&self) -> Vec<HttpRequest> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl HttpTransport for ScriptedTransport {
        fn post_json<'a>(
            &'a self,
            request: &'a HttpRequest,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<HttpResponse, String>> + 'a>>
        {
            Box::pin(async move {
                self.calls.lock().unwrap().push(request.clone());
                self.responses
                    .lock()
                    .unwrap()
                    .get(&request.url)
                    .cloned()
                    .ok_or_else(|| format!("no canned response for {}", request.url))
            })
        }
    }

    fn json_response(status: u16, value: serde_json::Value) -> HttpResponse {
        HttpResponse {
            status,
            body: serde_json::to_vec(&value).unwrap(),
        }
    }

    fn sample_client() -> (Arc<ScriptedTransport>, BrowserAuthClient) {
        let transport = ScriptedTransport::new();
        let client = BrowserAuthClient::new(
            Arc::clone(&transport) as Arc<dyn HttpTransport>,
            "https://api.musterbox.com/api/v1",
            0,
        );
        (transport, client)
    }

    #[test]
    fn login_derives_credentials_from_response() {
        let (transport, client) = sample_client();
        transport.on(
            "https://api.musterbox.com/api/v1/user/login",
            json_response(
                200,
                serde_json::json!({
                    "message": "Login successful",
                    "accessToken": "a.b.c",
                    "refreshToken": "r.s.t",
                    "expiresIn": 3600,
                    "user": { "id": "u1" },
                    "requiresOTP": false,
                }),
            ),
        );

        let success = pollster::block_on(client.login(
            &LoginRequest::new("player@example.com", "hunter2"),
            "game-1",
            10_000,
        ))
        .unwrap();
        assert!(!success.requires_otp);
        assert_eq!(success.credentials.access_token, "a.b.c");
        assert_eq!(success.credentials.game_id, "game-1");
        assert_eq!(
            success.credentials.access_token_expires_at_ms,
            success.credentials.issued_at_ms + 3_600_000
        );

        let calls = transport.calls();
        assert_eq!(calls.len(), 1);
        let request = &calls[0];
        assert!(request.url.ends_with("/user/login"));
        assert_eq!(request.body["identifier"], "player@example.com");
        assert_eq!(request.body["password"], "hunter2");
    }

    #[test]
    fn login_sends_device_id_header_and_one_click_default() {
        let (transport, client) = sample_client();
        let client = client.with_defaults(BrowserAuthDefaults {
            device_id: Some("dev-42".into()),
            one_click: true,
            ..BrowserAuthDefaults::default()
        });
        transport.on(
            "https://api.musterbox.com/api/v1/user/login",
            json_response(
                200,
                serde_json::json!({
                    "accessToken": "a",
                    "refreshToken": "r",
                    "expiresIn": 60,
                    "user": {},
                    "requiresOTP": false,
                }),
            ),
        );

        pollster::block_on(client.login(&LoginRequest::new("p", "w"), "game-1", 10_000)).unwrap();

        let calls = transport.calls();
        let request = &calls[0];
        assert!(
            request
                .headers
                .iter()
                .any(|(k, v)| { k.eq_ignore_ascii_case("x-device-id") && v == "dev-42" })
        );
        assert_eq!(request.body["oneClick"], true);
        assert_eq!(request.body["device_id"], "dev-42");
    }

    #[test]
    fn login_rejects_otp_requirement() {
        let (transport, client) = sample_client();
        transport.on(
            "https://api.musterbox.com/api/v1/user/login",
            json_response(
                200,
                serde_json::json!({
                    "accessToken": "a",
                    "refreshToken": "r",
                    "expiresIn": 60,
                    "user": {},
                    "requiresOTP": true,
                }),
            ),
        );
        let result =
            pollster::block_on(client.login(&LoginRequest::new("p", "w"), "game-1", 10_000));
        assert_eq!(
            result.unwrap_err().code,
            SessionErrorCode::AuthenticationFailed
        );
    }

    #[test]
    fn refresh_rotates_tokens() {
        let (transport, client) = sample_client();
        transport.on(
            "https://api.musterbox.com/api/v1/auth/validate",
            json_response(
                200,
                serde_json::json!({
                    "accessToken": "new-access",
                    "refreshToken": "new-refresh",
                    "expiresIn": 1800,
                }),
            ),
        );
        let creds = pollster::block_on(client.refresh("old-refresh", "game-1", 10_000)).unwrap();
        assert_eq!(creds.access_token, "new-access");
        assert_eq!(creds.game_id, "game-1");

        let calls = transport.calls();
        let request = &calls[0];
        assert!(request.url.ends_with("/auth/validate"));
        assert!(
            request
                .headers
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("x-refresh-token") && v == "old-refresh")
        );
    }

    #[test]
    fn refresh_empty_token_fails() {
        let (_, client) = sample_client();
        let result = pollster::block_on(client.refresh("", "game-1", 10_000));
        assert_eq!(
            result.unwrap_err().code,
            SessionErrorCode::InvalidCredentialFormat
        );
    }

    #[test]
    fn logout_revokes_with_bearer() {
        let (transport, client) = sample_client();
        transport.on(
            "https://api.musterbox.com/api/v1/user/s/logout",
            json_response(200, serde_json::json!({})),
        );
        pollster::block_on(client.logout("access-token", Some("dev-1"), 10_000)).unwrap();
        let calls = transport.calls();
        let request = &calls[0];
        assert!(request.url.ends_with("/user/s/logout"));
        assert!(request.headers.iter().any(|(k, v)| {
            k.eq_ignore_ascii_case("authorization") && v == "Bearer access-token"
        }));
    }

    #[test]
    fn backend_401_maps_to_authentication_failed() {
        let (transport, client) = sample_client();
        transport.on(
            "https://api.musterbox.com/api/v1/user/login",
            json_response(401, serde_json::json!({ "message": "bad credentials" })),
        );
        let result =
            pollster::block_on(client.login(&LoginRequest::new("p", "w"), "game-1", 10_000));
        assert_eq!(
            result.unwrap_err().code,
            SessionErrorCode::AuthenticationFailed
        );
    }

    #[test]
    fn transport_error_maps_to_transient() {
        let transport = ScriptedTransport::new();
        let client = BrowserAuthClient::new(
            Arc::clone(&transport) as Arc<dyn HttpTransport>,
            "https://api.musterbox.com/api/v1",
            0,
        );
        let result =
            pollster::block_on(client.login(&LoginRequest::new("p", "w"), "game-1", 10_000));
        assert_eq!(
            result.unwrap_err().code,
            SessionErrorCode::RefreshFailedTransient
        );
    }
}
