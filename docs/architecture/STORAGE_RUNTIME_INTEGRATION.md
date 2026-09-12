# Storage Runtime Integration

## Overview

The storage layer plugs into the SDK through the outbound event pipeline
(`OutboundPipeline` in `crates/musterbox-client/src/pipeline.rs`). Events
submitted through the SDK handle are persisted to the configured `EventJournal`
backend before transport delivery. This document describes how storage is
initialized, how the runtime modes interact with it, and how recovery and
compaction are triggered.

## Where Storage Lives

```
  ┌──────────────────────────────────────────────────────────┐
  │                   musterbox-sdk handle                    │
  │                                                           │
  │  ┌─────────────────────────────────────────────────────┐  │
  │  │            OutboundPipeline (client crate)           │  │
  │  │  submit_event() ──▶ EventJournal.append()            │  │
  │  │                  ──▶ EventPlane (transport)          │  │
  │  └──────────────┬──────────────────────┬───────────────┘  │
  │                 │                      │                  │
  │                 ▼                      ▼                  │
  │        ┌─────────────────┐    ┌──────────────────┐        │
  │        │ EventJournal     │    │  EventPlane (WS) │        │
  │        │ (memory|sqlite)  │    │  transport       │        │
  │        └─────────────────┘    └──────────────────┘        │
  └──────────────────────────────────────────────────────────┘
```

The runtime crate (`musterbox-runtime`) is transport/storage-agnostic: it
processes commands and events through a message bus and does not manage the
journal. Storage lifecycle, recovery, and compaction are driven by the pipeline
and the caller.

## Runtime Modes

| Mode     | Description                              | Storage Behavior              |
|----------|------------------------------------------|-------------------------------|
| Manual   | Caller drives the event loop via `tick()` | No background activity; caller triggers recovery/compaction |
| Threaded | Runtime spawns a background worker       | Background delivery loop; recovery is explicit |

In both modes, persistence is synchronous with `submit_event`/`append`; the
journal is the durable record of events before any transport attempt.

## Storage Lifecycle

```
  pipeline.new(journal, plane, session, config)
       │
       ▼
  ┌──────────────────────┐
  │ pipeline.start()      │
  │ status: Running       │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ submit_event(...)     │
  │  → journal.append()   │  (durable before send)
  │  → plane.send()       │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ pipeline.stop()       │
  │ flush, drain          │
  │ journal.close()       │
  └──────────────────────┘
```

### Responsibilities

1. **Persistence before delivery** — every submitted event is appended to the
   journal before transport send.
2. **Crash recovery** — expired claims are reverted by
   `pipeline.recover_expired_claims()` / `journal.recover_expired_claims()`.
3. **Retention & compaction** — run on demand via
   `journal.run_retention()` / `journal.compact()` or the CLI
   (`musterbox storage compact`).

There is no background compaction thread; schedule compaction externally
(e.g. cron) or call it explicitly during low-traffic windows.

## Recovery

Recovery of expired claims is available through the pipeline and journal:

```rust
// Recover expired claims (returns number of claims reverted to pending)
let recovered: u64 = pipeline.recover_expired_claims()?;

// Direct journal access
let report = journal.recover_expired_claims(now_ms)?;
```

Recovery is not automatic — the caller invokes it at startup (or on a
schedule). It is idempotent and safe to call repeatedly.

## Compaction

Compaction is invoked on the journal directly:

```rust
use musterbox_storage::journal::EventJournal;

let dry_run = journal.compact(now_ms, true)?;   // preview only
let report  = journal.compact(now_ms, false)?;  // apply
```

or via the CLI:

```bash
musterbox storage compact --db ./data/musterbox.db --dry-run
musterbox storage compact --db ./data/musterbox.db
```

## Shutdown

Shutdown must drain pending work before closing the journal:

1. Stop accepting new submissions (`pipeline.stop()`).
2. Flush in-flight batches.
3. Close the journal (`journal.close()`), which flushes and releases resources.
4. The SDK handle's `shutdown(ShutdownMode::Graceful)` coordinates this
   sequence for pipeline-backed configurations.

## Readiness

Readiness depends on whether the configured backend is available at startup:

- **SQLite backend**: opening the database (and running schema migrations) is
  synchronous; a failure surfaces as `MBX-STORAGE-003` (DatabaseOpenFailure).
- **Memory backend**: always available; no persistence.

## Related Documents

- `docs/integration/STORAGE_API_GUIDE.md` — the `EventJournal` trait surface.
- `docs/operations/STORAGE_RECOVERY.md` — crash recovery procedures.
- `docs/operations/STORAGE_COMPACTION.md` — retention and compaction.
- `docs/compatibility/STORAGE_SCHEMA_VERSIONING.md` — schema versioning.
