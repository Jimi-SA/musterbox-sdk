use std::sync::Arc;
use std::time::Duration;

use musterbox_config::{TransportConfig, ValidatedConfig};
use musterbox_runtime::cancel::CancellationToken;

use crate::correlation::CorrelationId;
use crate::endpoint::EndpointResolver;
use crate::error::{Retryability, TransportError, TransportErrorCode};
use crate::idempotency::{IdempotencyKey, IdempotencyTracker};
use crate::message::{ParsedProtocolMessage, ValidatedProtocolMessage};
use crate::redact;
use crate::retry::{RetryDecision, RetryPolicy, RetryState};

pub struct ControlPlaneClient {
    inner: Arc<ControlPlaneClientInner>,
}

impl std::fmt::Debug for ControlPlaneClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlPlaneClient")
            .field("request_timeout", &self.inner.request_timeout)
            .field("connect_timeout", &self.inner.connect_timeout)
            .finish()
    }
}

impl Clone for ControlPlaneClient {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

struct ControlPlaneClientInner {
    http: reqwest::Client,
    resolver: Box<dyn EndpointResolver>,
    retry_policy: RetryPolicy,
    idempotency: IdempotencyTracker,
    request_timeout: Duration,
    connect_timeout: Duration,
}

impl ControlPlaneClient {
    pub fn new(
        resolver: Box<dyn EndpointResolver>,
        config: &TransportConfig,
    ) -> Result<Self, TransportError> {
        let connect_timeout = Duration::from_millis(config.connect_timeout_ms);
        let request_timeout = Duration::from_millis(config.request_timeout_ms);

        let http = reqwest::Client::builder()
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .user_agent(Self::user_agent())
            .default_headers(Self::default_headers())
            .use_rustls_tls()
            .build()
            .map_err(|e| {
                TransportError::new(
                    TransportErrorCode::ConnectionFailed,
                    format!("failed to build HTTP client: {}", e),
                )
            })?;

        let retry_policy = RetryPolicy::from_config(config);

        Ok(Self {
            inner: Arc::new(ControlPlaneClientInner {
                http,
                resolver,
                retry_policy,
                idempotency: IdempotencyTracker::new(),
                request_timeout,
                connect_timeout,
            }),
        })
    }

    pub fn from_validated_config(
        config: &ValidatedConfig,
        resolver: Box<dyn EndpointResolver>,
    ) -> Result<Self, TransportError> {
        Self::new(resolver, &config.inner().transport)
    }

    pub fn user_agent() -> String {
        let sdk_ver = musterbox_core::SdkVersion::current();
        format!(
            "MusterBox-SDK/{} (Rust; protocol {})",
            sdk_ver.semver, sdk_ver.protocol_version,
        )
    }

    fn default_headers() -> reqwest::header::HeaderMap {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::ACCEPT,
            reqwest::header::HeaderValue::from_static("application/json"),
        );
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            reqwest::header::HeaderValue::from_static("application/json"),
        );
        headers
    }

    pub async fn send_request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&impl serde::Serialize>,
        idempotent: bool,
        cancel: Option<CancellationToken>,
        correlation_id: Option<CorrelationId>,
    ) -> Result<ValidatedProtocolMessage, TransportError> {
        let correlation_id = correlation_id.unwrap_or_default();
        self.run_with_retry(
            method.clone(),
            path,
            idempotent,
            cancel,
            correlation_id,
            move |url, idempotency_key, cid| {
                let method = method.clone();
                async move {
                    self.execute_single(method, &url, body, idempotency_key, cid)
                        .await
                }
            },
        )
        .await
    }

    /// Perform a `GET` against a control-plane path with no request body.
    ///
    /// Convenience over [`Self::send_request`] so callers do not need to name
    /// an HTTP client dependency themselves (the SDK core owns all networking).
    pub async fn get(
        &self,
        path: &str,
        cancel: Option<CancellationToken>,
        correlation_id: Option<CorrelationId>,
    ) -> Result<ValidatedProtocolMessage, TransportError> {
        self.send_request(
            reqwest::Method::GET,
            path,
            None::<&serde_json::Value>,
            false,
            cancel,
            correlation_id,
        )
        .await
    }

    /// Perform a raw JSON `POST` to a control-plane path.
    ///
    /// Unlike [`Self::send_request`], the response is returned as a raw JSON
    /// value instead of being validated against the protocol envelope. This is
    /// used by the authentication client, which talks to backend services that
    /// return plain JSON (e.g. `{ "access_token": "...", ... }`).
    ///
    /// `extra_headers` are applied to every attempt and may be used to send
    /// device metadata or bearer tokens (e.g. refresh/logout).
    pub async fn post_raw_json(
        &self,
        path: &str,
        body: &serde_json::Value,
        extra_headers: &[(&str, &str)],
        idempotent: bool,
        cancel: Option<CancellationToken>,
        correlation_id: Option<CorrelationId>,
    ) -> Result<serde_json::Value, TransportError> {
        let correlation_id = correlation_id.unwrap_or_default();
        let headers: Vec<(String, String)> = extra_headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self.run_with_retry(
            reqwest::Method::POST,
            path,
            idempotent,
            cancel,
            correlation_id,
            move |url, idempotency_key, cid| {
                let headers = headers.clone();
                async move {
                    self.execute_single_raw_json(&url, body, &headers, idempotency_key, cid)
                        .await
                }
            },
        )
        .await
    }

    /// Perform a raw JSON `POST` to a control-plane path and return the raw
    /// HTTP status plus the parsed response body for both success and error
    /// statuses.
    ///
    /// Unlike [`Self::post_raw_json`] this never retries and never turns an
    /// HTTP error status into an error result — the caller owns the status
    /// semantics. It exists for backend surfaces with one-time-use or
    /// audit-style semantics (secure-purchase PIN verify, security-event
    /// reporting) where retrying is wrong. Transport-level failures (connect,
    /// timeout) still surface as `Err`.
    pub async fn post_raw_json_raw_response(
        &self,
        path: &str,
        body: &serde_json::Value,
        extra_headers: &[(&str, &str)],
        correlation_id: Option<CorrelationId>,
    ) -> Result<(reqwest::StatusCode, serde_json::Value), TransportError> {
        let correlation_id = correlation_id.unwrap_or_default();
        let headers: Vec<(String, String)> = extra_headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let url = self.inner.resolver.resolve_control_plane_url(path)?;
        let (status, response_bytes, _response_headers) = self
            .send_raw_json_once(&url, body, &headers, None, correlation_id)
            .await?;
        let json = if response_bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&response_bytes).unwrap_or_else(|_| {
                serde_json::Value::String(String::from_utf8_lossy(&response_bytes).into_owned())
            })
        };
        Ok((status, json))
    }

    async fn run_with_retry<T, F, Fut>(
        &self,
        method: reqwest::Method,
        path: &str,
        idempotent: bool,
        cancel: Option<CancellationToken>,
        correlation_id: CorrelationId,
        attempt: F,
    ) -> Result<T, TransportError>
    where
        F: Fn(String, Option<IdempotencyKey>, CorrelationId) -> Fut,
        Fut: std::future::Future<Output = Result<T, TransportError>>,
    {
        let url = self.inner.resolver.resolve_control_plane_url(path)?;

        let idempotency_key = if idempotent {
            let key = self.inner.idempotency.get_or_create_key(path);
            Some(key)
        } else {
            None
        };

        let span = tracing::info_span!(
            "http_request",
            correlation_id = %correlation_id,
            method = %method,
            path = %path,
            idempotent = %idempotent,
        );
        let _guard = span.enter();

        let mut state = RetryState::new(self.inner.retry_policy.clone());

        loop {
            if let Some(ref cancel) = cancel {
                if cancel.is_cancelled() {
                    return Err(TransportError::new(
                        TransportErrorCode::RequestCancelled,
                        "request cancelled",
                    )
                    .with_correlation(correlation_id.into_uuid()));
                }
            }

            tracing::info!(
                correlation_id = %correlation_id,
                method = %method,
                path = %path,
                attempt = state.attempt() + 1,
                "sending request"
            );

            let result = attempt(url.clone(), idempotency_key, correlation_id).await;

            match result {
                Ok(response) => {
                    tracing::info!(
                        correlation_id = %correlation_id,
                        method = %method,
                        path = %path,
                        "request succeeded"
                    );
                    return Ok(response);
                }
                Err(e) => {
                    tracing::warn!(
                        correlation_id = %correlation_id,
                        method = %method,
                        path = %path,
                        error_code = %e.code_str(),
                        attempt = state.attempt() + 1,
                        "request failed"
                    );

                    match state.evaluate(e) {
                        RetryDecision::DoNotRetry(err) => {
                            tracing::error!(
                                correlation_id = %correlation_id,
                                method = %method,
                                path = %path,
                                error_code = %err.code_str(),
                                "request failed, not retrying"
                            );
                            return Err(err);
                        }
                        RetryDecision::RetryAfterDelay(delay) => {
                            let delay = if delay.is_zero() {
                                state.next_delay()
                            } else {
                                delay
                            };
                            tracing::info!(
                                retry_delay_ms = delay.as_millis(),
                                "retrying after delay"
                            );
                            tokio::time::sleep(delay).await;
                        }
                    }
                }
            }
        }
    }

    async fn execute_single_raw_json(
        &self,
        url: &str,
        body: &serde_json::Value,
        extra_headers: &[(String, String)],
        idempotency_key: Option<IdempotencyKey>,
        correlation_id: CorrelationId,
    ) -> Result<serde_json::Value, TransportError> {
        let (status, response_bytes, response_headers) = self
            .send_raw_json_once(url, body, extra_headers, idempotency_key, correlation_id)
            .await?;

        if status.is_success() {
            let json: serde_json::Value = serde_json::from_slice(&response_bytes).map_err(|e| {
                TransportError::new(
                    TransportErrorCode::InvalidResponseFormat,
                    format!("response is not valid JSON: {}", e),
                )
                .with_correlation(correlation_id.into_uuid())
            })?;
            Ok(json)
        } else {
            let retryability = status_retryability(status, &response_headers);
            let error = make_status_error(status, &response_bytes, retryability);
            Err(error.with_correlation(correlation_id.into_uuid()))
        }
    }

    /// Shared single-shot raw JSON POST. Sends one request and returns the
    /// raw HTTP status, response bytes and response headers; transport-level
    /// failures (connect, timeout) surface as `Err`. HTTP error statuses are
    /// deliberately *not* converted to `Err` here so callers can choose how
    /// to interpret them.
    async fn send_raw_json_once(
        &self,
        url: &str,
        body: &serde_json::Value,
        extra_headers: &[(String, String)],
        idempotency_key: Option<IdempotencyKey>,
        correlation_id: CorrelationId,
    ) -> Result<(reqwest::StatusCode, Vec<u8>, reqwest::header::HeaderMap), TransportError> {
        let mut req = self.inner.http.request(reqwest::Method::POST, url);

        req = req.header("Correlation-Id", correlation_id.to_string());

        if let Some(key) = idempotency_key {
            req = req.header("Idempotency-Key", key.to_string());
        }

        for (name, value) in extra_headers {
            req = req.header(name.as_str(), value.as_str());
        }

        let redacted = redact::redact_json_body(body);
        tracing::debug!(
            correlation_id = %correlation_id,
            body = %serde_json::to_string(&redacted).unwrap_or_default(),
            "raw json request body"
        );
        req = req.json(body);

        let response = req
            .send()
            .await
            .map_err(|e| TransportError::from(e).with_correlation(correlation_id.into_uuid()))?;

        let status = response.status();
        let response_headers = response.headers().clone();
        let response_bytes = response.bytes().await.map_err(|e| {
            TransportError::new(
                TransportErrorCode::ConnectionFailed,
                format!("failed to read response body: {}", e),
            )
            .with_correlation(correlation_id.into_uuid())
        })?;

        for (name, value) in &response_headers {
            let safe_value =
                redact::redact_header_value(name.as_str(), value.to_str().unwrap_or(""));
            tracing::debug!(
                correlation_id = %correlation_id,
                header = %name.as_str(),
                value = %safe_value,
                "response header"
            );
        }

        Ok((status, response_bytes.to_vec(), response_headers))
    }

    async fn execute_single(
        &self,
        method: reqwest::Method,
        url: &str,
        body: Option<&impl serde::Serialize>,
        idempotency_key: Option<IdempotencyKey>,
        correlation_id: CorrelationId,
    ) -> Result<ValidatedProtocolMessage, TransportError> {
        let mut req = self.inner.http.request(method.clone(), url);

        req = req.header("Correlation-Id", correlation_id.to_string());

        if let Some(key) = idempotency_key {
            req = req.header("Idempotency-Key", key.to_string());
        }

        let _body_value = if let Some(body) = body {
            let val = serde_json::to_value(body).map_err(|e| {
                TransportError::new(
                    TransportErrorCode::InvalidResponseFormat,
                    format!("failed to serialize request body: {}", e),
                )
            })?;
            if redact::should_redact_body(&method) {
                let redacted = redact::redact_json_body(&val);
                tracing::debug!(
                    correlation_id = %correlation_id,
                    method = %method,
                    body = %serde_json::to_string(&redacted).unwrap_or_default(),
                    "request body"
                );
            }
            req = req.json(&val);
            Some(val)
        } else {
            None
        };

        let response = req
            .send()
            .await
            .map_err(|e| TransportError::from(e).with_correlation(correlation_id.into_uuid()))?;

        let status = response.status();
        let response_headers = response.headers().clone();
        let response_bytes = response.bytes().await.map_err(|e| {
            TransportError::new(
                TransportErrorCode::ConnectionFailed,
                format!("failed to read response body: {}", e),
            )
            .with_correlation(correlation_id.into_uuid())
        })?;

        for (name, value) in &response_headers {
            let safe_value =
                redact::redact_header_value(name.as_str(), value.to_str().unwrap_or(""));
            tracing::debug!(
                correlation_id = %correlation_id,
                header = %name.as_str(),
                value = %safe_value,
                "response header"
            );
        }

        if status.is_success() {
            let json: serde_json::Value = serde_json::from_slice(&response_bytes).map_err(|e| {
                TransportError::new(
                    TransportErrorCode::InvalidResponseFormat,
                    format!("response is not valid JSON: {}", e),
                )
                .with_correlation(correlation_id.into_uuid())
            })?;

            let parsed = ParsedProtocolMessage::from_json(&json)?;

            if !parsed
                .protocol_version
                .is_compatible_with(musterbox_protocol::version::ProtocolVersion::CURRENT)
            {
                return Err(TransportError::new(
                    TransportErrorCode::ProtocolVersionMismatch,
                    format!(
                        "incompatible protocol version: got {}.{}, expected {}.{}",
                        parsed.protocol_version.major,
                        parsed.protocol_version.minor,
                        musterbox_protocol::version::ProtocolVersion::CURRENT.major,
                        musterbox_protocol::version::ProtocolVersion::CURRENT.minor,
                    ),
                )
                .with_correlation(correlation_id.into_uuid()));
            }

            let validated = parsed.validate().map_err(|errors| {
                TransportError::new(
                    TransportErrorCode::InvalidResponseFormat,
                    format!(
                        "protocol validation failed: {}",
                        errors
                            .iter()
                            .map(|e| format!("{}: {}", e.path, e.message))
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                )
                .with_correlation(correlation_id.into_uuid())
            })?;

            Ok(validated)
        } else {
            let retryability = status_retryability(status, &response_headers);
            let error = make_status_error(status, &response_bytes, retryability);
            Err(error.with_correlation(correlation_id.into_uuid()))
        }
    }

    pub fn idempotency_tracker(&self) -> &IdempotencyTracker {
        &self.inner.idempotency
    }

    pub fn endpoint_resolver(&self) -> &dyn EndpointResolver {
        &*self.inner.resolver
    }

    pub fn retry_policy(&self) -> &RetryPolicy {
        &self.inner.retry_policy
    }
}

fn status_retryability(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
) -> Retryability {
    if status.is_server_error() {
        if let Some(retry_after) = parse_retry_after(headers) {
            return Retryability::RetryAfterDelay(retry_after);
        }
        return Retryability::SafeToRetry;
    }

    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        if let Some(retry_after) = parse_retry_after(headers) {
            return Retryability::RetryAfterDelay(retry_after);
        }
        if let Some(reset) = parse_rate_limit_reset(headers) {
            return Retryability::RetryAfterDelay(reset);
        }
        return Retryability::RetryAfterDelay(Duration::from_secs(1));
    }

    if status == reqwest::StatusCode::CONFLICT {
        return Retryability::DoNotRetry;
    }

    if status == reqwest::StatusCode::PAYLOAD_TOO_LARGE {
        return Retryability::DoNotRetry;
    }

    if status.is_client_error() {
        return Retryability::DoNotRetry;
    }

    Retryability::SafeToRetry
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let value = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;

    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }

    if let Ok(datetime) = httpdate::parse_http_date(value) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        let retry_at = datetime.duration_since(std::time::UNIX_EPOCH).ok()?;
        if let Some(delay) = retry_at.checked_sub(now) {
            return Some(delay);
        }
    }

    None
}

fn parse_rate_limit_reset(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    for name in &["x-ratelimit-reset", "x-rate-limit-reset", "ratelimit-reset"] {
        if let Some(value) = headers.get(*name) {
            if let Ok(seconds) = value.to_str().ok()?.parse::<u64>() {
                return Some(Duration::from_secs(seconds));
            }
        }
    }
    None
}

fn make_status_error(
    status: reqwest::StatusCode,
    body: &[u8],
    retryability: Retryability,
) -> TransportError {
    let code = match status.as_u16() {
        400 => TransportErrorCode::InvalidResponseFormat,
        401 => TransportErrorCode::AuthenticationRequired,
        403 => TransportErrorCode::AuthorizationForbidden,
        409 => TransportErrorCode::IdempotencyCollision,
        413 => TransportErrorCode::PayloadTooLarge,
        429 => TransportErrorCode::RateLimitExceeded,
        500..=599 => TransportErrorCode::ConnectionFailed,
        _ => TransportErrorCode::ConnectionFailed,
    };

    let body_text = String::from_utf8_lossy(body);
    let safe_body = redact::safe_log_body(body);

    let msg = if body_text.len() < 200 {
        format!("HTTP {}: {}", status.as_u16(), safe_body)
    } else {
        format!(
            "HTTP {}: {}",
            status.as_u16(),
            &safe_body[..200.min(safe_body.len())]
        )
    };

    TransportError {
        code,
        message: msg,
        retryable: retryability,
        correlation_id: None,
        source: None,
    }
}
