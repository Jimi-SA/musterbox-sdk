# Failure Simulation Guide

## Overview

The FailureSimulator injects deterministic failures into the SDK's transport layer to verify error handling, retry logic, and recovery behavior. By simulating network partitions, server errors, and protocol violations, you can validate that the SDK handles adverse conditions gracefully.

## Failure Conditions

Conditions determine when a failure is triggered:

| Condition | Description |
|---|---|
| `EveryNth(N)` | Fail every Nth request |
| `After(N)` | Fail after N successful requests |
| `Endpoint(pattern)` | Fail for requests matching a URL pattern |
| `Method(method)` | Fail for a specific HTTP method |
| `Probability(p)` | Fail with probability p (0.0 to 1.0) |
| `Sequence { endpoint, call_index }` | Fail on the Nth call to a specific endpoint |

## Failure Actions

Actions define what the failure looks like to the SDK:

| Action | Description | SDK Response |
|---|---|---|
| `HttpError(code)` | Return an HTTP error status code | Varies by code (4xx = client error, 5xx = server error) |
| `ConnectionDrop` | Close the TCP connection | Retry with backoff |
| `Timeout(duration)` | Delay response beyond configured timeout | Client timeout, connection reset |
| `MalformedResponse` | Return valid HTTP with garbage body | Parse error, event skipped |
| `ProtocolViolation` | Return valid HTTP with invalid protocol body | Validation error |
| `WebSocketClose(code)` | Close WebSocket with status code | Reconnect flow |
| `TruncatedMessage` | Send incomplete message frame | Connection error |

## Creating Failure Scenarios

Scenarios combine conditions with actions to create realistic failure patterns:

```rust
use musterbox_testkit::simulation::{
    FailureScenario, FailureCondition, FailureAction,
};

let scenario = FailureScenario {
    name: "intermittent_timeout",
    description: "Every 3rd request times out",
    conditions: vec![
        FailureCondition::EveryNth(3),
    ],
    action: FailureAction::Timeout(Duration::from_secs(30)),
};
```

### Built-in Scenarios

The TestKit includes five built-in scenarios:

#### network_partition

Simulates a complete network disconnection after 3 successful requests. The SDK should detect the disconnection, enter reconnect mode with exponential backoff, and emit a connectivity error event.

```
condition: After(3)
action:    ConnectionDrop
```

#### server_unavailable

Simulates a server returning HTTP 503 on every request. The SDK should retry with backoff and eventually dead-letter the events after exhausting max retries.

```
condition: Probability(1.0)  — always triggered
action:    HttpError(503)
```

#### invalid_response

Simulates the server returning malformed JSON on every 2nd request. The SDK should log the error and skip the event.

```
condition: EveryNth(2)
action:    MalformedResponse
```

#### timeout_flood

Simulates requests that never complete. The SDK's client timeout should fire, triggering a connection reset and retry.

```
condition: After(1)
action:    Timeout(30s)
```

#### auth_token_expired

Simulates authentication token expiry by returning 401 from the authenticate endpoint. The SDK should trigger the token refresh flow.

```
condition: Endpoint("/v1/authenticate")
action:    HttpError(401)
```

## Running Failure Simulations

### Via CLI

```bash
# Run all scenarios
musterbox testkit failure-sim

# Run a specific scenario
musterbox testkit failure-sim --scenario network_partition

# Run with more iterations
musterbox testkit failure-sim --iterations 50

# Verbose output
musterbox testkit failure-sim --verbose
```

### Via Rust Tests

```rust
use musterbox_testkit::simulation::FailureSimulator;

let mut sim = FailureSimulator::new();
sim.add_scenario(FailureScenario::network_partition());
let report = sim.run(10);  // 10 iterations

println!("Detection rate: {:.1}%", report.detection_rate());
```

## Interpreting Results

The simulation produces a report with:

| Field | Description |
|---|---|
| `scenario` | Name of the failure scenario |
| `iterations` | Number of failure injections attempted |
| `detected` | Number of failures detected by the SDK |
| `detection_rate` | Percentage of failures detected |
| `responses` | How the SDK responded (retry, error event, crash) |

A detection rate below 100% indicates that some failures were not caught by the SDK's error handling. Each missed detection should be investigated.

## Example Scenarios

### Scenario: Network Partition with Recovery

```bash
musterbox testkit failure-sim --scenario network_partition --iterations 20 --verbose

TestKit — Failure Simulation

  Scenario: network_partition
    Iteration 5/20: detected=true
    Iteration 10/20: detected=true
    Iteration 15/20: detected=true
    Iteration 20/20: detected=true
    Detection rate: 100.0%

  Results: 20 injected, 20 detected
```

### Scenario: Auth Token Expired

```bash
musterbox testkit failure-sim --scenario auth_token_expired --iterations 10

TestKit — Failure Simulation

  Results: 10 injected, 10 detected
```

## CLI Usage Reference

```
musterbox testkit failure-sim [OPTIONS]

Options:
  -i, --iterations <N>    Number of iterations per scenario [default: 10]
  -s, --scenario <NAME>   Scenario to run (all, network_partition, server_unavailable,
                          invalid_response, timeout_flood, auth_token_expired) [default: all]
  -v, --verbose           Verbose output showing each iteration
```
