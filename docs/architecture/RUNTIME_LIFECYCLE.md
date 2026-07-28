# MusterBox SDK Runtime Lifecycle

## State Machine

The runtime follows a strict lifecycle state machine with well-defined transitions. All state changes are atomic and observable.

```
                    ┌──────────────────────────────────────┐
                    │                                      │
                    ▼                                      │
            ┌──────────────┐                              │
            │              │                              │
            │  Constructed │                              │
            │              │                              │
            └──────┬───────┘                              │
                   │                                      │
                   │ start()                              │
                   ▼                                      │
            ┌──────────────┐                              │
            │              │                              │
            │   Running    │◄──────────────────────┐     │
            │              │                       │     │
            └──────┬───────┘                       │     │
                   │                               │     │
                   │ shutdown()                    │     │
                   │ or fatal error                │     │
                   ▼                               │     │
            ┌──────────────┐                       │     │
            │              │                       │     │
            │  Stopping    │                       │     │
            │              │                       │     │
            └──────┬───────┘                       │     │
                   │                               │     │
                   │ all workers joined            │     │
                   ▼                               │     │
            ┌──────────────┐                       │     │
            │              │                       │     │
            │   Stopped    │                       │     │
            │              │                       │     │
            └──────────────┘                       │     │
                                                   │     │
                   restart() ──────────────────────┘     │
                                                         │
                   reset() ──────────────────────────────┘
                          (only from Stopped)
```

## State Definitions

### Constructed

The runtime has been created but not started. Resources are allocated (queues, worker pool metadata) but no threads are spawned.

**Entry conditions:**
- `Runtime::new_threaded()` or `Runtime::new_manual()` completed successfully.

**Allowed operations:**
- `start()` — transitions to Running.
- `reset()` — reinitializes the runtime (returns to Constructed).
- `status()` — returns current state.

**Blocked operations:**
- `poll()` — returns `MBX-RUNTIME-001` (not running).
- `send_command()` — returns `MBX-RUNTIME-001`.

### Running

The runtime is actively processing commands and events. Workers are spawned and processing. The adapter is available for callbacks during `poll()`.

**Entry conditions:**
- `start()` called from Constructed state.

**Allowed operations:**
- `poll()` — drains events, invokes adapter.
- `send_command()` — enqueues commands for workers.
- `shutdown()` — initiates graceful shutdown (transitions to Stopping).
- `worker_diagnostics()` — returns worker health information.
- `queue_metrics()` — returns queue fill levels.

**Blocked operations:**
- `start()` — returns `MBX-RUNTIME-002` (already running).
- `reset()` — returns `MBX-RUNTIME-003` (must stop first).

**Internal behavior:**
- Workers process commands from the Command Queue.
- Workers enqueue results into the Event Queue.
- `poll()` drains the Event Queue and invokes adapter methods.
- The supervisor monitors worker health.

### Stopping

The runtime is shutting down. No new commands are accepted. In-flight commands may complete (if graceful). Workers are being cancelled and joined.

**Entry conditions:**
- `shutdown()` called from Running state.
- Fatal error (critical worker failure exceeding restart budget).

**Allowed operations:**
- `poll()` — drains remaining events (adapter receives `on_shutdown_initiated()`).
- `worker_diagnostics()` — returns current worker state.
- `status()` — returns current state.

**Blocked operations:**
- `send_command()` — returns `MBX-RUNTIME-004` (shutting down).
- `start()` — returns `MBX-RUNTIME-005` (shutting down).
- `reset()` — returns `MBX-RUNTIME-006` (must wait for stopped).

**Internal behavior:**
- Cancellation flag is set.
- Command queue is closed to new entries.
- Optional workers are cancelled first, then Restartable, then Critical.
- Workers are joined with a timeout.
- Adapter's `on_shutdown_initiated()` is called.

### Stopped

The runtime has fully shut down. All workers have joined (or timed out). No resources are held beyond the runtime object itself.

**Entry conditions:**
- All workers joined or timed out in Stopping state.

**Allowed operations:**
- `reset()` — reinitializes the runtime (returns to Constructed).
- `status()` — returns current state.
- `restart()` — shorthand for reset + start.

**Blocked operations:**
- `poll()` — returns `MBX-RUNTIME-007` (stopped).
- `send_command()` — returns `MBX-RUNTIME-007`.
- `shutdown()` — returns `MBX-RUNTIME-008` (already stopped).

## Transitions

| From | To | Trigger | Code Path |
|---|---|---|---|
| Constructed | Running | `start()` | Spawn workers, begin processing |
| Constructed | Constructed | `reset()` | Reinitialize metadata |
| Running | Stopping | `shutdown()` | Set cancellation flag, begin drain |
| Running | Stopping | Fatal error | Critical worker budget exhausted |
| Running | Running | Worker restart | Supervisor restarts failed worker |
| Stopping | Stopped | All workers joined | Final cleanup |
| Stopping | Stopped | Join timeout | Workers forcibly marked as stuck |
| Stopped | Constructed | `reset()` | Reinitialize all resources |
| Stopped | Running | `restart()` | Reset then start |

## Mode-Specific Behavior

### Threaded Mode

- `start()` spawns the background thread pool.
- Background thread drives `update()` at configured interval.
- `poll()` must be called from the main thread.
- `shutdown()` stops the background thread and joins workers.
- `stop()` joins the background thread.

### Manual Mode

- `start()` marks the runtime as Running but spawns no threads.
- The caller must call `update()` to drive command processing.
- The caller must call `poll()` to drain events.
- `shutdown()` marks the runtime as Stopping and sets cancellation.
- `stop()` performs final cleanup (no thread join needed).

## Error Codes During Lifecycle

| Code | Meaning |
|---|---|
| MBX-RUNTIME-001 | Operation requires Running state |
| MBX-RUNTIME-002 | Runtime is already Running |
| MBX-RUNTIME-003 | Must stop before reset |
| MBX-RUNTIME-004 | Cannot send commands while stopping |
| MBX-RUNTIME-005 | Cannot start while stopping |
| MBX-RUNTIME-006 | Must wait for Stopped before reset |
| MBX-RUNTIME-007 | Runtime is stopped |
| MBX-RUNTIME-008 | Runtime is already stopped |

## Timing Constraints

| Transition | Expected Duration | Maximum Duration |
|---|---|---|
| Constructed → Running | < 10ms | 100ms |
| Running → Stopping | < 1ms | 10ms |
| Stopping → Stopped (graceful) | < 5s | 30s |
| Stopping → Stopped (forced) | < 1s | 5s |
| Stopped → Constructed (reset) | < 10ms | 100ms |
