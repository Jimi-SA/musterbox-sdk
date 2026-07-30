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
│ + append(event)         → EventId                   │
│ + claim(batch_size)     → Vec<Lease>                │
│ + acknowledge(event_id) → Result<()>                │
│ + reject(event_id)      → Result<()>                │
│ + dead_letter(event_id) → Result<()>                │
│ + discard(event_id)     → Result<()>                │
│ + retention(policy)     → RetentionReport           │
│ + compact()             → CompactionReport          │
│ + health()              → JournalHealth             │
│ + schema_version()      → SchemaVersion             │
└─────────────────────────────────────────────────────┘
```

Two implementations ship with the SDK:

| Backend        | Feature Flag         | Persistence | Use Case                    |
|----------------|----------------------|-------------|-----------------------------|
| `MemoryJournal`| `storage-memory`     | Ephemeral   | Tests, sandboxing, dev      |
| `SqliteJournal`| `storage-sqlite`     | Durable     | Production, device storage  |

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
   metadata (event kind, timestamp, conversation ID, fingerprint).
3. **Runtime** calls `append()` on the active `EventJournal`.
4. Backend assigns an `EventId` and stores the record with state `PENDING`.
5. A transport worker (when present) calls `claim()` to lease a batch of
   `PENDING` events for delivery.
6. On successful delivery, the worker calls `acknowledge()`.
7. On permanent failure, the worker calls `reject()` or `dead_letter()`.
8. On retriable failure, the worker drops the lease; expired claims are
   automatically reclaimed during recovery.

## Feature Flags

```toml
[features]
default = ["storage-sqlite"]

storage-memory = []       # Enables MemoryJournal
storage-sqlite = ["dep:rusqlite", "dep:tokio"]  # Enables SqliteJournal
storage-retain = []       # Enables retention and compaction commands
storage-recover = []      # Enables crash recovery at startup
```

At least one storage backend feature must be enabled. The runtime selects the
backend based on the highest-priority feature available:

```
storage-sqlite > storage-memory
```

If no backend feature is enabled, the crate fails to compile.

## Dependency Graph

```
┌─────────────────────────────────────────────┐
│                crate: musterbox-sdk          │
│                                              │
│  ┌──────────┐   ┌──────────────────────┐    │
│  │ envelope  │──▶│   storage (this)     │    │
│  └──────────┘   └──────┬───────────────┘    │
│                        │                    │
│              ┌─────────┴─────────┐          │
│              ▼                   ▼          │
│     ┌──────────────┐  ┌───────────────┐    │
│     │ storage-memory│  │ storage-sqlite│    │
│     └──────────────┘  └───────┬───────┘    │
│                               │             │
│                    ┌──────────┴──────────┐  │
│                    ▼                     ▼  │
│               ┌─────────┐  ┌──────────┐    │
│               │rusqlite  │  │  tokio   │    │
│               └─────────┘  └──────────┘    │
└─────────────────────────────────────────────┘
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
src/storage/
├── mod.rs              # Re-exports, feature gates
├── journal.rs          # EventJournal trait definition
├── event.rs            # EventId, EventState, EventRecord
├── lease.rs            # Lease type for claim/acknowledge
├── memory.rs           # MemoryJournal (feature: storage-memory)
├── sqlite/
│   ├── mod.rs          # SqliteJournal constructor, feature gate
│   ├── schema.rs       # CREATE TABLE, indexes
│   ├── migrate.rs      # Schema versioning and migrations
│   └── queries.rs      # Prepared statements
├── retention.rs        # RetentionPolicy, RetentionReport
├── compact.rs          # Compaction logic
├── health.rs           # JournalHealth, corruption detection
└── error.rs            # MBX-STORAGE error codes
```
