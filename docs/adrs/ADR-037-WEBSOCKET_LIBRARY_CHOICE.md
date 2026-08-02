# ADR-037: WebSocket Library Choice — tokio-tungstenite with rustls

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK requires a WebSocket client for real-time bidirectional communication with the backend. The Rust ecosystem offers several WebSocket library options, each with different characteristics:

- **tokio-tungstenite**: The most widely used async WebSocket library in the Tokio ecosystem. Built on tungstenite, a pure-Rust WebSocket implementation.
- **tungstenite**: The synchronous base of tokio-tungstenite. Not suitable for async runtimes without manual threading.
- **fastwebsockets**: A newer library focused on throughput. Less mature, smaller ecosystem.
- **native-tls vs rustls**: TLS backends vary — native-tls links against OpenSSL (or Secure Transport on macOS, SChannel on Windows), while rustls is pure Rust.

Key considerations:

- **Ecosystem alignment**: The SDK already uses Tokio for its async runtime. A Tokio-native WebSocket library minimizes impedance mismatch.
- **Security**: The SDK handles credentials and message data in transit. TLS is mandatory for all WebSocket connections.
- **Build complexity**: Native-tls requires OpenSSL development headers on Linux, which complicates CI and cross-compilation. Rustls avoids this entirely.
- **Auditability**: Rustls is written in Rust, making it auditable by the same tools and processes as the rest of the codebase.
- **Performance**: For the SDK's expected message sizes (1-100 KB), raw WebSocket throughput is not a bottleneck.

## Decision

We use **tokio-tungstenite** with the **rustls** TLS backend as the SDK's WebSocket library.

### Dependency Specification

```toml
[dependencies]
tokio-tungstenite = { version = "0.24", default-features = false, features = ["connect"] }
rustls = { version = "0.23", features = ["ring"] }
tokio = { version = "1", features = ["net", "io-util"] }
```

`default-features = false` on tokio-tungstenite ensures native-tls is not pulled in accidentally. The `connect` feature enables client-side connection functionality.

### Connection Establishment

```rust
use tokio_tungstenite::connect_async_tls_with_config;
use tokio_tungstenite::tls::ConnectConfiguration;

let config = ConnectConfiguration {
    server_name: server_name.into(),
    ca: root_certs,
    ..Default::default()
};

let (ws_stream, response) = connect_async_tls_with_config(url, Some(config),  None).await?;
```

### What This Choice Means

1. **No OpenSSL dependency**: Builds are reproducible across platforms without system libraries.
2. **Tokio-native**: All WebSocket operations are async and compose naturally with the rest of the SDK's Tokio-based architecture.
3. **Pure Rust TLS**: Rustls provides a memory-safe TLS implementation with a small trusted computing base.
4. **Simplified CI**: No need to install OpenSSL or configure pkg-config on any platform.

### Rejected Alternatives

| Library | Reason for Rejection |
|---------|---------------------|
| tokio-tungstenite + native-tls | Requires OpenSSL headers on Linux, complicates cross-compilation |
| tungstenite (synchronous) | Would require `spawn_blocking` wrappers, adds complexity |
| fastwebsockets | Less mature, smaller ecosystem, fewer security audits |
| async-tungstenite | Less maintained than tokio-tungstenite |

## Consequences

### Positive

- **Zero system dependencies**: No OpenSSL, no pkg-config, no platform-specific build steps.
- **Auditability**: Rustls and tungstenite are both pure Rust, auditable with standard Rust tooling.
- **Ecosystem fit**: Seamless integration with Tokio's async model and the SDK's existing runtime.
- **Cross-compilation friendly**: Pure Rust dependencies avoid the need for cross-compiled C libraries.
- **Feature flag isolation**: TLS backend is locked to rustls at compile time, eliminating accidental native-tls linkage.

### Negative

- **No platform TLS trust store**: Rustls bundles its own CA certificates via `webpki-roots`. This requires updates when root certificates change, rather than deferring to the OS trust store.
- **Larger binary**: Rustls adds ~200 KB to the compiled binary compared to linking against the system's OpenSSL.
- **Limited TLS configurability**: Rustls does not support all TLS extensions (e.g., OCSP stapling). This is unlikely to matter for the SDK's use case.

### Risks

- **Rustls API churn**: Rustls is still evolving, with breaking changes in minor versions. Mitigation: pin the dependency and update deliberately with the rest of the SDK's dependency cycle.
- **Performance ceiling**: For extremely high-throughput scenarios (>10K messages/second), a more specialized WebSocket library might yield better throughput. Mitigation: keep the WebSocket abstraction behind a trait so the backend can be swapped if profiling identifies a bottleneck.
