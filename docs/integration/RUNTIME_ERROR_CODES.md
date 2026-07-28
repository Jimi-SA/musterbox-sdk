# MusterBox SDK Runtime Error Codes

## Overview

All runtime errors use the `MBX-RUNTIME-NNN` format. Error codes are machine-readable identifiers for programmatic error handling. Each code maps to a specific failure condition with defined recovery behavior.

## Error Code Reference

### Lifecycle Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-001 | `NOT_RUNNING` | Operation requires Running state. | Call `start()` before sending commands or polling. |
| MBX-RUNTIME-002 | `ALREADY_RUNNING` | `start()` called when runtime is already Running. | No action needed; runtime is already active. |
| MBX-RUNTIME-003 | `MUST_STOP_FIRST` | `reset()` called while runtime is Running. | Call `shutdown()` first, wait for Stopped, then `reset()`. |
| MBX-RUNTIME-004 | `SHUTTING_DOWN` | Command sent while runtime is Stopping. | Wait for Stopped state, then restart if needed. |
| MBX-RUNTIME-005 | `CANNOT_START_SHUTTING_DOWN` | `start()` called while runtime is Stopping. | Wait for Stopped state, then call `reset()` and `start()`. |
| MBX-RUNTIME-006 | `MUST_WAIT_FOR_STOPPED` | `reset()` called while runtime is Stopping. | Wait for the runtime to reach Stopped state. |
| MBX-RUNTIME-007 | `STOPPED` | Operation requires a running runtime. | Call `start()` or `restart()`. |
| MBX-RUNTIME-008 | `ALREADY_STOPPED` | `shutdown()` called when runtime is already Stopped. | No action needed; runtime is already stopped. |
| MBX-RUNTIME-009 | `INVALID_STATE_TRANSITION` | Requested state transition is not allowed. | Check current state with `status()` and follow allowed transitions. |

### Queue Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-010 | `COMMAND_QUEUE_FULL` | Command queue is at capacity. | Retry after a short delay; the queue will drain as workers process commands. |
| MBX-RUNTIME-011 | `EVENT_QUEUE_FULL` | Event queue is at capacity. | Call `poll()` to drain events; the queue will make space. |
| MBX-RUNTIME-012 | `QUEUE_CLOSED` | Queue is closed (runtime is stopping). | No further commands will be accepted. Wait for shutdown. |
| MBX-RUNTIME-013 | `QUEUE_TIMEOUT` | Queue enqueue timed out. | The system is overloaded; retry or reduce command frequency. |

### Worker Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-014 | `WORKER_PANIC` | A worker thread panicked. | Worker is automatically restarted if budget allows. |
| MBX-RUNTIME-015 | `WORKER_TIMEOUT` | A worker did not respond within the expected time. | Worker is restarted. If persistent, check worker logic. |
| MBX-RUNTIME-016 | `WORKER_STUCK` | A worker did not exit within the shutdown timeout. | Worker is marked as stuck. The runtime continues shutdown. |
| MBX-RUNTIME-017 | `WORKER_JOIN_FAILED` | Failed to join a worker thread. | Logged as critical. Runtime continues shutdown. |

### Protocol Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-018 | `SCHEMA_VERSION_MISMATCH` | Message schema version is incompatible. | Update the SDK or server to a compatible version. |
| MBX-RUNTIME-019 | `INVALID_MESSAGE` | A message failed validation. | Check the transport layer for validation logic. |

### Supervision Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-020 | `OPTIONAL_WORKER_FAILED` | Optional worker exceeded restart budget. | Feature is degraded. Manual recovery required. |
| MBX-RUNTIME-021 | `RESTARTABLE_WORKER_FAILED` | Restartable worker exceeded restart budget. | Escalated to critical-level handling. |
| MBX-RUNTIME-022 | `RESTARTABLE_ESCALATED_TO_CRITICAL` | Restartable worker reclassified as Critical. | Monitor for further failures. |
| MBX-RUNTIME-023 | `CRITICAL_WORKER_FAILED` | Critical worker exceeded restart budget. | Runtime is shutting down. Restart the runtime. |
| MBX-RUNTIME-024 | `SUPERVISION_REGISTRY_FULL` | Too many workers registered. | Reduce worker count or increase registry capacity. |

### Configuration Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-025 | `INVALID_CONFIG` | Configuration value is out of range. | Fix the configuration value. |
| MBX-RUNTIME-026 | `ADAPTER_NOT_SET` | No adapter provided to the runtime. | Provide an adapter implementation during construction. |

### Adapter Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-027 | `ADAPTER_PANIC` | An adapter method panicked. | The panic is contained. Fix the adapter implementation. |
| MBX-RUNTIME-028 | `ADAPTER_ERROR` | An adapter method returned an error. | Handle the error in the adapter. The runtime continues. |

### Resource Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-029 | `OUT_OF_MEMORY` | Runtime could not allocate memory. | Reduce queue sizes or worker count. |
| MBX-RUNTIME-030 | `RESOURCE_EXHAUSTED` | System resource limit reached. | Check file descriptors, memory, or thread limits. |

### Transport Errors

| Code | Name | Description | Recovery |
|---|---|---|---|
| MBX-RUNTIME-031 | `TRANSPORT_NOT_CONNECTED` | Transport is not connected to the server. | Reconnect the transport before sending commands. |
| MBX-RUNTIME-032 | `TRANSPORT_SEND_FAILED` | Failed to send data through the transport. | Check network connectivity and server availability. |

## Error Severity Levels

Errors are categorized by severity:

| Severity | Codes | Behavior |
|---|---|---|
| **Info** | 001, 002, 007, 008 | Informational; no action required. |
| **Warning** | 010, 011, 013, 018, 019, 020, 025, 026, 028 | Recoverable; monitor and adjust. |
| **Error** | 003-006, 009, 012, 014-017, 021-024, 027, 029-032 | Failure; requires intervention. |
| **Fatal** | 023 | Unrecoverable; runtime is shutting down. |

## Error Handling Patterns

### Pattern 1: Retry on Queue Full

```rust
loop {
    match runtime.send_command(cmd.clone()) {
        Ok(()) => break,
        Err(MbxRuntimeError { code: MBX-RUNTIME-010, .. }) => {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        Err(e) => return Err(e),
    }
}
```

### Pattern 2: Handle Runtime Stopped

```rust
if runtime.status() == RuntimeStatus::Stopped {
    runtime.reset()?;
    runtime.start()?;
}
```

### Pattern 3: Adapter Error Recovery

```rust
fn on_error(&mut self, error: RuntimeError) {
    match error.code {
        MBX-RUNTIME-020 => {
            // Optional feature degraded, continue without it
            self.telemetry_enabled = false;
        }
        MBX-RUNTIME-023 => {
            // Critical failure, prepare for shutdown
            self.prepare_for_shutdown();
        }
        _ => {
            log::error!("Runtime error: {:?}", error);
        }
    }
}
```
