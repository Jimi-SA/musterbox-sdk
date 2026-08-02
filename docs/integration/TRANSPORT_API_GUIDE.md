# Transport API Guide

## Overview

The `musterbox-transport` crate provides the HTTP control-plane client for the MusterBox SDK. It handles communication with the MusterBox backend for bootstrap, configuration, session management, health checks, and other control-plane operations.

## Core Components

### `ControlPlaneClient`

The main client struct wrapping `reqwest::Client` with retry, idempotency, and protocol validation.

```rust
use musterbox_config::{Environment, TransportConfig};
use musterbox_transport::{ControlPlaneClient, DefaultEndpointResolver};

let resolver = DefaultEndpointResolver::new(Environment::Sandbox);
let config = TransportConfig {
    request_timeout_ms: 10000,
    connect_timeout_ms: 5000,
    max_retry_attempts: 3,
    retry_base_delay_ms: 200,
    retry_max_delay_ms: 5000,
};
let client = ControlPlaneClient::new(Box::new(resolver), &config)?;
```

### Sending Requests

```rust
use musterbox_transport::CorrelationId;

let result = client
    .send_request(
        reqwest::Method::GET,
        "/v1/health",
        None::<&serde_json::Value>,  // No body for GET
        false,                       // Not idempotent (GET is already safe)
        None,                        // No cancellation token
        Some(CorrelationId::new()),  // Optional correlation ID
    )
    .await?;
```

### Mutating Requests (with Idempotency)

```rust
let body = serde_json::json!({"game_id": "my-game"});
let result = client
    .send_request(
        reqwest::Method::PUT,
        "/v1/session",
        Some(&body),    // Request body
        true,           // Enable idempotency key
        None,
        None,
    )
    .await?;
```

## Response Handling

The client returns `ValidatedProtocolMessage`, which has been:
1. Parsed from JSON
2. Checked for protocol version compatibility
3. Validated against protocol constraints

```rust
let validated = client.send_request(...).await?;
println!("Category: {}", validated.category());
println!("Version: {}", validated.protocol_version());

// Deserialize the payload
let payload: MyResponseType = validated.deserialize()?;
```

## Error Handling

All errors are typed as `TransportError` with stable `MBX-HTTP-NNN` error codes:

```rust
match client.send_request(...).await {
    Ok(msg) => { /* success */ }
    Err(e) => {
        eprintln!("Error [{}]: {}", e.code_str(), e.message);
        if e.is_retryable() {
            // Could be retried
        }
    }
}
```

## Endpoint Resolution

Use `DefaultEndpointResolver` for environment-based resolution or implement `EndpointResolver` for custom logic:

```rust
pub trait EndpointResolver: Send + Sync {
    fn resolve_control_plane_url(&self, path: &str) -> Result<String, TransportError>;
}
```
