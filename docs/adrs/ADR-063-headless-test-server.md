# ADR-063: Headless Test Server for CI/CD

## Status

Accepted

## Context

The MusterBox SDK contract tests and integration tests require a running server that can respond to HTTP and WebSocket requests. In production, this is the MusterBox backend. In CI/CD environments, we cannot depend on an external backend being available.

A lightweight, in-process headless test server provides:
- A predictable endpoint for SDK tests to connect to
- Configurable response behavior for different test scenarios
- No external dependencies or network access
- Fast startup and teardown for test isolation
- Support for parallel test execution

## Decision

We implement a `HeadlessTestServer` in the `musterbox-testkit` crate that runs on localhost with a configurable port.

### Architecture

```rust
pub struct HeadlessTestServer {
    port: u16,
    config: ServerConfig,
    handlers: Vec<Box<dyn RequestHandler>>,
    // ...
}
```

### Server Capabilities

1. **HTTP Endpoints**
   - `GET /health` — Returns server health status
   - `POST /v1/session` — Session creation and management
   - `POST /v1/event` — Event ingestion
   - `POST /v1/authenticate` — Authentication
   - `GET /v1/diagnostics` — Server diagnostics
   - All endpoints return configurable responses matching the protocol schema

2. **WebSocket Support**
   - WebSocket upgrade at `/ws`
   - Configurable message sequences
   - Heartbeat response
   - Resume token management
   - Connection lifecycle control

3. **Configuration**
   - Random port allocation (port 0) for test isolation
   - Fixed port for debugging and development
   - Response delay simulation
   - Error injection per endpoint (see ADR-062)
   - Request logging and history

4. **Lifecycle**
   - `start()` — Bind to port, begin accepting connections
   - `shutdown()` — Graceful stop, drain pending connections
   - `reset()` — Clear request history, reset to initial state
   - `request_history()` — All received requests for test assertions

### CLI Integration

The headless server is accessible via `musterbox testkit start-headless`:
```bash
# Start on random port with default config
musterbox testkit start-headless

# Start on specific port with config file
musterbox testkit start-headless --port 9876 --config test-server.toml

# Start with extended timeout
musterbox testkit start-headless --timeout-secs 60
```

### Test Isolation Model

- Each test creates a `HeadlessTestServer` on a unique random port
- Tests configure the server for their specific scenario (response values, delays, error injection)
- The server is dropped (and thus shut down) at the end of each test's scope
- Parallel test execution is safe because ports are dynamically allocated

## Consequences

### Positive

- **No external dependencies** — Tests run anywhere without network access.
- **Fast startup** — Server starts in milliseconds.
- **Parallel isolation** — Random port allocation prevents test interference.
- **Configurable** — Each test can customize server behavior.
- **Request recording** — Tests can assert exactly what the SDK sent.

### Negative

- **Implementation effort** — The headless server must implement enough of the real protocol to be useful.
- **Protocol drift** — The fake server must be updated when the real protocol changes.
- **Not suitable for load testing** — In-process server does not reflect real backend performance characteristics.

### Risks

- If the headless server diverges from the real backend, tests may pass against the fake but fail against production. Mitigation: a separate test suite runs against a staging backend before release; the headless server is for development and CI smoke tests only.
- WebSocket implementation complexity may introduce bugs in the test server itself. Mitigation: keep the WebSocket implementation minimal and focused on SDK interaction patterns.
