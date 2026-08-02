# SDK Lifecycle

```
Uninitialized → Initialized → Running → ShuttingDown → ShutDown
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

- Transitions to `Running`.
- Opens storage, connects transport.
- Begins event buffering.

### 3. Active use

```rust
sdk.submit_event("event_type", b"payload")?;   // Queue event
sdk.poll_events(100)?;                          // Drain pending events
sdk.tick(budget)?;                              // Advance internal clock
let status = sdk.status()?;                     // Snapshot state
let diag = sdk.diagnostics_json()?;             // JSON diagnostics
```

### 4. Shutdown

```rust
sdk.shutdown(ShutdownMode::Graceful)?;   // Flush + wait
sdk.shutdown(ShutdownMode::Forced)?;     // Immediate close
```

- Drains event queue (graceful only).
- Closes transport connection.
- Closes storage.
- Transitions to `ShutDown`.

## State transitions

| From | To | Trigger |
|---|---|---|
| Uninitialized | Initialized | `MusterBoxSdk::initialize` |
| Initialized | Running | `start()` |
| Running | ShuttingDown | `shutdown()` |
| ShuttingDown | ShutDown | Internal completion |
| Any | ShutDown | `shutdown(Forced)` / drop |
