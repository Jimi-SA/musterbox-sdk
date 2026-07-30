# Storage Error Codes

## Overview

All storage errors use the `MBX-STORAGE-NNN` naming convention. Errors are
organized into categories and severity levels. Each code includes a retry
indicator.

## Error Code Table

### Category: Generic (001–009)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-001   | GenericError         | Unspecified storage error                     | Medium   | No    |
| MBX-STORAGE-002   | NotImplemented       | Operation not supported by this backend       | High     | No    |
| MBX-STORAGE-003   | Timeout              | Operation timed out                           | Medium   | Yes   |
| MBX-STORAGE-004   | PermissionDenied     | Insufficient filesystem permissions           | High     | No    |
| MBX-STORAGE-005   | InvalidArgument      | Bad parameter value                           | Low      | No    |
| MBX-STORAGE-006   | SerializationFailed  | Cannot serialize event to canonical form       | High     | No    |
| MBX-STORAGE-007   | DeserializationFailed| Cannot deserialize stored event bytes         | High     | No    |
| MBX-STORAGE-008   | FingerprintMismatch  | Stored fingerprint does not match recompute   | Critical | No    |
| MBX-STORAGE-009   | CapacityExceeded     | Backend storage limit reached                 | High     | Yes   |

### Category: State Transition (010–019)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-010   | InvalidTransition    | Requested state transition not allowed        | Medium   | No    |
| MBX-STORAGE-011   | EventNotFound        | Event ID does not exist in journal            | High     | No    |
| MBX-STORAGE-012   | AlreadyTerminal      | Event already in terminal state               | Low      | No    |
| MBX-STORAGE-013   | WrongState           | Event not in expected state for operation     | Medium   | No    |
| MBX-STORAGE-014   | DuplicateAppend      | Duplicate event detected (deduplicated)       | Low      | No    |
| MBX-STORAGE-015   | LeaseExpired         | Claim lease has expired                       | Medium   | Yes   |
| MBX-STORAGE-016   | LeaseConflict        | Cannot claim: event claimed by another worker | Medium   | Yes   |
| MBX-STORAGE-017   | RetryLimitExceeded   | Max retry count exceeded, dead-lettering      | High     | No    |
| MBX-STORAGE-018   | TransactionFailed    | Database transaction rolled back              | High     | Yes   |
| MBX-STORAGE-019   | ConcurrentModification| Multiple writers conflicted on same record   | Medium   | Yes   |

### Category: Claim and Lease (020–029)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-020   | ClaimConflict        | Batch claim failed due to concurrent claim    | Medium   | Yes   |
| MBX-STORAGE-021   | EmptyClaim           | No PENDING events available for claim         | Low      | Yes   |
| MBX-STORAGE-022   | InvalidLeaseDuration | Lease duration out of allowed range           | Low      | No    |
| MBX-STORAGE-023   | BatchTooLarge        | Claim batch exceeds maximum allowed size      | Low      | No    |
| MBX-STORAGE-024   | LeaseOwnerMismatch   | Acknowledge from non-owner worker             | Medium   | No    |
| MBX-STORAGE-025   | LeaseRecoveryFailed  | Cannot recover expired lease                  | High     | Yes   |

### Category: Backend and Infrastructure (030–039)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-030   | BackendUnavailable   | Storage backend not initialized               | Critical | Yes   |
| MBX-STORAGE-031   | DatabaseLocked       | SQLite database locked by another process     | High     | Yes   |
| MBX-STORAGE-032   | DiskFull             | No space remaining on storage volume          | Critical | Yes   |
| MBX-STORAGE-033   | IoError              | Underlying I/O error                          | High     | Yes   |
| MBX-STORAGE-034   | ConnectionLost       | Database connection lost                      | High     | Yes   |
| MBX-STORAGE-035   | SchemaIncompatible   | Database schema version mismatch              | Critical | No    |

### Category: Corruption (040–049)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-040   | RecordCorruption     | Individual event record corrupt               | High     | No    |
| MBX-STORAGE-041   | IndexCorruption      | Index or constraint violation detected        | High     | No    |
| MBX-STORAGE-042   | DatabaseCorruption   | Database-level corruption detected            | Critical | No    |
| MBX-STORAGE-043   | MigrationCorruption  | Schema migration left inconsistent state      | Critical | No    |

### Category: Operations (050–059)

| Code              | Name                 | Description                                   | Severity | Retry |
|-------------------|----------------------|-----------------------------------------------|----------|-------|
| MBX-STORAGE-050   | StartupFailed        | Storage initialization failed at startup      | Critical | No    |
| MBX-STORAGE-051   | ShutdownFailed       | Storage failed to shut down cleanly           | High     | Yes   |
| MBX-STORAGE-052   | RecoveryFailed       | Crash recovery procedure failed               | Critical | No    |
| MBX-STORAGE-053   | CompactionFailed     | Compaction operation failed                   | Medium   | Yes   |
| MBX-STORAGE-054   | RetentionFailed      | Retention policy enforcement failed           | Medium   | Yes   |
| MBX-STORAGE-055   | IntegrityCheckFailed | Health check found integrity issues           | High     | No    |

## Severity Levels

| Level      | Impact                                        | Action                    |
|------------|-----------------------------------------------|---------------------------|
| Critical   | Data loss risk or system unusable             | Immediate operator alert  |
| High       | Significant功能受损 but recoverable           | Log and retry/alert       |
| Medium     | Degraded operation                            | Log and retry             |
| Low        | Minor issue, no functional impact             | Log only                  |

## Retry Strategy

```
  Error occurs
       │
       ▼
  ┌──────────────┐
  │ Retryable?   │
  └──────┬───────┘
    Yes  │  No
    │    │
    ▼    ▼
  ┌────┐ ┌──────────────┐
  │Wait│ │  Log + Alert  │
  │+   │ └──────────────┘
  │Retry│
  │max 3│
  └──┬──┘
     │
     ├─ success ──▶ continue
     │
     └─ failure ──▶ escalate severity
                    alert operator
```

### Retryable Errors

Errors marked "Yes" for retry may be retried with exponential backoff:
- Base delay: 100ms
- Max delay: 30s
- Max retries: 3
- Jitter: ±25%

### Non-Retryable Errors

Errors marked "No" for retry indicate permanent failures that require
operator intervention or code changes.

## Error Propagation

```
  StorageError
       │
       ├──▶ MBX-STORAGE-NNN  (SDK error code)
       │
       ├──▶ source error     (underlying cause)
       │
       └──▶ context          (event_id, conversation_id, etc.)
```

All storage errors implement `std::error::Error` and include structured
context for diagnostics.
