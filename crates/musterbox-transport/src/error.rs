use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retryability {
    SafeToRetry,
    DoNotRetry,
    RetryAfterDelay(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportErrorCode {
    RequestTimeout,
    ConnectionFailed,
    TlsHandshakeFailed,
    InvalidResponseFormat,
    ProtocolVersionMismatch,
    RateLimitExceeded,
    IdempotencyCollision,
    AuthenticationRequired,
    AuthorizationForbidden,
    PayloadTooLarge,
    RetryExhausted,
    RequestCancelled,
    EndpointResolutionFailed,
    InvalidIdempotencyKey,
}

impl std::fmt::Display for TransportErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.code())
    }
}

impl TransportErrorCode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::RequestTimeout => "MBX-HTTP-001",
            Self::ConnectionFailed => "MBX-HTTP-002",
            Self::TlsHandshakeFailed => "MBX-HTTP-003",
            Self::InvalidResponseFormat => "MBX-HTTP-004",
            Self::ProtocolVersionMismatch => "MBX-HTTP-005",
            Self::RateLimitExceeded => "MBX-HTTP-006",
            Self::IdempotencyCollision => "MBX-HTTP-007",
            Self::AuthenticationRequired => "MBX-HTTP-008",
            Self::AuthorizationForbidden => "MBX-HTTP-009",
            Self::PayloadTooLarge => "MBX-HTTP-010",
            Self::RetryExhausted => "MBX-HTTP-011",
            Self::RequestCancelled => "MBX-HTTP-012",
            Self::EndpointResolutionFailed => "MBX-HTTP-013",
            Self::InvalidIdempotencyKey => "MBX-HTTP-014",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::RequestTimeout => "Request timed out",
            Self::ConnectionFailed => "Connection refused or DNS resolution failed",
            Self::TlsHandshakeFailed => "TLS handshake failed",
            Self::InvalidResponseFormat => "Invalid response format (non-JSON when expected)",
            Self::ProtocolVersionMismatch => "Protocol version mismatch in response",
            Self::RateLimitExceeded => "Rate limit exceeded (429)",
            Self::IdempotencyCollision => "Idempotency key collision (409)",
            Self::AuthenticationRequired => "Authentication required (401)",
            Self::AuthorizationForbidden => "Authorization forbidden (403)",
            Self::PayloadTooLarge => "Payload too large (413)",
            Self::RetryExhausted => "Retry attempts exhausted",
            Self::RequestCancelled => "Request cancelled",
            Self::EndpointResolutionFailed => "Endpoint resolution failed",
            Self::InvalidIdempotencyKey => "Invalid idempotency key generation",
        }
    }

    pub fn retryability(&self) -> Retryability {
        match self {
            Self::RequestTimeout => Retryability::SafeToRetry,
            Self::ConnectionFailed => Retryability::SafeToRetry,
            Self::TlsHandshakeFailed => Retryability::SafeToRetry,
            Self::InvalidResponseFormat => Retryability::DoNotRetry,
            Self::ProtocolVersionMismatch => Retryability::DoNotRetry,
            Self::RateLimitExceeded => Retryability::RetryAfterDelay(Duration::from_secs(1)),
            Self::IdempotencyCollision => Retryability::DoNotRetry,
            Self::AuthenticationRequired => Retryability::DoNotRetry,
            Self::AuthorizationForbidden => Retryability::DoNotRetry,
            Self::PayloadTooLarge => Retryability::DoNotRetry,
            Self::RetryExhausted => Retryability::DoNotRetry,
            Self::RequestCancelled => Retryability::DoNotRetry,
            Self::EndpointResolutionFailed => Retryability::DoNotRetry,
            Self::InvalidIdempotencyKey => Retryability::DoNotRetry,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("[{code}] {message} (retry: {retryable:?})")]
pub struct TransportError {
    pub code: TransportErrorCode,
    pub message: String,
    pub retryable: Retryability,
    pub correlation_id: Option<uuid::Uuid>,
    #[source]
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl TransportError {
    pub fn new(code: TransportErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: code.retryability(),
            correlation_id: None,
            source: None,
        }
    }

    pub fn with_correlation(mut self, id: uuid::Uuid) -> Self {
        self.correlation_id = Some(id);
        self
    }

    pub fn with_source(mut self, source: impl std::error::Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    pub fn code_str(&self) -> &'static str {
        self.code.code()
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            self.retryable,
            Retryability::SafeToRetry | Retryability::RetryAfterDelay(_)
        )
    }

    pub fn retry_delay(&self) -> Option<Duration> {
        if let Retryability::RetryAfterDelay(d) = self.retryable {
            Some(d)
        } else {
            None
        }
    }
}

impl From<reqwest::Error> for TransportError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Self::new(TransportErrorCode::RequestTimeout, e.to_string())
        } else if e.is_connect() {
            Self::new(TransportErrorCode::ConnectionFailed, e.to_string())
        } else if e.is_decode() {
            Self::new(TransportErrorCode::InvalidResponseFormat, e.to_string())
        } else if e.is_builder() {
            Self::new(TransportErrorCode::EndpointResolutionFailed, e.to_string())
        } else if e.is_request() {
            Self::new(TransportErrorCode::ConnectionFailed, e.to_string())
        } else {
            Self::new(TransportErrorCode::ConnectionFailed, e.to_string())
        }
    }
}
