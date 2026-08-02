# ADR-060: Testkit Mock Transport Architecture

## Status

Accepted

## Context

The MusterBox SDK needs a testing framework that can verify SDK behavior deterministically without connecting to a real backend. Tests must be fast, reliable, and suitable for CI/CD pipelines. The solution must also support the cross-engine contract test framework (see ADR-061) to verify identical behavior across Unity and Godot adapters.

Key requirements:
- No network dependency in tests
- Deterministic control over timing and responses
- Support for HTTP and WebSocket communication patterns
- Ability to simulate failures, timeouts, and edge cases
- Fast execution for rapid feedback in development

## Decision

We implement three layered test infrastructure components, all in the `musterbox-testkit` crate:

### Layer 1: `MockHttpTransport`

A `ControlPlaneClient`-compatible mock that replaces real HTTP calls with programmed responses.

```rust
let mut mock = MockHttpTransport::new();

// Program a response
mock.expect_get("/v1/health")
    .respond_with(200, json!({"status": "ok"}));

// Use in place of real transport
let client = ControlPlaneClient::new_with_transport(Box::new(mock));
```

Features:
- Pre-program responses for specific methods and paths
- Recorded request history for assertions
- Configurable delay simulation
- Automatic assertion that all expected calls were made

### Layer 2: `MockWebSocketTransport`

A WebSocket state machine mock for testing connection, heartbeat, resume, and event streaming.

```rust
let mut ws = MockWebSocketTransport::new();
ws.expect_connect()
    .then_accept()
    .then_send_text(json!({"type": "welcome"}));
```

Features:
- Programmable connection lifecycle (accept, reject, timeout)
- Simulated message sequences
- Heartbeat and resume protocol simulation
- Connection drop and reconnect scenarios

### Layer 3: `FakeServer`

An in-process HTTP server that combines mock transports for end-to-end testing without a real backend.

```rust
let server = FakeServer::new();
let url = server.start()?;

// Configure SDK to use fake server URL
let client = ControlPlaneClient::new_for_test(&url)?;

// Assert server received expected requests
server.assert_request_received("/v1/session");
```

Features:
- Full HTTP request/response cycle
- WebSocket upgrade handling
- Multiple concurrent session support
- Request recording and assertion
- Automatic cleanup on drop

### Test Isolation

Each test gets a fresh `FakeServer` instance on a random port, ensuring complete isolation. No shared state between tests.

## Consequences

### Positive

- **Deterministic tests** — No network flakiness; all timing and responses are controlled.
- **Fast execution** — Tests complete in milliseconds, not seconds.
- **CI-friendly** — No external service dependencies.
- **Failure simulation** — Edge cases (timeouts, disconnects, malformed responses) are trivial to create.
- **Record and replay** — Request history enables precise assertions about SDK behavior.

### Negative

- **Mock surface maintenance** — Mock implementations must stay in sync with real transport changes.
- **Not a real backend** — Tests cannot catch backend-side bugs or integration mismatches.
- **Fake server completeness** — The fake server may not perfectly replicate backend behavior.

### Risks

- Mismatch between mock and real transport behavior could give false confidence. Mitigation: integration tests against a real backend are run separately as a pre-release gate.
- WebSocket mock complexity may grow as the protocol evolves. Mitigation: keep mock interfaces minimal and focused on SDK-level interactions, not wire protocol details.
