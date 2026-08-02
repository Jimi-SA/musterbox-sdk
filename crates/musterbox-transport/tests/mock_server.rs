#![allow(clippy::unwrap_used, clippy::significant_drop_tightening)]

use musterbox_config::Environment;
use musterbox_transport::{
    ControlPlaneClient, DefaultEndpointResolver, EndpointResolver, TransportErrorCode,
};

fn make_client(resolver: Box<dyn EndpointResolver>) -> ControlPlaneClient {
    let config = musterbox_config::TransportConfig {
        request_timeout_ms: 5000,
        connect_timeout_ms: 1000,
        max_retry_attempts: 3,
        retry_base_delay_ms: 50,
        retry_max_delay_ms: 500,
    };
    ControlPlaneClient::new(resolver, &config).unwrap()
}

fn make_client_one_retry(resolver: Box<dyn EndpointResolver>) -> ControlPlaneClient {
    let config = musterbox_config::TransportConfig {
        request_timeout_ms: 5000,
        connect_timeout_ms: 1000,
        max_retry_attempts: 2,
        retry_base_delay_ms: 50,
        retry_max_delay_ms: 200,
    };
    ControlPlaneClient::new(resolver, &config).unwrap()
}

fn valid_response() -> serde_json::Value {
    serde_json::json!({
        "version": "1.0",
        "category": "response",
        "payload": {"status": "ok"}
    })
}

#[tokio::test]
async fn success_path() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("GET", "/v1/health")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(valid_response().to_string())
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/health",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_ok(), "expected success, got: {:?}", result.err());
    assert_eq!(result.unwrap().category(), "response");
}

#[tokio::test]
async fn rate_limit_retry() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("GET", "/v1/session")
        .with_status(429)
        .with_header("retry-after", "1")
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"rate limited"}"#)
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let config = musterbox_config::TransportConfig {
        request_timeout_ms: 5000,
        connect_timeout_ms: 1000,
        max_retry_attempts: 1,
        retry_base_delay_ms: 50,
        retry_max_delay_ms: 200,
    };
    let client = ControlPlaneClient::new(Box::new(resolver), &config).unwrap();
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/session",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().code,
        TransportErrorCode::RateLimitExceeded
    );
}

#[tokio::test]
async fn non_retryable_400() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("POST", "/v1/session")
        .with_status(400)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"bad request"}"#)
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::POST,
            "/v1/session",
            Some(&serde_json::json!({"game_id": "test"})),
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().code,
        TransportErrorCode::InvalidResponseFormat
    );
}

#[tokio::test]
async fn retry_exhausted() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("GET", "/v1/health")
        .with_status(503)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"service unavailable"}"#)
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client_one_retry(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/health",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().code,
        TransportErrorCode::ConnectionFailed
    );
}

#[tokio::test]
async fn protocol_version_mismatch() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("GET", "/v1/health")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(r#"{"version":"2.0","category":"response","payload":{"status":"ok"}}"#)
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/health",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().code,
        TransportErrorCode::ProtocolVersionMismatch
    );
}

#[tokio::test]
async fn invalid_json_response() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("GET", "/v1/health")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body("not json")
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/health",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().code,
        TransportErrorCode::InvalidResponseFormat
    );
}

#[tokio::test]
async fn idempotency_key_retry_reuse() {
    let mut server = mockito::Server::new_async().await;
    let _m = server
        .mock("PUT", "/v1/session")
        .with_status(503)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"retry later"}"#)
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client(Box::new(resolver));
    let _result = client
        .send_request(
            reqwest::Method::PUT,
            "/v1/session",
            Some(&serde_json::json!({"game_id": "test"})),
            true,
            None,
            None,
        )
        .await;

    let tracked = client.idempotency_tracker().get_key("/v1/session");
    assert!(
        tracked.is_some(),
        "idempotency key should exist for /v1/session"
    );
}

#[tokio::test]
async fn server_recovers_after_retries() {
    let mut server = mockito::Server::new_async().await;

    let _m = server
        .mock("GET", "/v1/recoverable")
        .with_status(503)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"try again"}"#)
        .create();

    let _m2 = server
        .mock("GET", "/v1/recoverable")
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(valid_response().to_string())
        .create();

    let resolver = DefaultEndpointResolver::with_base_url(Environment::Local, server.url());
    let client = make_client_one_retry(Box::new(resolver));
    let result = client
        .send_request(
            reqwest::Method::GET,
            "/v1/recoverable",
            None::<&serde_json::Value>,
            false,
            None,
            None,
        )
        .await;
    assert!(
        result.is_ok(),
        "expected success after retry, got: {:?}",
        result.err()
    );
}
