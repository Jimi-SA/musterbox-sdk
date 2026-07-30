# Storage Corruption Policy

## Overview

The storage layer detects and classifies corruption into four severity levels.
Each level triggers a specific response to minimize data loss while preventing
corrupt data from propagating through the system.

## Corruption Levels

```
  Severity increases →
  ┌──────────────┬──────────────────┬───────────────────┬──────────────────┐
  │   Level 1    │     Level 2      │     Level 3       │    Level 4       │
  │   Record     │  Index/Constraint│   Database        │   Migration      │
  │   Corruption │  Corruption      │   Corruption      │   Corruption     │
  ├──────────────┼──────────────────┼───────────────────┼──────────────────┤
  │ 1 event      │ Multiple events  │ Entire database   │ Schema + data    │
  │ affected     │ affected         │ affected          │ inconsistent     │
  ├──────────────┼──────────────────┼───────────────────┼──────────────────┤
  │ Auto-recover │ Auto-recover     │ Operator required │ Operator required│
  └──────────────┴──────────────────┴───────────────────┴──────────────────┘
```

## Level 1: Record Corruption

**MBX-STORAGE-040** — Individual event record is corrupt.

### Detection

- Fingerprint mismatch on read
- Envelope bytes truncated or invalid
- Metadata JSON parse failure
- Envelope length field disagrees with actual data

### Scope

Single event. Other records unaffected.

### Response

```
  Detect corrupt record (event_id=X)
       │
       ▼
  ┌──────────────────────┐
  │ Mark record as        │
  │ DEAD_LETTER with      │
  │ reason: RecordCorrupt │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Log corruption detail │
  │ to structured log     │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Continue normal       │
  │ operation             │
  └──────────────────────┘
```

### Prevention

- Append uses atomic transactions
- Envelope bytes are immutable after write
- SQLite page checksums (when available)

### Recovery

No special recovery needed. Corrupt event is dead-lettered and excluded from
future processing. Remaining events are unaffected.

## Level 2: Index or Constraint Corruption

**MBX-STORAGE-041** — Database index inconsistency or constraint violation.

### Detection

- SQLite integrity_check pragma returns errors
- Foreign key constraint violations
- Unique constraint violations on EventId
- Index entries point to nonexistent records
- Orphaned index entries with no matching record

### Scope

Multiple records affected. Index may be inconsistent with data.

### Response

```
  Detect index corruption
       │
       ▼
  ┌──────────────────────┐
  │ Run integrity_check   │
  │ to enumerate errors   │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Rebuild affected      │
  │ indexes               │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Re-check integrity    │
  │ after rebuild         │
  └──────────┬───────────┘
             │
      ┌──────┴──────┐
      │             │
   PASS          FAIL
      │             │
      ▼             ▼
  ┌────────┐  ┌────────────┐
  │ Resume │  │ Escalate to │
  │ normal │  │ Level 3     │
  │ ops    │  │ response    │
  └────────┘  └────────────┘
```

### Prevention

- WAL mode for crash-safe writes
- Foreign key constraints enabled
- Consistent transaction boundaries

### Recovery

1. Run `PRAGMA integrity_check`
2. Identify corrupt index pages
3. Rebuild indexes: `REINDEX`
4. Re-run integrity check
5. If clean, resume normal operation
6. If still corrupt, escalate to Level 3

## Level 3: Database Corruption

**MBX-STORAGE-042** — Filesystem-level or database-level corruption.

### Detection

- SQLite integrity_check reports page-level corruption
- Database file unreadable or truncated
- WAL file inconsistent with main database
- Header page corruption
- Checksum failures on page reads

### Scope

Entire database may be compromised.

### Response

```
  Detect database corruption
       │
       ▼
  ┌──────────────────────┐
  │ HALT normal operations│
  │ Reject new appends    │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Attempt WAL recovery  │
  │ (sqlite3_wal_recover) │
  └──────────┬───────────┘
             │
      ┌──────┴──────┐
      │             │
   SUCCESS       FAILURE
      │             │
      ▼             ▼
  ┌────────┐  ┌────────────────┐
  │ Verify │  │ Operator must  │
  │ +      │  │ intervene:     │
  │ Resume │  │                │
  └────────┘  │ 1. Backup file │
              │ 2. Restore from│
              │    backup      │
              │ 3. Or rebuild  │
              │    from scratch│
              └────────────────┘
```

### Prevention

- SQLite WAL mode with synchronous=NORMAL
- Regular VACUUM to prevent fragmentation
- Monitoring disk health
- Using journal_size_limit to bound WAL growth

### Recovery

1. Attempt automatic WAL recovery
2. If recovery fails, stop the runtime
3. Alert the operator with MBX-STORAGE-042
4. Operator options:
   a. Restore from backup: `cp backup.db events.db`
   b. Rebuild: delete database, restart (loses all pending events)
   c. Extract readable records: `musterbox storage recover --salvage`

### Salvage Operation

```bash
# Extract readable records from corrupt database
musterbox storage recover --salvage --output salvaged.json
```

This reads each record individually, skipping corrupt ones, and writes
readable records to a JSON file for manual inspection.

## Level 4: Migration Corruption

**MBX-STORAGE-043** — Schema migration left the database in an inconsistent
state.

### Detection

- Schema version is between known versions (partial migration)
- Tables exist but are missing expected columns
- Migration markers indicate incomplete transaction
- New schema structure present but old data not converted

### Scope

Schema and data are inconsistent. Reads may produce incorrect results.

### Response

```
  Detect migration corruption
       │
       ▼
  ┌──────────────────────┐
  │ HALT all operations   │
  │ Schema incompatible   │
  └──────────┬───────────┘
             │
             ▼
  ┌──────────────────────┐
  │ Check migration log   │
  │ to determine last     │
  │ completed migration   │
  └──────────┬───────────┘
             │
      ┌──────┴──────┐
      │             │
   KNOWN         UNKNOWN
   VERSION       VERSION
      │             │
      ▼             ▼
  ┌────────┐  ┌────────────────┐
  │ Resume │  │ Operator must  │
  │ from   │  │ intervene:     │
  │ known  │  │                │
  │ version│  │ 1. Restore     │
  └────────┘  │    backup      │
              │ 2. Or rebuild  │
              └────────────────┘
```

### Prevention

- Migrations wrapped in transactions with rollback
- Migration version checks before and after
- Backup database before migration
- Migration tests in CI

### Recovery

1. Identify the last fully completed migration
2. If the migration was transactional, it should have rolled back
3. If manual intervention needed:
   a. Restore from pre-migration backup
   b. Re-run migrations with logging
4. If no backup available, rebuild database (lose pending events)

## Corruption Detection Pipeline

```
  ┌──────────────────────────────────────────────────┐
  │                 Read Event                        │
  └──────────────────────┬───────────────────────────┘
                         │
                         ▼
  ┌──────────────────────────────────────────────────┐
  │ Step 1: Deserialize envelope bytes                │
  │   FAIL → MBX-STORAGE-040 (Level 1)              │
  └──────────────────────┬───────────────────────────┘
                         │
                         ▼
  ┌──────────────────────────────────────────────────┐
  │ Step 2: Verify fingerprint                        │
  │   FAIL → MBX-STORAGE-008 (Level 1)              │
  └──────────────────────┬───────────────────────────┘
                         │
                         ▼
  ┌──────────────────────────────────────────────────┐
  │ Step 3: Validate metadata JSON                    │
  │   FAIL → MBX-STORAGE-040 (Level 1)              │
  └──────────────────────┬───────────────────────────┘
                         │
                         ▼
  ┌──────────────────────────────────────────────────┐
  │ Step 4: Check state transition validity           │
  │   FAIL → MBX-STORAGE-041 (Level 2)              │
  └──────────────────────┬───────────────────────────┘
                         │
                         ▼
  ┌──────────────────────────────────────────────────┐
  │ Step 5: Event returned successfully               │
  └──────────────────────────────────────────────────┘
```

## Health Check Integration

The `health()` method reports corruption across all levels:

```rust
pub struct JournalHealth {
    pub status: HealthStatus,
    pub corruption: Vec<CorruptionDetail>,
}

pub struct CorruptionDetail {
    pub level: CorruptionLevel,
    pub event_id: Option<EventId>,
    pub description: String,
    pub detected_at: Timestamp,
}

pub enum CorruptionLevel {
    Record,
    IndexOrConstraint,
    Database,
    Migration,
}
```

## Operator Runbook

### Level 1 (Record Corruption)

```
1. Check logs for MBX-STORAGE-040 events
2. Run: musterbox storage verify --check-fingerprints
3. Corrupt events are auto-dead-lettered
4. No action required unless corruption is widespread
5. If widespread: check disk health, consider Level 3 response
```

### Level 2 (Index Corruption)

```
1. Run: musterbox storage verify --check-all
2. Run: musterbox storage recover
3. If verify still fails: REINDEX
4. If REINDEX fails: escalate to Level 3
```

### Level 3 (Database Corruption)

```
1. Stop the runtime immediately
2. Copy database file for forensic analysis
3. Attempt WAL recovery
4. If recovery fails: restore from backup
5. If no backup: rebuild database (lose pending events)
6. Report corruption details to SDK maintainers
```

### Level 4 (Migration Corruption)

```
1. Stop the runtime immediately
2. Identify last known-good schema version
3. Restore from pre-migration backup
4. Re-run migrations with verbose logging
5. Report migration issue to SDK maintainers
```
