# SDK Lifecycle

```
Uninitialized → Starting → Running → Stopping → Stopped
                        ↘ Degraded → ...
                        ↘ Failed
```

## Phases

### 1. Initialize

```rust
let sdk = MusterBoxSdk::initialize(validated_config)?;
```

- Validates and stores configuration.
- Creates runtime, storage, and transport components.
- Does not connect to backend.

### 2. Start

```rust
sdk.start()?;
```

- Transitions through `Starting` to `Running`.
- Opens storage, connects transport.
- Begins event buffering.

### 3. Active use

```rust
sdk.authenticate(identifier, password)?;        // Establish session
sdk.submit_event("event_type", b"payload")?;    // Queue event
sdk.poll_events(100);                           // Drain pending events
sdk.tick(TickBudget::default())?;               // Advance internal clock
let status = sdk.status();                      // Snapshot state
let diag = sdk.diagnostics_json();              // JSON diagnostics
```

### 4. Shutdown

```rust
sdk.shutdown(ShutdownMode::Graceful)?;   // Flush + wait
sdk.shutdown(ShutdownMode::Immediate)?;  // Immediate close
```

- Drains event queue (graceful only).
- Closes transport connection.
- Closes storage.
- Transitions to `Stopped`.

## State transitions

| From | To | Trigger |
|---|---|---|
| Uninitialized | Starting | `MusterBoxSdk::initialize` |
| Starting | Running | `start()` |
| Running | Stopping | `shutdown()` |
| Stopping | Stopped | Internal completion |
| Running | Degraded | Transport/storage degraded |
| Any | Stopped | `shutdown(Immediate)` / drop |
| Any | Failed | Unrecoverable error |

## Session status

`SessionStatus` reports whether a session is authenticated and the SDK-owned
`session_id` (empty until `authenticate` succeeds). Consumers must read it from
here rather than fabricate a session identifier.
