# Runtime Error Codes

All runtime errors use the `MBX-RUNTIME-NNN` prefix. The canonical source is
`RuntimeErrorCode` in `crates/musterbox-runtime/src/error.rs`.

| Code | Name | Severity | Retryable | Description |
|------|------|----------|-----------|-------------|
| MBX-RUNTIME-001 | `InvalidLifecycleTransition` | Warning | No | Invalid lifecycle transition |
| MBX-RUNTIME-002 | `RuntimeAlreadyStarted` | Warning | No | Runtime already started |
| MBX-RUNTIME-003 | `RuntimeNotRunning` | Warning | Yes | Runtime not running |
| MBX-RUNTIME-004 | `RuntimeStopping` | Warning | Yes | Runtime is stopping |
| MBX-RUNTIME-005 | `RuntimeStopped` | Warning | No | Runtime is stopped |
| MBX-RUNTIME-006 | `RuntimeFailed` | Critical | No | Runtime has failed |
| MBX-RUNTIME-007 | `CommandQueueFull` | Warning | Yes | Command queue full |
| MBX-RUNTIME-008 | `EventQueueFull` | Warning | Yes | Event queue full |
| MBX-RUNTIME-009 | `InvalidRuntimeConfiguration` | Warning | No | Invalid runtime configuration |
| MBX-RUNTIME-010 | `WorkerStartFailure` | Error | No | Worker start failure |
| MBX-RUNTIME-011 | `CriticalWorkerFailure` | Critical | No | Critical worker failure |
| MBX-RUNTIME-012 | `WorkerRestartExhausted` | Error | No | Worker restart exhausted |
| MBX-RUNTIME-013 | `ShutdownTimeout` | Error | No | Shutdown timeout |
| MBX-RUNTIME-014 | `CancellationRequested` | Warning | No | Cancellation requested |
| MBX-RUNTIME-015 | `CommandRejected` | Warning | No | Command rejected |
| MBX-RUNTIME-016 | `InvalidMessageCategory` | Warning | No | Invalid message category |
| MBX-RUNTIME-017 | `EventDeliveryFailure` | Error | No | Event delivery failure |
| MBX-RUNTIME-018 | `PanicContained` | Error | No | Panic contained |
| MBX-RUNTIME-019 | `ManualTickBudgetExhausted` | Warning | No | Manual tick budget exhausted |
| MBX-RUNTIME-020 | `RuntimeInvariantViolation` | Critical | No | Runtime invariant violation |

## Severity model

`ErrorSeverity` is a three-level taxonomy: `Warning`, `Error`, `Critical`
(serialized lowercase). Retryability is a per-code boolean; only the queue and
lifecycle-transition codes are retryable.

## Type

`RuntimeError` is serializable and carries:

- `code` — the `RuntimeErrorCode` above
- `message` — human-readable detail
- `correlation_id` — optional, set via `RuntimeError::with_correlation`
- `safe_details` — optional list of safe detail strings via `RuntimeError::with_detail`

Display format is `[MBX-RUNTIME-NNN] <message>`.

## Handling

Construct with `RuntimeError::new(code, message)`, then chain
`.with_correlation(...)` / `.with_detail(...)`. Match on the code for
programmatic handling; use `RuntimeErrorCode::severity()` and
`RuntimeErrorCode::is_retryable()` when deciding recovery actions.
