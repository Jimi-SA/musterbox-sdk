# Storage Architecture

## Overview

The MusterBox SDK storage layer provides a durable event journal abstraction for
Prompt 5 message persistence. Every inbound and outbound message is captured as
an immutable event record before any processing occurs, enabling crash recovery,
audit logging, and future transport retries.

The storage layer is **not** a message queue. It is a append-only journal that
records canonical envelope bytes alongside metadata. Stored data is never
trusted blindly; every record is revalidated on read.

## Core Trait: `EventJournal`

All backends implement the `EventJournal` trait:

```
┌─────────────────────────────────────────────────────┐
│                  EventJournal                        │
├─────────────────────────────────────────────────────┤
│ + append(message_id, envelope, fingerprints, …)     │
│ + append_batch(requests)   → Vec<StoredEvent>       │
│ + claim_pending(request)   → ClaimedBatch           │
│ + acknowledge(request)     → Result<()>             │
│ + reject(request)          → Result<()>             │
│ + release_claim(request)   → Result<()>             │
│ + dead_letter(id, code, msg, now_ms) → Result<()>   │
│ + discard(id, now_ms)      → Result<()>             │
│ + recover_expired_claims() → RecoveryReport         │
│ + run_retention(age, count) → RetentionReport       │
│ + compact(now_ms, dry_run) → CompactionReport       │
│ + health()                 → StorageHealth          │
│ + diagnostics()            → StorageDiagnostics     │
│ + quota_status()           → QuotaStatus            │
│ + close()                  → Result<()>             │
└─────────────────────────────────────────────────────┘
```

Two implementations ship with the SDK:

| Backend             | Feature Flag | Persistence | Use Case                   |
|---------------------|--------------|-------------|----------------------------|
| `MemoryEventJournal`| `memory`     | Ephemeral   | Tests, sandboxing, dev     |
| `SqliteEventJournal`| `sqlite`     | Durable     | Production, device storage |

## Data Flow

```
 ┌──────────────┐
 │  Game Engine  │
 │  (producer)   │
 └──────┬───────┘
        │ create_event()
        ▼
 ┌──────────────┐
 │   Runtime     │
 │  (dispatch)   │
 └──────┬───────┘
        │ append(canonical_bytes, meta)
        ▼
 ┌──────────────────────────────────────────┐
 │           EventJournal (backend)          │
 │  ┌──────────┐  ┌───────────────┐         │
 │  │  Events   │  │ Index/Counter │         │
 │  │  (blob)   │  │  (metadata)   │         │
 │  └──────────┘  └───────────────┘         │
 └──────────────────────┬───────────────────┘
                        │
                        │ claim() / acknowledge()
                        ▼
              ┌──────────────────┐
              │  Transport Worker │
              │  (future)         │
              └──────────────────┘
```

### Step-by-step flow:

1. **Producer** creates a message through the SDK API.
2. **Runtime** serializes the message to canonical envelope bytes and records
   metadata (session, game, sequence number, fingerprints).
3. **Runtime** calls `append()` on the active `EventJournal`.
4. Backend assigns a `storage_id` and stores the record with state `PENDING`.
5. A transport worker (when present) calls `claim_pending(ClaimRequest)` to
   lease a batch of `PENDING` events for delivery.
6. On successful delivery, the worker calls `acknowledge()`.
7. On permanent failure, the worker calls `reject()` or `dead_letter()`.
8. On retriable failure, the worker releases the claim; expired leases are
   reclaimed by an explicit `recover_expired_claims()` call.

## Feature Flags

```toml
[features]
default = ["sqlite"]

sqlite = ["dep:rusqlite"]      # Enables SqliteEventJournal
memory = []                    # Enables MemoryEventJournal
storage-test-hooks = []        # Test-only hooks
```

At least one backend feature must be enabled. The runtime selects the backend
based on the highest-priority feature available:

```
sqlite > memory
```

If no backend feature is enabled, the crate fails to compile.

## Dependency Graph

```
┌─────────────────────────────────────────────────────┐
│                crate: musterbox-storage              │
│                                                      │
│  ┌─────────────┐   ┌─────────────────────────┐      │
│  │  protocol   │──▶│  EventJournal trait     │      │
│  │  (canonical)│   └──────┬──────────────┐   │      │
│  └─────────────┘          │              │   │      │
│                    ┌──────▼─────┐  ┌─────▼──────┐  │
│                    │ memory     │  │ sqlite     │  │
│                    │ (mem)      │  │ (rusqlite) │  │
│                    └────────────┘  └─────┬──────┘  │
│                                          │         │
└──────────────────────────────────────────┼─────────┘
                                           ▼
                                     SQLite (SQLCipher-capable)
```

## Key Design Constraints

1. **Append-only**: Events are never mutated after write. State transitions
   update a metadata column; the canonical envelope bytes are immutable.
2. **Revalidation on read**: Every record is verified against its fingerprint
   when read. Tampered records are rejected.
3. **No secrets**: The journal stores canonical bytes and metadata only. No
   credentials, tokens, or private keys are persisted.
4. **Bounded growth**: Retention policies and compaction enforce disk quotas.
5. **Schema versioned**: Each backend tracks a schema version and supports
   forward migration.

## File Map

```
crates/musterbox-storage/src/
├── lib.rs             # Crate root, STORAGE_SCHEMA_VERSION
├── journal.rs         # EventJournal trait, request/response types
├── model.rs           # StoredEvent, state machine, StorageConfig, reports
├── transition.rs      # State transition validation
├── retry.rs           # Retry/dead-letter budget helpers
├── memory.rs          # MemoryEventJournal (feature: memory)
├── sqlite.rs          # SqliteEventJournal (feature: sqlite)
└── error.rs           # MBX-STORAGE error codes
```
