# Contract Tests Guide

## What Are Contract Tests?

Contract tests verify that the MusterBox SDK behaves identically across all supported game engines (Unity and Godot). Each test defines a specific behavior — such as "starting the SDK emits a ready signal" — and runs the same test against both adapters.

These tests are not unit tests (they test at the adapter API level) and not integration tests (they use mock transports, not a real backend). They are **contract tests**: they verify that adapter implementations fulfill the SDK contract.

## Available Test Suites

| Suite | Tests | What It Validates |
|---|---|---|
| `connectivity` | 4 tests | Ping/pong, connection timeout, reconnect, retry exhaustion |
| `session` | 4 tests | Auth valid/invalid, session renewal, concurrent sessions |
| `event` | 4 tests | Submit event, validation, ordering, batch flush |
| `transport` | 4 tests | Mock HTTP roundtrip, WebSocket connect/message, diagnostics |
| `protocol` | 4 tests | Envelope validation, version negotiation, fingerprint, canonical JSON |

### Connectivity Suite

Verifies transport-layer behavior:

- **ping_pong**: SDK responds to health check with expected status
- **connection_timeout**: SDK handles connection timeout gracefully with error event
- **reconnect_after_drop**: SDK reconnects after connection drop with exponential backoff
- **max_retry_exhaustion**: SDK stops retrying after max retries and emits dead-letter event

### Session Suite

Verifies authentication lifecycle:

- **authenticate_valid**: SDK authenticates with valid token and receives session ID
- **authenticate_invalid**: SDK rejects invalid token and emits authentication_failed signal
- **session_renewal**: SDK refreshes session before token expiry
- **concurrent_sessions**: SDK supports multiple parallel sessions

### Event Suite

Verifies event pipeline behavior:

- **submit_event_valid**: SDK accepts valid event and returns event ID
- **event_validation**: SDK rejects events with invalid format or oversized payload
- **event_ordering**: Events maintain submission order in the outbound pipeline
- **event_batch_flush**: Events are flushed when batch size or interval threshold is reached

### Transport Suite

Verifies mock transport integration:

- **mock_http_roundtrip**: Mock HTTP transport completes request/response cycle
- **mock_ws_connect**: Mock WebSocket transport connects and exchanges messages
- **mock_ws_message**: Mock WebSocket transport handles message send/receive correctly
- **transport_diagnose**: SDK diagnostics report accurate transport state

### Protocol Suite

Verifies protocol compliance:

- **envelope_validation**: SDK validates envelope structure (major version, message_id, timestamps)
- **version_negotiation**: SDK negotiates highest common protocol version
- **message_fingerprint**: SDK computes correct SHA-256 fingerprints
- **canonical_json**: SDK produces deterministic canonical JSON (JCS)

## Running Contract Tests via CLI

### Run All Suites

```bash
musterbox testkit run-contracts
```

### Run a Specific Suite

```bash
musterbox testkit run-contracts --suite session
```

### JSON Output for CI

```bash
musterbox testkit run-contracts --json
```

Example JSON output:

```json
{
  "testkit": "contract-tests",
  "status": "pass",
  "summary": {
    "total": 20,
    "passed": 20,
    "failed": 0,
    "skipped": 0
  },
  "suite": "all"
}
```

### Verbose Mode

```bash
musterbox testkit run-contracts --verbose
```

## Adding New Contract Tests

1. Define a new test case in the appropriate suite in `musterbox-testkit`
2. Implement the test logic using `MockHttpTransport` or `FakeServer`
3. Add the test name to the suite's test list
4. Run `musterbox testkit run-contracts` to verify

```rust
// Example: adding a new connectivity test
"ping_pong_custom_timeout" => {
    let mut mock = MockHttpTransport::new();
    mock.expect_get("/v1/health")
        .with_delay(Duration::from_millis(100))
        .respond_with(200, json!({"status": "ok"}));

    let result = sdk.health_check_with_timeout(Duration::from_secs(5));
    assert!(result.is_ok());
}
```

## Cross-Engine Validation

Contract tests verify behavior across both adapters:

```bash
# Run against Unity adapter (via CLI — Unity must be installed)
musterbox testkit run-contracts --suite all

# Run against Godot adapter (via CLI — Godot must be installed)
musterbox testkit run-contracts --suite all
```

The same test code runs against both adapters. The `AdapterUnderTest` trait abstracts adapter-specific setup.

## CI/CD Integration

```yaml
# GitHub Actions example
- name: Run contract tests
  run: musterbox testkit run-contracts --json
```

The `--json` flag produces machine-readable output for CI dashboards. Exit code is non-zero if any test fails.

## Example

```bash
$ musterbox testkit run-contracts --suite connectivity --verbose
TestKit — Running Contract Tests

  Suite: connectivity
    Running: ping_pong...
      PASS
    Running: connection_timeout...
      PASS
    Running: reconnect_after_drop...
      PASS
    Running: max_retry_exhaustion...
      PASS
    Results: 4/4 passed

  Results: 4 passed, 0 failed, 0 skipped
```
