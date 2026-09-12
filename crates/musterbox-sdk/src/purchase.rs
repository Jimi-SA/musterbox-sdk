//! Secure purchase client — the SDK's *only* backend purchase surface.
//!
//! Engine adapters (Unity, Godot) and the CLI never talk to the backend for
//! purchases. They construct a [`PurchaseClient`] and drive it with business
//! data only: the client owns the HTTP transport, the bearer authentication,
//! the backend endpoint paths, the environment pre-flight decision, and the
//! response parsing. Nothing in this module invents APIs — the paths and
//! payload shapes mirror the MusterBox backend's `SecurityController`
//! (`POST /api/v1/security/pin-session`,
//! `POST /api/v1/security/pin-session/:id/verify`,
//! `POST /api/v1/security/events`).
//!
//! All methods come in async and blocking flavours. The blocking variants run
//! on the client's own current-thread runtime, so they are safe to call from
//! engine worker threads (the Godot adapter drives mint/verify from
//! `std::thread` workers). Do not call the blocking variants from inside a
//! Tokio runtime context.

use std::sync::{Arc, Mutex};

use musterbox_config::{Environment, TransportConfig};
use musterbox_session::SessionManager;
use musterbox_transport::{
    ControlPlaneClient, DefaultEndpointResolver, EndpointResolver, TransportError,
};

use crate::error::{SdkError, SdkErrorCode};
use crate::security::{
    LEVEL_COMPROMISED, LEVEL_SAFE, LEVEL_WARN, RISK_DEBUGGER_ATTACHED, RISK_DEVICE_ROOTED,
    check_environment_integrity, platform,
};

/// Backend API prefix — the NestJS global prefix. Endpoint knowledge lives
/// only here in SDK core; adapters never see a path.
const API_PREFIX: &str = "/api/v1";
const PIN_SESSION_PATH: &str = "/security/pin-session";
const VERIFY_SESSION_PATH: &str = "/security/pin-session/{id}/verify";
const SECURITY_EVENTS_PATH: &str = "/security/events";

/// A one-time PIN session minted by the backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinSession {
    pub session_id: String,
    pub session_token: String,
    pub expires_in_ms: i64,
    pub env_level: String,
}

/// Server-side PIN verification outcome.
#[derive(Debug, Clone)]
pub enum PinVerifyOutcome {
    /// PIN accepted; the payload is the full backend verify response.
    Valid { payload: serde_json::Value },
    /// PIN rejected; `locked` indicates the session is now rate-limited.
    WrongPin { locked: bool, attempts: i32 },
    /// The verify request failed (wrong session, expired, transport, ...).
    Failed { code: String, message: String },
}

/// Result of a secure-purchase pre-flight.
#[derive(Debug, Clone)]
pub enum PurchasePreflight {
    /// Environment is clean and a one-time PIN session is ready.
    Ready { session: PinSession },
    /// Environment integrity check blocked the purchase.
    Blocked { level: String, risks: Vec<String> },
}

/// Everything the secure-purchase pre-flight needs to mint a PIN session.
#[derive(Debug, Clone)]
pub struct MintRequest {
    pub item_id: String,
    pub amount: f64,
    pub purchase_id: String,
    /// Reported platform, defaults to the SDK's own [`crate::security::platform`].
    pub platform: String,
    /// Free-form device detail object forwarded in the env payload.
    pub details: serde_json::Value,
    /// Test seam: risks to force regardless of host detection. Empty in
    /// production.
    pub forced_risks: Vec<String>,
}

impl MintRequest {
    pub fn new(item_id: impl Into<String>, amount: f64, purchase_id: impl Into<String>) -> Self {
        Self {
            item_id: item_id.into(),
            amount,
            purchase_id: purchase_id.into(),
            platform: platform().to_string(),
            details: serde_json::json!({ "device": "sdk" }),
            forced_risks: Vec::new(),
        }
    }
}

/// The withdrawal the player is authorizing when a PIN is verified.
#[derive(Debug, Clone)]
pub struct VerifyRequest {
    pub amount: f64,
    pub destination_address: String,
    pub idempotency_key: String,
}

impl VerifyRequest {
    pub fn new(
        amount: f64,
        destination_address: impl Into<String>,
        idempotency_key: impl Into<String>,
    ) -> Self {
        Self {
            amount,
            destination_address: destination_address.into(),
            idempotency_key: idempotency_key.into(),
        }
    }
}

/// Where the client reads its bearer token from.
enum TokenSource {
    /// A caller-supplied token (e.g. the Godot adapter's `begin_purchase`).
    Fixed(Mutex<Option<String>>),
    /// The SDK session store — always current, refreshed on `authenticate`/
    /// `refresh_session`.
    Session(Arc<SessionManager>),
}

impl TokenSource {
    fn is_some(&self) -> bool {
        match self {
            Self::Fixed(token) => token.lock().unwrap().is_some(),
            Self::Session(_) => true,
        }
    }
}

pub struct PurchaseClient {
    inner: Arc<PurchaseClientInner>,
}

impl Clone for PurchaseClient {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl std::fmt::Debug for PurchaseClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PurchaseClient")
            .field("base_url", &self.inner.base_url)
            .field("token_present", &self.inner.token.is_some())
            .finish()
    }
}

struct PurchaseClientInner {
    transport: ControlPlaneClient,
    token: TokenSource,
    runtime: tokio::runtime::Runtime,
    base_url: String,
}

impl PurchaseClient {
    /// Build a purchase client from a caller-supplied backend root URL and an
    /// optional initial access token. The root URL may or may not already
    /// include the trailing `/api/v1` prefix; both are accepted.
    pub fn new(base_url: &str, access_token: Option<&str>) -> Result<Self, SdkError> {
        let normalized = normalize_backend_root(base_url)?;
        let transport = build_transport(&normalized)?;
        let runtime = build_runtime()?;
        Ok(Self {
            inner: Arc::new(PurchaseClientInner {
                transport,
                token: TokenSource::Fixed(Mutex::new(access_token.map(String::from))),
                runtime,
                base_url: normalized,
            }),
        })
    }

    /// Build a purchase client whose bearer token always comes from the SDK
    /// session store.
    pub fn from_session(base_url: &str, session: Arc<SessionManager>) -> Result<Self, SdkError> {
        let normalized = normalize_backend_root(base_url)?;
        let transport = build_transport(&normalized)?;
        let runtime = build_runtime()?;
        Ok(Self {
            inner: Arc::new(PurchaseClientInner {
                transport,
                token: TokenSource::Session(session),
                runtime,
                base_url: normalized,
            }),
        })
    }

    /// Replace the caller-supplied access token (`None` clears it). No-op for
    /// session-backed clients.
    pub fn set_access_token(&self, access_token: Option<&str>) {
        if let TokenSource::Fixed(token) = &self.inner.token {
            *token.lock().unwrap() = access_token.map(String::from);
        }
    }

    /// The current bearer token, or a `SessionNotAuthenticated` error.
    fn access_token(&self) -> Result<String, SdkError> {
        match &self.inner.token {
            TokenSource::Fixed(token) => {
                token
                    .lock()
                    .unwrap()
                    .clone()
                    .ok_or(SdkError::SessionNotAuthenticated {
                        code: SdkErrorCode::SessionNotAuthenticated,
                    })
            }
            TokenSource::Session(session) => session
                .access_token()
                .map_err(|e| SdkError::SessionError {
                    code: e.code,
                    message: e.message,
                })?
                .ok_or(SdkError::SessionNotAuthenticated {
                    code: SdkErrorCode::SessionNotAuthenticated,
                }),
        }
    }

    /// Blocking pre-flight: environment integrity check, then a one-time PIN
    /// session mint. See [`Self::mint_pin_session_async`].
    pub fn mint_pin_session(&self, request: &MintRequest) -> Result<PurchasePreflight, SdkError> {
        self.inner
            .runtime
            .block_on(self.mint_pin_session_async(request))
    }

    /// Pre-flight: run the environment integrity check, block (and report
    /// `ENV_COMPROMISED`) when any risk is detected, otherwise mint a one-time
    /// PIN session via `POST /api/v1/security/pin-session`.
    pub async fn mint_pin_session_async(
        &self,
        request: &MintRequest,
    ) -> Result<PurchasePreflight, SdkError> {
        let token = self.access_token()?;

        let env = check_environment_integrity();
        let mut detected: Vec<String> = env
            .risks
            .iter()
            .filter(|r| r.supported && r.detected)
            .map(|r| r.name.to_string())
            .collect();
        for forced in &request.forced_risks {
            if !detected.iter().any(|d| d == forced) {
                detected.push(forced.clone());
            }
        }

        let level = classify_env_level(&detected, env.level);

        if !detected.is_empty() {
            let details = serde_json::json!({
                "item_id": request.item_id,
                "amount": request.amount,
                "purchase_id": request.purchase_id,
                "risks": detected,
                "level": level,
            });
            let _ = self
                .report_security_event_async("ENV_COMPROMISED", details)
                .await;
            return Ok(PurchasePreflight::Blocked {
                level: level.to_string(),
                risks: detected,
            });
        }

        let env_payload = serde_json::json!({
            "risks": detected,
            "level": level,
            "platform": request.platform,
            "sdkVersion": crate::SDK_VERSION,
            "details": request.details,
            "itemId": request.item_id,
            "amount": request.amount,
        });
        let body = serde_json::json!({ "env_integrity_payload": env_payload });
        let path = format!("{API_PREFIX}{PIN_SESSION_PATH}");

        let response = self
            .inner
            .transport
            .post_raw_json(
                &path,
                &body,
                &[("Authorization", &format!("Bearer {token}"))],
                true,
                None,
                None,
            )
            .await
            .map_err(|e| transport_error(&e))?;

        let session_id = response
            .get("sessionId")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        let session_token = response
            .get("sessionToken")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_string();
        if session_id.is_empty() || session_token.is_empty() {
            return Err(SdkError::Internal {
                code: SdkErrorCode::InternalError,
                message: "pin-session response missing sessionId/sessionToken".into(),
            });
        }

        Ok(PurchasePreflight::Ready {
            session: PinSession {
                session_id,
                session_token,
                expires_in_ms: response
                    .get("expiresIn")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0),
                env_level: response
                    .get("envLevel")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(LEVEL_SAFE)
                    .to_string(),
            },
        })
    }

    /// Blocking server-side PIN verification. See [`Self::verify_pin_async`].
    pub fn verify_pin(
        &self,
        session_id: &str,
        session_token: &str,
        pin: &str,
        request: &VerifyRequest,
    ) -> Result<PinVerifyOutcome, SdkError> {
        self.inner
            .runtime
            .block_on(self.verify_pin_async(session_id, session_token, pin, request))
    }

    /// Verify a submitted PIN against a minted one-time session via
    /// `POST /api/v1/security/pin-session/:id/verify`. Single-shot: the
    /// backend consumes sessions on success and rate-limits failures, so this
    /// is never retried.
    pub async fn verify_pin_async(
        &self,
        session_id: &str,
        session_token: &str,
        pin: &str,
        request: &VerifyRequest,
    ) -> Result<PinVerifyOutcome, SdkError> {
        let token = self.access_token()?;

        let body = serde_json::json!({
            "pin": pin,
            "amount": request.amount.to_string(),
            "destinationAddress": request.destination_address,
            "idempotencyKey": request.idempotency_key,
        });
        let path = VERIFY_SESSION_PATH.replace("{id}", session_id);
        let path = format!("{API_PREFIX}{path}");
        let headers = [
            ("x-secure-session", session_token),
            ("Authorization", token.as_str()),
        ];

        let (status, parsed) = self
            .inner
            .transport
            .post_raw_json_raw_response(&path, &body, &headers, None)
            .await
            .map_err(|e| transport_error(&e))?;

        if status.is_success() {
            let valid = parsed
                .get("valid")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            if valid {
                Ok(PinVerifyOutcome::Valid { payload: parsed })
            } else {
                let locked = parsed
                    .get("locked")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let attempts = parsed
                    .get("attempt")
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0) as i32;
                Ok(PinVerifyOutcome::WrongPin { locked, attempts })
            }
        } else {
            let (code, message) = parse_verify_error(&parsed, status.as_u16());
            Ok(PinVerifyOutcome::Failed { code, message })
        }
    }

    /// Blocking security-event report. See [`Self::report_security_event_async`].
    pub fn report_security_event(
        &self,
        event_type: &str,
        details: serde_json::Value,
    ) -> Result<(), SdkError> {
        self.inner
            .runtime
            .block_on(self.report_security_event_async(event_type, details))
    }

    /// Report a security event via `POST /api/v1/security/events`
    /// (best-effort audit logging; the backend returns 202).
    pub async fn report_security_event_async(
        &self,
        event_type: &str,
        details: serde_json::Value,
    ) -> Result<(), SdkError> {
        let token = self.access_token()?;
        let body = serde_json::json!({ "event_type": event_type, "details": details });
        let path = format!("{API_PREFIX}{SECURITY_EVENTS_PATH}");
        self.inner
            .transport
            .post_raw_json_raw_response(&path, &body, &[("Authorization", token.as_str())], None)
            .await
            .map_err(|e| transport_error(&e))?;
        Ok(())
    }
}

/// Classify the environment integrity level from detected risk names.
///
/// Critical risks (`DEVICE_ROOTED`, `DEBUGGER_ATTACHED`) yield `COMPROMISED`;
/// any other risk yields `WARN`. With no detected risks the reported level
/// falls back to the raw integrity-check level.
fn classify_env_level(detected: &[String], fallback: &'static str) -> &'static str {
    if detected.is_empty() {
        fallback
    } else if detected
        .iter()
        .any(|name| name == RISK_DEVICE_ROOTED || name == RISK_DEBUGGER_ATTACHED)
    {
        LEVEL_COMPROMISED
    } else {
        LEVEL_WARN
    }
}

/// Accept a backend root URL with or without a trailing `/api/v1` prefix.
fn normalize_backend_root(base_url: &str) -> Result<String, SdkError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err(SdkError::InvalidConfig {
            code: SdkErrorCode::InvalidConfig,
            message: format!(
                "purchase base URL must start with http:// or https://, got {base_url:?}"
            ),
        });
    }
    let root = trimmed
        .strip_suffix(API_PREFIX)
        .unwrap_or(trimmed)
        .trim_end_matches('/')
        .to_string();
    Ok(root)
}

fn build_transport(base_url: &str) -> Result<ControlPlaneClient, SdkError> {
    let resolver: Box<dyn EndpointResolver> = Box::new(DefaultEndpointResolver::with_base_url(
        Environment::Local,
        base_url.to_string(),
    ));
    ControlPlaneClient::new(resolver, &TransportConfig::default()).map_err(|e| SdkError::Internal {
        code: SdkErrorCode::InternalError,
        message: format!("failed to build purchase transport: {e}"),
    })
}

fn build_runtime() -> Result<tokio::runtime::Runtime, SdkError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| SdkError::Internal {
            code: SdkErrorCode::InternalError,
            message: format!("failed to build purchase runtime: {e}"),
        })
}

fn transport_error(e: &TransportError) -> SdkError {
    SdkError::Internal {
        code: SdkErrorCode::InternalError,
        message: format!("purchase transport error: {e}"),
    }
}

/// Parse the backend's error envelope into a stable `(code, message)` pair.
/// The backend wraps errors as `{ "error": { "code", "message", "status" } }`
/// (NestJS custom exceptions) or the plain `{ "message" }` BadRequest shape.
fn parse_verify_error(parsed: &serde_json::Value, status: u16) -> (String, String) {
    let error = parsed.get("error");
    let message = error
        .and_then(|e| e.get("message"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| parsed.get("message").and_then(serde_json::Value::as_str))
        .or_else(|| parsed.as_str())
        .unwrap_or("")
        .to_string();
    let code = error
        .and_then(|e| e.get("code"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| parsed.get("code").and_then(serde_json::Value::as_str))
        .or_else(|| parsed.get("message").and_then(serde_json::Value::as_str))
        .or_else(|| {
            error
                .and_then(|e| e.get("message"))
                .and_then(serde_json::Value::as_str)
        })
        .unwrap_or("")
        .to_string();
    let code = if code.is_empty() {
        format!("VERIFY_FAILED_{status}")
    } else {
        code
    };
    (code, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn risk(name: &str) -> String {
        String::from(name)
    }

    #[test]
    fn normalize_accepts_root_with_api_v1_prefix() {
        let url = "https://mbx.example.com/api/v1/";
        assert_eq!(
            normalize_backend_root(url).unwrap(),
            "https://mbx.example.com"
        );
    }

    #[test]
    fn normalize_accepts_bare_root() {
        let url = "http://localhost:4100";
        assert_eq!(
            normalize_backend_root(url).unwrap(),
            "http://localhost:4100"
        );
    }

    #[test]
    fn normalize_strips_surrounding_whitespace_and_slashes() {
        let url = "  https://mbx.example.com/// ";
        assert_eq!(
            normalize_backend_root(url).unwrap(),
            "https://mbx.example.com"
        );
    }

    #[test]
    fn normalize_rejects_non_http() {
        let err = normalize_backend_root("ftp://mbx.example.com").unwrap_err();
        assert!(matches!(err, SdkError::InvalidConfig { .. }));
        let err = normalize_backend_root("localhost:4100").unwrap_err();
        assert!(matches!(err, SdkError::InvalidConfig { .. }));
    }

    #[test]
    fn classify_compromised_on_critical_risks() {
        assert_eq!(
            classify_env_level(
                &[risk("SCREEN_RECORDING_ACTIVE"), risk("DEVICE_ROOTED")],
                LEVEL_SAFE,
            ),
            LEVEL_COMPROMISED
        );
        assert_eq!(
            classify_env_level(&[risk("DEBUGGER_ATTACHED")], LEVEL_SAFE),
            LEVEL_COMPROMISED
        );
    }

    #[test]
    fn classify_warn_on_non_critical_risks() {
        assert_eq!(
            classify_env_level(&[risk("SCREEN_RECORDING_ACTIVE")], LEVEL_SAFE),
            LEVEL_WARN
        );
        assert_eq!(
            classify_env_level(&[risk("SUSPICIOUS_ACCESSIBILITY")], LEVEL_SAFE),
            LEVEL_WARN
        );
    }

    #[test]
    fn classify_falls_back_to_check_level_when_clean() {
        assert_eq!(classify_env_level(&[], LEVEL_SAFE), LEVEL_SAFE);
        assert_eq!(classify_env_level(&[], LEVEL_WARN), LEVEL_WARN);
    }

    #[test]
    fn classify_dedupes_no_effect() {
        assert_eq!(
            classify_env_level(&[risk("DEVICE_ROOTED"), risk("DEVICE_ROOTED")], LEVEL_SAFE),
            LEVEL_COMPROMISED
        );
    }

    #[test]
    fn parse_verify_error_nestjs_envelope() {
        let parsed = serde_json::json!({
            "error": {
                "code": "PIN_SESSION_EXPIRED",
                "message": "the one-time session has expired",
                "status": 410,
            }
        });
        let (code, message) = parse_verify_error(&parsed, 410);
        assert_eq!(code, "PIN_SESSION_EXPIRED");
        assert_eq!(message, "the one-time session has expired");
    }

    #[test]
    fn parse_verify_error_plain_message() {
        let parsed = serde_json::json!({ "message": "PIN attempts exceeded" });
        let (code, message) = parse_verify_error(&parsed, 429);
        assert_eq!(code, "PIN attempts exceeded");
        assert_eq!(message, "PIN attempts exceeded");
    }

    #[test]
    fn parse_verify_error_empty_body() {
        let (code, message) = parse_verify_error(&serde_json::Value::Null, 500);
        assert_eq!(code, "VERIFY_FAILED_500");
        assert_eq!(message, "");
    }

    #[test]
    fn mint_request_defaults_use_sdk_platform() {
        let req = MintRequest::new("item-1", 9.99, "purchase-1");
        assert_eq!(req.item_id, "item-1");
        assert!((req.amount - 9.99).abs() < f64::EPSILON);
        assert_eq!(req.purchase_id, "purchase-1");
        assert_eq!(req.platform, crate::security::platform().to_string());
        assert!(req.forced_risks.is_empty());
    }

    #[test]
    fn verify_request_builds_payload_fields() {
        let req = VerifyRequest::new(4.5, "addr-abc", "idem-1");
        assert!((req.amount - 4.5).abs() < f64::EPSILON);
        assert_eq!(req.destination_address, "addr-abc");
        assert_eq!(req.idempotency_key, "idem-1");
    }

    #[test]
    fn blocked_preflight_reports_block_without_network() {
        // A rooted risk forces the Blocked branch, which short-circuits before
        // any backend mint. The best-effort security-event report fires at a
        // dead localhost port and must not fail the purchase.
        let client = PurchaseClient::new("http://127.0.0.1:1", Some("test-token")).unwrap();
        let req = MintRequest {
            forced_risks: vec![String::from("DEVICE_ROOTED")],
            ..MintRequest::new("item-1", 1.0, "purchase-1")
        };
        let outcome = client.mint_pin_session(&req).unwrap();
        match outcome {
            PurchasePreflight::Blocked { level, risks } => {
                assert_eq!(level, LEVEL_COMPROMISED);
                assert!(risks.iter().any(|r| r == "DEVICE_ROOTED"));
            }
            PurchasePreflight::Ready { .. } => panic!("expected blocked pre-flight"),
        }
    }
}
