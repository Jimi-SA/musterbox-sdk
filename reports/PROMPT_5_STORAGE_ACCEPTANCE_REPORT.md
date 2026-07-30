# Prompt 5 — Durable Local Storage: Acceptance Report

**Date:** 2026-07-30
**Status:** COMPLETE
**Commit:** *(pending)*

---

## 1. Deliverables Checklist

| Deliverable | Status | Location |
|---|---|---|
| `musterbox-storage` crate | DONE | `crates/musterbox-storage/` |
| 25 MBX-STORAGE-NNN error codes | DONE | `src/error.rs` |
| 6-state StoredEventModel | DONE | `src/model.rs` |
| State transition matrix (10 valid) | DONE | `src/transition.rs` |
| `EventJournal` trait (18 methods) | DONE | `src/journal.rs` |
| MemoryEventJournal (in-memory) | DONE | `src/memory.rs` |
| SqliteEventJournal (WAL, bundled) | DONE | `src/sqlite.rs` |
| 4 RetrySchedule implementations | DONE | `src/retry.rs` |
| StorageClock (System / Manual) | DONE | `src/journal.rs` |
| CLI storage commands (6) | DONE | `crates/musterbox-cli/src/storage_commands.rs` |
| StorageTestHarness | DONE | `crates/musterbox-testkit/src/storage_harness.rs` |
| ADR-026 through ADR-032 | DONE | `docs/decisions/` |
| 12 documentation files | DONE | `docs/architecture/`, `docs/integration/`, etc. |

## 2. Test Results

| Crate | Tests | Status |
|---|---|---|
| musterbox-core | 19 | PASS |
| musterbox-config | 36 | PASS |
| musterbox-protocol | 177+32+16 | PASS |
| musterbox-runtime | 81 | PASS |
| musterbox-storage | 167 | PASS |
| musterbox-testkit | 10 | PASS |
| musterbox-client | 3 | PASS |
| musterbox-cli | 2 | PASS |
| **Total workspace** | **560** | **ALL PASS** |

## 3. Quality Gates

| Gate | Result |
|---|---|
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | PASS |
| `cargo test --workspace --all-features` | PASS (560 tests, 0 failures) |
| Backend coupling check | PASS |
| SQLite schema versioning | PASS |
| State transition validation | PASS |

## 4. Storage Architecture Summary

The `musterbox-storage` crate provides bounded, crash-safe local persistence for validated outbound events without depending on the MusterBox backend.

### Event State Machine
- **6 states**: Pending → Claimed → Acknowledged / Rejected / DeadLetter → Discarded
- **10 valid transitions** enforced by `validate_transition()`
- Terminal states: Acknowledged, Rejected, DeadLetter, Discarded

### Storage Backends
- **MemoryEventJournal**: `RwLock<HashMap<u64, StoredEvent>>`, no persistence, for testing
- **SqliteEventJournal**: `rusqlite` with bundled SQLite, WAL journal mode, busy_timeout(5000)

### Key Features
- **Batching**: Atomic batch append with rollback on duplicate
- **Leasing**: Claim with owner, lease duration, expiry detection
- **Retry**: Exponential / Linear / Fixed / NoRetry schedules with jitter
- **Retention**: Age-based and count-based cleanup (dry-run support)
- **Recovery**: Claim expiry recovery with dead-letter audit
- **Quota**: Enforced max pending events, max event size, max batch size, max DB bytes
- **Health**: Health check with quota pressure flag, diagnostics snapshot
- **Integrity**: SQLite `PRAGMA integrity_check`, schema version verification

### Error Codes
- `MBX-STORAGE-001`–`025`: InvalidConfig, EventNotFound, Duplicate, EventTooLarge, QuotaExceeded, InvalidTransition, BackendUnavailable, TransactionFailure, etc.

### State Transition Matrix
```
Pending       → Claimed, DeadLetter, Discarded
Claimed       → Pending, Acknowledged, Rejected, DeadLetter
Acknowledged  → (terminal)
Rejected      → Discarded
DeadLetter    → Pending, Discarded
Discarded     → (terminal)
```

## 5. Storage Isolation

- Zero HTTP/networking dependencies
- SQLite bundled via `rusqlite` (optional feature `sqlite`)
- No async/await, no tokio, no hyper
- `unsafe_code = "forbid"` enforced at workspace level
- All SDK crates remain backend-independent

## 6. Files Modified

- `crates/musterbox-storage/src/` — 8 source files (lib, error, model, transition, journal, memory, sqlite, retry)
- `crates/musterbox-cli/src/main.rs` — Added `storage` subcommand tree (6 commands)
- `crates/musterbox-cli/src/storage_commands.rs` — CLI storage command implementations
- `crates/musterbox-testkit/src/storage_harness.rs` — StorageTestHarness with 30+ test cases
- `crates/musterbox-testkit/src/lib.rs` — Added `storage_harness` module
- `scripts/check-isolation.sh` — Added storage-prohibited pattern checks
- `docs/decisions/ADR-026` through `ADR-032` — 7 new ADRs
- `docs/architecture/` — 3 architecture docs (Storage, EventJournal lifecycle, Runtime integration)
- `docs/integration/` — 3 integration guides (API, CLI, Error codes)
- `docs/security/` — 3 security docs (Trust model, Data policy, Corruption policy)
- `docs/compatibility/` — 1 schema versioning doc
- `docs/operations/` — 2 operations docs (Recovery, Compaction)
