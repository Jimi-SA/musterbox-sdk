# ADR-031: Bounded Storage and Retention

## Status

Accepted

## Date

2026-07-28

## Context

The event journal is append-only by design. Events are written on every
outbound and inbound message. Without bounds:

- Disk usage grows unbounded on long-running devices.
- A device processing thousands of messages per day could exhaust storage.
- Terminal events accumulate indefinitely, serving no operational purpose.
- The SQLite database file grows, increasing VACUUM time and backup size.

Without explicit retention:

- Operators have no visibility into storage growth.
- No automated cleanup occurs.
- The journal becomes a de facto permanent log, contrary to its design.

## Decision

We implement three complementary mechanisms for bounded storage:

### 1. Retention Policies

Configurable policies define when terminal events are eligible for deletion:

```rust
pub struct RetentionPolicy {
    pub max_age: Duration,
    pub max_events: Option<u64>,
    pub terminal_only: bool,
}
```

Default retention:

| State          | Max Age    | Max Events |
|----------------|------------|------------|
| PENDING        | Unlimited  | Unlimited  |
| CLAIMED        | 7 days     | 10,000     |
| ACKNOWLEDGED   | 90 days    | 100,000    |
| REJECTED       | 90 days    | 10,000     |
| DEAD_LETTER    | 30 days    | 1,000      |
| DISCARDED      | 7 days     | Unlimited  |

### 2. Compaction

Compaction removes events exceeding retention and runs SQLite VACUUM.
It runs automatically in threaded mode, manually via CLI, and after recovery.

### 3. Quotas

Hard limits prevent unbounded growth even if retention is misconfigured:

```rust
pub struct StorageQuota {
    pub max_disk_bytes: u64,
    pub max_events: u64,
    pub max_pending_events: u64,
}
```

When a quota is exceeded, new appends return MBX-STORAGE-009
(CapacityExceeded) and the runtime alerts the operator.

### Storage Budget Visualization

```
  +--------------------------------------------------+
  |              Storage Budget (100 MB)              |
  +--------------------------------------------------+
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Active Events (PENDING + CLAIMED)            | |
  |  | Budget: 20 MB   Current: 8 MB (40%)          | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Terminal Events (for audit/retry)            | |
  |  | Budget: 60 MB   Current: 45 MB (75%)         | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  +----------------------------------------------+ |
  |  | Overhead (indexes, WAL, free pages)          | |
  |  | Budget: 20 MB   Current: 12 MB (60%)         | |
  |  +----------------------------------------------+ |
  |                                                    |
  |  Total Used: 65 MB / 100 MB (65%)                 |
  +--------------------------------------------------+
```

## Consequences

### Positive

- **Disk safety**: Hard quotas prevent the journal from consuming all disk
  space, which could crash the device or operating system.
- **Bounded growth**: With retention and quotas, the journal has a well-defined
  maximum size. Operators can plan storage requirements.
- **Explicit deletion**: Unlike garbage-collected or TTL-based systems, the
  journal only deletes events through explicit retention or compaction actions.
  This provides auditability and control.
- **Operational visibility**: Compaction reports show exactly how many events
  were removed and how much space was reclaimed.
- **Safe defaults**: The default retention policy keeps 90 days of terminal
  events, providing adequate audit trail without unbounded growth.

### Negative

- **Tuning burden**: Operators must choose appropriate retention and quota
  values. Too aggressive retention loses audit data; too lenient wastes disk.
- **Compaction window**: VACUUM requires exclusive access, creating a brief
  window where the journal is unavailable. Mitigated by scheduling during
  low-traffic periods.
- **No automatic quota enforcement in memory mode**: MemoryJournal has no
  disk to fill, so quotas only apply to durable backends. This is acceptable
  since memory mode is for testing.

### Risks

- **Retention too aggressive**: If retention is set too low, crash recovery
  may not have enough historical data to retry. Mitigation: minimum retention
  floors in the configuration.
- **Compaction under load**: Running compaction during high traffic could
  degrade performance. Mitigation: configurable compaction scheduling and
  incremental compaction support.
