# ADR-023: Supervised Worker Model

## Status

Accepted

## Context

The runtime executes work across multiple worker threads. Some workers handle critical session state (e.g., authoritative game state synchronization), some handle restartable workloads (e.g., per-player state processing), and some handle optional features (e.g., telemetry, analytics). When a worker fails — whether due to a panic, an unrecoverable error, or a resource exhaustion — the runtime must respond in a way that matches the criticality of the worker.

A flat "restart everything" approach is too aggressive: restarting a critical session-state worker may lose in-flight state. A "never restart" approach is too fragile: a transient error in a non-critical worker shouldn't require a full runtime restart.

The runtime needs a structured supervision model that classifies workers, applies appropriate restart policies, and escalates failures that cannot be handled locally.

## Decision

The runtime implements a **three-tier supervised worker model**:

### Worker Classification

Every worker is registered with a criticality level at construction:

1. **Critical (`Critical`)**: Handles authoritative session state, network session management, or data that cannot be lost. Examples: session state sync, connection management.
2. **Restartable (`Restartable`)**: Handles per-player or per-entity state that can tolerate brief interruption. Examples: player state processing, inventory management.
3. **Optional (`Optional`)**: Handles non-essential features. Loss of these workers degrades the service but does not break core functionality. Examples: telemetry, analytics, metrics reporting.

### Restart Policies

| Criticality | Restart on Failure | Max Restarts | Cooldown | Failure Escalation |
|---|---|---|---|---|
| Critical | Yes | 3 | 100ms, 500ms, 1s (exponential) | Escalate to `Fatal` after max restarts |
| Restartable | Yes | 5 | 50ms, 100ms, 200ms, 400ms, 800ms (exponential) | Escalate to `Critical` after max restarts |
| Optional | Yes | 3 | 1s, 2s, 4s (exponential) | Log warning, continue without worker |

### Supervision Loop

When a worker thread exits (either cleanly or due to error/panic):

1. **Classify the exit.** Determine if the exit was clean (normal shutdown), an error (returned error), or a panic (caught by the panic handler — ADR-025).
2. **Check restart budget.** If the worker has remaining restart attempts, schedule a restart with the appropriate cooldown.
3. **Restart the worker.** After the cooldown, spawn a new worker thread with a fresh state. The worker re-registers with the command queue and begins processing.
4. **If budget is exhausted, escalate.** The failure is escalated up the hierarchy:
   - Optional worker exhausted → log warning, mark worker as degraded, continue.
   - Restartable worker exhausted → escalate to Critical-level handling (reduced restart budget).
   - Critical worker exhausted → escalate to runtime-level failure.

### Failure Escalation

When a critical worker exhausts its restart budget:

1. The runtime transitions to `Stopping` state.
2. `adapter.on_fatal_error(MBX-RUNTIME-011)` (`CriticalWorkerFailure`) is called with diagnostic information.
3. All workers are cancelled (ADR-022).
4. The runtime transitions to `Stopped` with the error recorded.
5. The engine is responsible for deciding whether to restart the entire runtime or enter an error state.

### Diagnostic Collection

On each worker failure, the runtime collects:

- Worker ID and criticality level.
- Error message or panic payload.
- Timestamp and restart attempt number.
- Stack trace (if available and safe to capture).
- System resource state (memory, file descriptors).

This information is surfaced through the adapter's `on_worker_failure()` callback and is available via `runtime.worker_diagnostics()`.

## Consequences

**Positive:**

- Failures are contained: a non-critical worker crash doesn't bring down the runtime.
- Restart budgets prevent infinite restart loops for persistent failures.
- Escalation hierarchy provides structured degradation: optional → degraded → critical → fatal.
- Diagnostic collection aids debugging without requiring verbose logging in production.

**Negative:**

- Three-tier classification requires the integration author to correctly categorize workers. Misclassification (e.g., marking a critical worker as optional) can lead to data loss.
- Restart cooldowns add latency to recovery. A worker that fails due to a transient condition must wait for the cooldown before restarting.
- Diagnostic collection (especially stack traces) may have a performance cost on the failure path.

**Mitigations:**

- The SDK provides sensible defaults for each tier and warns if a worker is registered as critical without justification.
- Cooldown durations are tuned to be short enough for fast recovery but long enough to avoid tight restart loops.
- Stack trace capture is optional and disabled by default in production mode. It can be enabled via configuration for development builds.
- The `worker_diagnostics()` API provides a summary view that can be surfaced in engine debug overlays.
