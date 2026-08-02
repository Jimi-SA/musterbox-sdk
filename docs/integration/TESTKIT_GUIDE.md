# MusterBox TestKit Guide

## Overview

The MusterBox TestKit (`musterbox-testkit`) is a suite of testing utilities for deterministic SDK testing without a real backend. It provides mock transports, a fake server, and helper utilities for writing fast, reliable tests.

### TestKit Modules

| Module | Purpose |
|---|---|
| `MockHttpTransport` | Simulates HTTP control-plane requests with programmable responses |
| `MockWebSocketTransport` | Simulates WebSocket connections with programmable message sequences |
| `FakeServer` | In-process HTTP/WS server for end-to-end testing |
| `ContractTestSuite` | Cross-engine contract test definitions |
| `FailureSimulator` | Deterministic failure injection for error path testing |
| `FixtureGenerator` | Test data generation for configurations, events, and sessions |

## Getting Started with MockHttpTransport

`MockHttpTransport` replaces the real HTTP client in tests. You program expected requests and responses, then assert that the SDK made the correct calls.

```rust
use musterbox_testkit::MockHttpTransport;

let mut mock = MockHttpTransport::new();

// Program expected responses
mock.expect_get("/v1/health")
    .respond_with(200, json!({"status": "ok"}));

mock.expect_post("/v1/session")
    .respond_with(201, json!({"session_id": "sess-001"}));

// Use in your SDK test
let result = my_sdk_function(&mock);
assert!(result.is_ok());

// Verify all expected calls were made
mock.assert_all_called();
```

### Request History

`MockHttpTransport` records all requests, enabling precise assertions:

```rust
let requests = mock.request_history();
assert_eq!(requests.len(), 2);
assert_eq!(requests[0].method, "GET");
assert_eq!(requests[0].path, "/v1/health");
```

### Delay Simulation

```rust
mock.expect_get("/v1/health")
    .with_delay(Duration::from_millis(500))
    .respond_with(200, json!({"status": "ok"}));
```

## Using MockWebSocketTransport

`MockWebSocketTransport` simulates the WebSocket connection lifecycle, including connection, heartbeat, resume, and message streaming.

```rust
use musterbox_testkit::MockWebSocketTransport;

let mut ws = MockWebSocketTransport::new();

// Program connection lifecycle
ws.expect_connect()
    .then_accept()
    .then_send_text(json!({"type": "welcome", "version": "1.0"}));

// Simulate incoming events
ws.expect_connect()
    .then_accept()
    .then_send_text(json!({
        "type": "event",
        "kind": "game.started",
        "payload": {}
    }));

// Simulate connection drop
ws.expect_connect()
    .then_reject(1008, "policy violation");
```

### Heartbeat Simulation

```rust
ws.simulate_heartbeat(Duration::from_secs(10));
// The mock sends ping frames at the configured interval
```

### Resume Protocol

```rust
ws.expect_resume("resume-token-abc")
    .then_accept()
    .then_send_gap_fill(vec![event1, event2]);
```

## FakeServer for End-to-End Tests

`FakeServer` combines HTTP and WebSocket mocking into a real in-process server. Start it on a random port, point your SDK at it, and run your tests.

```rust
use musterbox_testkit::FakeServer;

let server = FakeServer::new();

// Register HTTP handlers
server.on_request("POST", "/v1/authenticate", |req| {
    Response::json(200, json!({
        "token": "test-token",
        "expires_in": 3600
    }))
});

// Start the server
let url = server.start()?;

// Configure SDK to use the fake server
let mut sdk = MusterBoxSdk::new();
sdk.set_base_url(&url);
sdk.start()?;

// Run your test logic
sdk.authenticate("test-token")?;
let status = sdk.get_status()?;
assert!(status.authenticated);

// Assert on server state
server.assert_request_received("POST", "/v1/authenticate");
server.assert_no_unexpected_requests();
```

### WebSocket on FakeServer

```rust
server.on_websocket(|ws_conn| {
    ws_conn.send(json!({"type": "welcome"}));
    for msg in ws_conn.incoming() {
        ws_conn.send(json!({"type": "echo", "data": msg}));
    }
});
```

## Deterministic Session Management

TestKit provides deterministic session helpers that work with both mock transports:

```rust
use musterbox_testkit::TestSession;

let mut session = TestSession::new();
session.set_token("test-token");
session.set_session_id("sess-001");
session.set_sequence_number(42);

// Use in mock transport
mock.expect_post("/v1/session")
    .respond_with(201, session.to_json());
```

## Writing Tests with the TestKit

### Test Pattern

1. Create a `FakeServer` or mock transport
2. Program expected responses
3. Configure your SDK to use the mock
4. Perform the SDK operation
5. Assert on SDK return values and mock request history
6. Assert no unexpected requests were made

### Example: Connectivity Test

```rust
#[test]
fn test_connectivity_ping_pong() {
    let server = FakeServer::new();
    server.on_request("GET", "/v1/health", |_| {
        Response::json(200, json!({"status": "ok"}))
    });
    let url = server.start().unwrap();

    let mut sdk = MusterBoxSdk::new_with_url(&url);
    sdk.start().unwrap();

    let health = sdk.health_check().unwrap();
    assert_eq!(health.status, "ok");

    server.assert_request_received("GET", "/v1/health");
}
```

## Best Practices

1. **Always assert request history** — Verify the SDK made the expected calls in the expected order.
2. **Use random ports** — Let `FakeServer` pick a port (port 0) for parallel test safety.
3. **Test error paths** — Program failure responses to verify error handling.
4. **Keep tests fast** — Use `MockHttpTransport` over `FakeServer` when you don't need a real server.
5. **Clean up** — `FakeServer` shuts down automatically on drop; use `Drop` behavior to avoid port leaks.
6. **Be explicit** — Program only the responses your test needs; unhandled requests cause test failures.
