# Storage Runtime Integration

## Overview

The storage layer integrates with the MusterBox SDK runtime through a dedicated
storage worker. This document describes how the runtime initializes, manages,
and shuts down the storage subsystem, and how the storage mode affects overall
system readiness.

## Runtime Modes

The SDK operates in two runtime modes. Storage integration differs between them:

| Mode     | Description                              | Storage Behavior           |
|----------|------------------------------------------|----------------------------|
| Manual   | Caller drives the event loop explicitly  | No background threads      |
| Threaded | Runtime spawns background workers        | Storage worker runs async  |

```
┌──────────────────────────────────────────────────────────┐
│                     Runtime                              │
│                                                          │
│  ┌──────────────┐         ┌────────────────────────┐    │
│  │ Message Bus   │◀───────▶│   Dispatch Loop        │    │
│  └──────┬───────┘         └───────────┬────────────┘    │
│         │                             │                  │
│         │           ┌─────────────────┘                  │
│         │           │                                    │
│         ▼           ▼                                    │
│  ┌──────────────────────────────┐                       │
│  │       Storage Worker          │  (threaded only)     │
│  │  ┌──────────┐ ┌───────────┐  │                       │
│  │  │ Recovery │ │ Compaction│  │                       │
│  │  └──────────┘ └───────────┘  │                       │
│  └──────────────┬───────────────┘                       │
│                 │                                        │
│                 ▼                                        │
│  ┌──────────────────────────────┐                       │
│  │      EventJournal (backend)  │                       │
│  └──────────────────────────────┘                       │
└──────────────────────────────────────────────────────────┘
```

## Storage Worker

The storage worker is the runtime component responsible for background storage
operations. It runs only in threaded mode.

### Responsibilities

1. **Startup recovery** — scan for expired claims and revert to PENDING.
2. **Periodic compaction** — run compaction on a configurable schedule.
3. **Health monitoring** — check journal health at regular intervals.
4. **Retention enforcement** — prune terminal events exceeding retention age.

### Worker Lifecycle

```
  runtime.start()
       │
       ▼
  ┌──────────────────┐
  │ storage.init()    │
  │ open database     │
  │ run migrations    │
  └────────┬─────────┘
           │
           ▼
  ┌──────────────────┐
  │ recovery.scan()   │
  │ revert expired    │
  │ claims to PENDING │
  └────────┬─────────┘
           │
           ▼
  ┌──────────────────┐
  │ worker.start()    │
  │ spawn background  │
  │ tasks             │
  └────────┬─────────┘
           │
           │  ... running ...
           │
           ▼
  ┌──────────────────┐
  │ runtime.stop()    │
  │ worker.shutdown() │
  │ flush pending     │
  │ close database    │
  └──────────────────┘
```

## Readiness Modes

The runtime supports three readiness modes that control how the storage layer
affects startup behavior:

### Durable-Required

```
  startup
    │
    ▼
  open SQLite
    │
    ├─ success ──▶ ready
    │
    └─ failure ──▶ MBX-STORAGE-050 (Backend Unavailable)
                   startup ABORTS
```

The runtime will not start unless a durable backend is available and healthy.
This is the default for production builds.

### Durable-Preferred

```
  startup
    │
    ▼
  open SQLite
    │
    ├─ success ──▶ ready (durable)
    │
    └─ failure ──▶ fallback to MemoryJournal
                   warn: durable storage unavailable
                   ready (ephemeral)
```

The runtime prefers durable storage but falls back to in-memory if unavailable.
Useful for development and testing environments.

### Memory-Only

```
  startup
    │
    ▼
  create MemoryJournal
    │
    └─ always ──▶ ready (ephemeral)
```

No persistence attempted. All events are lost on shutdown. Used exclusively
for testing and sandboxing.

## Manual Mode Integration

In manual mode, the caller is responsible for all storage operations. The
runtime does not spawn any background threads.

```
  let journal = SqliteJournal::open(path)?;
  let mut runtime = Runtime::manual(journal);

  // Caller drives each step:
  runtime.recover()?;          // one-time startup recovery
  runtime.append(event)?;      // append events explicitly
  let lease = runtime.claim(10)?;  // claim events manually
  runtime.acknowledge(lease)?;     // acknowledge delivery
  runtime.compact()?;          // run compaction when needed
  runtime.shutdown()?;         // close cleanly
```

### Manual Mode Responsibilities

| Operation     | Who Calls    | When                      |
|---------------|-------------|---------------------------|
| Recovery      | Caller       | Once at startup           |
| Append        | Caller       | On each outbound message  |
| Claim         | Caller       | Before transport send     |
| Acknowledge   | Caller       | After successful delivery |
| Compact       | Caller       | Periodically or on demand |
| Shutdown      | Caller       | At application exit       |

## Threaded Mode Integration

In threaded mode, the runtime manages storage automatically:

```
  let journal = SqliteJournal::open(path)?;
  let runtime = Runtime::threaded(journal, config);

  // Runtime handles:
  // - startup recovery (blocking, completes before ready)
  // - background compaction (periodic)
  // - health checks (periodic)
  // - graceful shutdown (drains pending work)

  runtime.await_ready().await?;  // block until recovered
  runtime.send(event).await?;    // append + dispatch
```

## Startup Sequence (Threaded)

```
  ┌─────────────────────────────────────────────────┐
  │ Phase 1: INITIALIZATION                          │
  │                                                   │
  │  1. Resolve backend from feature flags            │
  │  2. Open database / create memory store           │
  │  3. Run schema migrations if needed               │
  │  4. Verify schema version compatibility           │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 2: RECOVERY                                │
  │                                                   │
  │  5. Scan for CLAIMED events with expired leases   │
  │  6. Revert expired claims to PENDING              │
  │  7. Check retry_count against max_retry_count     │
  │  8. Dead-letter events exceeding retry limit      │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: READY                                   │
  │                                                   │
  │  9. Signal runtime ready                          │
  │ 10. Start background compaction timer             │
  │ 11. Start health check timer                      │
  │ 12. Accept new events and claims                  │
  └─────────────────────────────────────────────────┘
```

## Shutdown Sequence

```
  ┌─────────────────────────────────────────────────┐
  │ Phase 1: STOP ACCEPTING                          │
  │                                                   │
  │  1. Reject new append() calls                     │
  │  2. Wait for in-flight append() calls to finish   │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 2: DRAIN                                   │
  │                                                   │
  │  3. Wait for in-flight claim/ack operations       │
  │  4. Cancel background timers                      │
  └──────────────────────┬──────────────────────────┘
                         │
                         ▼
  ┌─────────────────────────────────────────────────┐
  │ Phase 3: CLOSE                                   │
  │                                                   │
  │  5. Flush any pending WAL writes (SQLite)         │
  │  6. Close database connection                     │
  │  7. Release file locks                            │
  └─────────────────────────────────────────────────┘
```

## Error Handling During Runtime Integration

| Phase      | Error                          | Runtime Action                 |
|------------|--------------------------------|--------------------------------|
| Init       | MBX-STORAGE-050                | Abort or fallback per mode     |
| Recovery   | MBX-STORAGE-060                | Log warning, continue          |
| Recovery   | MBX-STORAGE-040 (corrupt)      | Dead-letter corrupt records    |
| Running    | MBX-STORAGE-070 (disk full)    | Pause appends, alert operator  |
| Shutdown   | MBX-STORAGE-080 (flush fail)   | Retry 3x, then force close     |
| Any        | MBX-STORAGE-001 (generic)      | Log and propagate to caller    |

## Configuration

```rust
pub struct StorageConfig {
    /// Readiness mode
    pub readiness: ReadinessMode,
    /// Maximum time to wait for recovery before aborting
    pub recovery_timeout: Duration,
    /// Compaction interval (threaded mode only)
    pub compaction_interval: Duration,
    /// Maximum events per claim batch
    pub claim_batch_size: usize,
    /// Lease duration for claimed events
    pub lease_duration: Duration,
    /// Maximum retry count before dead-lettering
    pub max_retry_count: u32,
}

pub enum ReadinessMode {
    DurableRequired,
    DurablePreferred,
    MemoryOnly,
}
```
