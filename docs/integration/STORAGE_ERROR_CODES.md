# Storage Error Codes

All storage errors use the `MBX-STORAGE-NNN` prefix. The canonical source is
`StorageError` in `crates/musterbox-storage/src/error.rs`. The event journal
(`EventJournal`) returns this same `StorageError` enum — there is no separate
journal error namespace.

| Code | Name | Category | Severity | Retryable | Description |
|------|------|----------|----------|-----------|-------------|
| MBX-STORAGE-001 | `InvalidStorageConfiguration` | Configuration | Error | No | Invalid storage configuration |
| MBX-STORAGE-002 | `BackendUnavailable` | Backend | Critical | Yes | Backend unavailable |
| MBX-STORAGE-003 | `DatabaseOpenFailure` | Backend | Critical | Yes | Database open failure |
| MBX-STORAGE-004 | `MigrationFailure` | Maintenance | Critical | No | Migration failure |
| MBX-STORAGE-005 | `UnsupportedSchemaVersion` | Configuration | Error | No | Unsupported schema version |
| MBX-STORAGE-006 | `EventSerializationFailure` | Integrity | Error | No | Event serialization failure |
| MBX-STORAGE-007 | `EventValidationFailure` | Integrity | Warning | No | Event validation failure |
| MBX-STORAGE-008 | `DuplicateMessageConflict` | Concurrency | Warning | No | Duplicate message conflict |
| MBX-STORAGE-009 | `InvalidStateTransition` | State | Error | No | Invalid state transition |
| MBX-STORAGE-010 | `StorageQuotaExceeded` | Quota | Warning | No | Storage quota exceeded |
| MBX-STORAGE-011 | `EventTooLarge` | Quota | Warning | No | Event too large |
| MBX-STORAGE-012 | `BatchTooLarge` | Quota | Warning | No | Batch too large |
| MBX-STORAGE-013 | `ClaimConflict` | Concurrency | Warning | Yes | Claim conflict |
| MBX-STORAGE-014 | `LeaseOwnershipMismatch` | Concurrency | Error | No | Lease ownership mismatch |
| MBX-STORAGE-015 | `LeaseExpired` | Concurrency | Warning | Yes | Lease expired |
| MBX-STORAGE-016 | `EventNotFound` | State | Warning | No | Event not found |
| MBX-STORAGE-017 | `EventIntegrityFailure` | Integrity | Critical | No | Event integrity failure |
| MBX-STORAGE-018 | `RecordCorruption` | Corruption | Critical | No | Record corruption |
| MBX-STORAGE-019 | `DatabaseCorruption` | Corruption | Critical | No | Database corruption |
| MBX-STORAGE-020 | `RetentionFailure` | Maintenance | Error | Yes | Retention failure |
| MBX-STORAGE-021 | `CompactionFailure` | Maintenance | Error | Yes | Compaction failure |
| MBX-STORAGE-022 | `ReadOnlyStorage` | Configuration | Warning | No | Read-only storage |
| MBX-STORAGE-023 | `InvalidStoragePath` | Configuration | Error | No | Invalid storage path |
| MBX-STORAGE-024 | `TransactionFailure` | Backend | Error | Yes | Transaction failure |
| MBX-STORAGE-025 | `StorageInvariantViolation` | Corruption | Critical | No | Storage invariant violation |

## Metadata

- **Category** — `StorageErrorCategory`: `Configuration`, `Backend`,
  `Integrity`, `Quota`, `Concurrency`, `State`, `Corruption`, `Maintenance`.
- **Severity** — `StorageErrorSeverity`: `Warning`, `Error`, `Critical`.
- **Retryable** — use `StorageError::is_retryable()` to decide retry policy.

## Construction and accessors

Construct via the typed constructors (`StorageError::lease_expired(...)`,
`StorageError::db_open_failure(...)`, etc. — one per code) or the generic
`StorageError::new(code, message, category, severity, retryable)` for
backends that need custom codes. Accessors: `code()`, `message()`,
`category()`, `severity()`, `is_retryable()`. Display format is
`MBX-STORAGE-NNN: <message>`.

## Handling

Match on the code string for programmatic handling. Treat
`BackendUnavailable`, `DatabaseOpenFailure`, `ClaimConflict`, `LeaseExpired`,
`RetentionFailure`, `CompactionFailure`, and `TransactionFailure` as retryable;
corruption/integrity codes are terminal and warrant investigation.
