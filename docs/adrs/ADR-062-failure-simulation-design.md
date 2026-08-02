# ADR-062: Failure Simulation Design

## Status

Accepted

## Context

The MusterBox SDK must handle adverse network conditions, server errors, and protocol violations gracefully. Testing error paths is often more difficult than testing happy paths because real failures are hard to reproduce deterministically.

The SDK needs a structured approach to:
- Test retry logic with configurable backoff
- Verify error recovery after network partitions
- Ensure correct behavior with malformed server responses
- Validate timeout handling at every layer
- Confirm that error events are properly emitted and logged

## Decision

We implement a `FailureSimulator` component using a composable rule system.

### Architecture

```
FailureSimulator
├── FailureCondition  (what triggers the failure)
└── FailureAction     (what happens when triggered)
```

### FailureCondition

Conditions determine when a failure is injected:

```rust
pub enum FailureCondition {
    /// Fail every N requests
    EveryNth(u64),
    /// Fail after a specific request count
    After(u64),
    /// Fail for a specific endpoint pattern
    Endpoint(String),
    /// Fail for a specific HTTP method
    Method(String),
    /// Fail with a probability (0.0–1.0)
    Probability(f64),
    /// Fail on the Nth call to a specific endpoint
    Sequence { endpoint: String, call_index: u64 },
}
```

### FailureAction

Actions define what the failure looks like:

```rust
pub enum FailureAction {
    /// Return HTTP error status code
    HttpError(u16),
    /// Close connection with specific error
    ConnectionDrop,
    /// Delay beyond timeout threshold
    Timeout(Duration),
    /// Return malformed response body
    MalformedResponse,
    /// Return valid HTTP but invalid protocol body
    ProtocolViolation,
    /// Close WebSocket with specific code
    WebSocketClose(u16),
    /// Simulate partial message (incomplete frame)
    TruncatedMessage,
}
```

### Composing Scenarios

Scenarios combine conditions and actions:

```rust
let scenario = FailureScenario {
    name: "network_partition",
    description: "Simulates complete network partition after 3 successful requests",
    conditions: vec![
        FailureCondition::After(3),
    ],
    action: FailureAction::ConnectionDrop,
};
```

### Built-in Scenarios

| Scenario | Condition | Action | Expected SDK Behavior |
|---|---|---|---|
| network_partition | After 3 requests | ConnectionDrop | Retry with backoff, emit error event |
| server_unavailable | Probability(1.0) | HttpError(503) | Retry, then dead-letter after max retries |
| invalid_response | EveryNth(2) | MalformedResponse | Log warning, skip event |
| timeout_flood | After(1) | Timeout(30s) | Client timeout, connection reset |
| auth_token_expired | Endpoint("/v1/authenticate") | HttpError(401) | Trigger token refresh flow |

### Reporting

The simulator produces a `FailureSimulationReport` with:
- Which failures were injected
- Which were detected by the SDK
- How the SDK responded (retry, error, crash)
- Detection rate per scenario

## Consequences

### Positive

- **Comprehensive error path coverage** — Every failure mode is testable deterministically.
- **Composable rules** — Conditions and actions can be mixed to create realistic failure patterns.
- **Regression prevention** — Run simulations as part of CI to catch error handling regressions.
- **Documentation aid** — Scenarios serve as living documentation of expected failure behavior.

### Negative

- **Rule complexity** — Many condition × action combinations create a large test matrix.
- **Not real failures** — Simulated failures may not perfectly represent real-world behavior.

### Risks

- Race conditions between injected failures and SDK async operations may cause non-deterministic test results. Mitigation: use deterministic mock transport (see ADR-060) with controlled timing.
- Scenario combinatorics may lead to "scenario explosion". Mitigation: provide a curated set of canonical scenarios (as above) and allow custom scenarios for advanced testing.
