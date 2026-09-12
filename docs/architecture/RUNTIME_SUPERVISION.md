# MusterBox SDK Runtime Supervision

## Overview

The runtime supervision model monitors worker health, manages restart budgets, and escalates failures based on worker criticality. Supervision ensures that transient failures are recovered automatically while persistent failures are escalated appropriately.

## Worker Criticality Levels

### Critical Workers

Handle authoritative session state and operations that cannot tolerate data loss. A failure in a critical worker is the most severe type of worker failure.

**Examples:**
- Session state synchronization
- Connection management
- Authorization and authentication state
- Save/load operations

**Restart budget:** 3 attempts
**Cooldown:** 100ms, 500ms, 1s (exponential backoff)
**Failure escalation:** Runtime → Fatal → Shutdown

### Restartable Workers

Handle per-player or per-entity state that can tolerate brief interruption. A restartable worker failure causes a momentary disruption but no permanent data loss.

**Examples:**
- Player state processing
- Inventory management
- Chat message routing
- Matchmaking state

**Restart budget:** 5 attempts
**Cooldown:** 50ms, 100ms, 200ms, 400ms, 800ms (exponential backoff)
**Failure escalation:** Escalate to Critical-level handling

### Optional Workers

Handle non-essential features. Loss of an optional worker degrades the service but does not affect core gameplay or session integrity.

**Examples:**
- Telemetry reporting
- Analytics collection
- Metrics export
- Debug logging

**Restart budget:** 3 attempts
**Cooldown:** 1s, 2s, 4s (exponential backoff)
**Failure escalation:** Log warning, continue without worker

## Supervision Flow

```
Worker Thread Exits
        │
        ▼
┌───────────────────┐
│ Classify Exit      │
│ - Clean shutdown   │
│ - Error            │
│ - Panic            │
└────────┬──────────┘
         │
         ▼
┌───────────────────┐     ┌──────────────────────┐
│ Check Restart     │────▶│ Budget Exhausted?     │
│ Budget            │     │                       │
│ (attempts < max)  │  No │  Yes                  │
└────────┬──────────┘     └────────┬──────────────┘
         │ Yes                      │
         ▼                          ▼
┌───────────────────┐     ┌──────────────────────┐
│ Apply Cooldown    │     │ Escalate Failure      │
│ (exponential      │     │                       │
│  backoff)         │     │ Optional → Warning    │
└────────┬──────────┘     │ Restartable → Critical│
         │                │ Critical → Fatal      │
         ▼                └──────────────────────┘
┌───────────────────┐
│ Spawn New Worker  │
│ (fresh state)     │
└────────┬──────────┘
         │
         ▼
┌───────────────────┐
│ Worker Registers  │
│ with Command Queue│
└───────────────────┘
```

## Restart Budgets

### Budget Tracking

Each worker maintains:
- `restart_count`: Number of restarts since last clean start.
- `last_failure_time`: Timestamp of the most recent failure.
- `total_failures`: Lifetime failure count (never reset).
- `consecutive_failures`: Consecutive failures without a successful operation.

### Budget Reset Conditions

The restart budget is reset when:
- The worker completes a successful operation after a restart.
- The runtime is explicitly reset (Stopped → Constructed → Running).

The budget is **not** reset when:
- The worker fails again (consecutive failures continue to increment).
- Time passes without a failure (the count persists).

### Budget Exhaustion

When `restart_count >= max_restarts`:

1. The worker is marked as "failed" in the supervision registry.
2. The failure is escalated based on criticality level.
3. The worker is not restarted.
4. Diagnostic information is collected and stored.

## Failure Escalation

### Optional Worker Exhaustion

1. Warning logged: `"Optional worker {id} exceeded restart budget, feature degraded"`.
2. Worker marked as degraded in diagnostics.
3. The runtime continues operating normally.
4. The adapter is notified via `on_worker_failure(id, MBX-RUNTIME-012)` (`WorkerRestartExhausted`).
5. The degraded feature is available for manual recovery (e.g., retry connection).

### Restartable Worker Exhaustion

1. The failure is escalated to Critical-level handling.
2. The worker is reclassified as Critical with a reduced restart budget (1 attempt).
3. If the reclassified worker also fails, it triggers the Critical exhaustion path.
4. The adapter is notified via `on_worker_failure(id, MBX-RUNTIME-012)` (`WorkerRestartExhausted`).

### Critical Worker Exhaustion

1. Warning logged: `"Critical worker {id} exceeded restart budget, initiating shutdown"`.
2. The runtime transitions to `Stopping` state.
3. `adapter.on_fatal_error(MBX-RUNTIME-011)` (`CriticalWorkerFailure`) is called with full diagnostic context.
4. All workers are cancelled (cooperative cancellation — ADR-022).
5. The runtime transitions to `Stopped`.
6. The engine is responsible for deciding whether to restart the runtime.

## Cooldown Periods

Cooldown periods prevent tight restart loops. The cooldown increases exponentially with each failure:

| Attempt | Optional | Restartable | Critical |
|---|---|---|---|
| 1 | 1,000ms | 50ms | 100ms |
| 2 | 2,000ms | 100ms | 500ms |
| 3 | 4,000ms | 200ms | 1,000ms |
| 4 | — | 400ms | — |
| 5 | — | 800ms | — |

**Total restart time (Critical):** ~1.6s
**Total restart time (Restartable):** ~1.55s
**Total restart time (Optional):** ~7s

## Diagnostic Collection

On each worker failure, the supervisor collects:

```rust
struct WorkerDiagnostic {
    worker_id: WorkerId,
    criticality: Criticality,
    error: RuntimeError,
    restart_count: u32,
    max_restarts: u32,
    consecutive_failures: u32,
    total_failures: u64,
    last_failure_time: Instant,
    stack_trace: Option<String>,
    resource_state: ResourceSnapshot,
}
```

Diagnostics are available via:
- `runtime.worker_diagnostics()` — returns all worker diagnostics.
- `runtime.worker_diagnostic(id)` — returns diagnostics for a specific worker.
- `adapter.on_worker_failure(id, diagnostic)` — callback on each failure.

## Panic Handling

If a worker thread panics:

1. The panic is caught by the supervision boundary.
2. The panic payload is extracted (if available).
3. A stack trace is captured (if configured).
4. The failure is classified as an error (not a clean exit).
5. The restart budget is checked and the worker is restarted or escalated.

Panics are treated as failures, not as special conditions. The same restart budget and escalation logic applies.

## Monitoring

The runtime exposes supervision metrics:

- `runtime.supervision_metrics()` returns:
  - `total_restarts`: Total worker restarts across all workers.
  - `active_restarts`: Currently in-progress restarts.
  - `failed_workers`: Workers that have exceeded their restart budget.
  - `degraded_features`: Features that are degraded due to optional worker failures.
  - `last_fatal_error`: The most recent fatal error (if any).

These metrics can be surfaced in engine debug overlays or logging systems.
