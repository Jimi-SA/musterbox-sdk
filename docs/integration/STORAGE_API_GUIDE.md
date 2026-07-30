# Storage API Guide

## Overview

This guide covers the storage API for SDK consumers. All examples use the
`EventJournal` trait and concrete backends.

## Prerequisites

```rust
use musterbox_sdk::storage::{
    EventJournal, MemoryJournal, SqliteJournal,
    EventKind, LeaseDuration, RetentionPolicy,
};
```

## Creating a Backend

### In-Memory (Testing)

```rust
let journal = MemoryJournal::new();

// With custom config
let journal = MemoryJournal::builder()
    .max_events(10_000)
    .build();
```

### SQLite (Production)

```rust
use std::path::Path;

let journal = SqliteJournal::open(Path::new("./data/events.db"))?;

// With explicit configuration
let journal = SqliteJournal::builder()
    .path(Path::new("./data/events.db"))
    .journal_mode_wal()
    .busy_timeout(Duration::from_secs(5))
    .build()?;
```

### Builder Pattern

Both backends share a common builder interface:

```rust
let journal = SqliteJournal::builder()
    .path(db_path)
    .readiness(ReadinessMode::DurableRequired)
    .claim_batch_size(20)
    .lease_duration(LeaseDuration::from_secs(60))
    .max_retry_count(5)
    .build()?;
```

## Appending Events

Every append records canonical envelope bytes and metadata:

```rust
let event_id = journal.append(AppendRequest {
    kind: EventKind::OutboundMessage,
    conversation: conversation_id,
    envelope: canonical_bytes,
    metadata: serde_json::json!({
        "recipient": "alice",
        "protocol": "mqtt",
        "topic": "box/alice/inbox"
    }),
    fingerprint: compute_fingerprint(&canonical_bytes),
})?;

println!("Stored as event: {}", event_id);
```

### Append with Defaults

```rust
let event_id = journal.append_simple(
    EventKind::InboundMessage,
    &conversation_id,
    &envelope_bytes,
)?;
```

### Append Idempotency

Appending the same canonical bytes with the same fingerprint to the same
conversation within the same second will return the existing `EventId` without
creating a duplicate:

```rust
let id1 = journal.append(request.clone())?;
let id2 = journal.append(request.clone())?;
assert_eq!(id1, id2); // deduplication
```

## Claiming Events

Claiming leases a batch of PENDING events for processing:

```rust
let batch_size = 10;
let lease_duration = LeaseDuration::from_secs(30);

let leases = journal.claim(ClaimRequest {
    batch_size,
    lease_duration,
})?;

for lease in &leases {
    println!(
        "Event {} claimed, expires at {:?}",
        lease.event_id, lease.expires_at
    );
}
```

### Claim Behavior

- Returns fewer events than requested if fewer are available.
- Returns empty vec if no PENDING events exist.
- Lease duration starts at claim time, not append time.
- A crashed worker's claims expire automatically and are recovered.

## Acknowledging Events

After successful processing, acknowledge the event:

```rust
for lease in &leases {
    // ... process event ...
    journal.acknowledge(lease.event_id)?;
}
```

### Acknowledge Idempotency

Acknowledging an already-acknowledged event is a safe no-op:

```rust
journal.acknowledge(event_id)?; // first time — transitions to ACKNOWLEDGED
journal.acknowledge(event_id)?; // no-op, no error
```

## Rejecting Events

For permanent delivery failures:

```rust
journal.reject(lease.event_id, RejectionReason::InvalidRecipient)?;
```

### Rejection Reasons

```rust
pub enum RejectionReason {
    InvalidRecipient,
    FormatRejected,
    PolicyViolation,
    DuplicateBlocked,
    Unknown(String),
}
```

## Dead-Lettering Events

For events that failed after maximum retries:

```rust
journal.dead_letter(
    lease.event_id,
    DeadLetterReason::MaxRetriesExceeded,
)?;
```

### Dead-Letter Reasons

```rust
pub enum DeadLetterReason {
    MaxRetriesExceeded,
    LeaseExpiredTooManyTimes,
    RecoveryCorrupted,
    ManualDecision,
}
```

## Discarding Events

Remove events from active processing:

```rust
// Discard a single event
journal.discard(event_id)?;

// Discard all PENDING events for a conversation
let discarded = journal.discard_by_conversation(conversation_id)?;
println!("Discarded {} events", discarded);
```

## Retention and Compaction

### Setting Retention Policy

```rust
let policy = RetentionPolicy {
    max_age: Duration::from_secs(90 * 24 * 3600), // 90 days
    max_events: Some(100_000),
    terminal_only: true, // only remove terminal states
};

let report = journal.retention(policy)?;
println!(
    "Pruned {} events, freed {} bytes",
    report.events_removed, report.bytes_freed
);
```

### Running Compaction

```rust
// Full compaction
let report = journal.compact()?;
println!("Compacted: {:?}", report);

// Dry-run only
let report = journal.compact_dry_run()?;
println!(
    "Would remove {} events, reclaim {} bytes",
    report.events_removable, report.bytes_reclaimable
);
```

## Health Checks

```rust
let health = journal.health()?;

match health.status {
    HealthStatus::Healthy => println!("Journal OK"),
    HealthStatus::Degraded(reason) => {
        eprintln!("Degraded: {}", reason);
    }
    HealthStatus::Corrupted(details) => {
        eprintln!("Corruption detected: {:?}", details);
    }
}

println!("Total events: {}", health.total_events);
println!("Terminal events: {}", health.terminal_events);
println!("Disk usage: {} bytes", health.disk_bytes);
```

### Health Report Fields

```rust
pub struct JournalHealth {
    pub status: HealthStatus,
    pub schema_version: SchemaVersion,
    pub total_events: u64,
    pub pending_events: u64,
    pub claimed_events: u64,
    pub terminal_events: u64,
    pub disk_bytes: u64,
    pub oldest_event_age: Option<Duration>,
    pub corruption: Vec<CorruptionDetail>,
}
```

## Error Handling

All operations return `Result<T, StorageError>`:

```rust
use musterbox_sdk::storage::StorageError;

match journal.append(request) {
    Ok(event_id) => { /* success */ }
    Err(StorageError::BackendUnavailable) => {
        eprintln!("Storage backend not available");
    }
    Err(StorageError::DiskFull) => {
        eprintln!("Disk full, run compaction");
    }
    Err(StorageError::Corruption { level, event_id }) => {
        eprintln!("Corruption at event {}: {:?}", event_id, level);
    }
    Err(e) => {
        eprintln!("Storage error: {}", e);
    }
}
```

## Complete Example

```rust
use musterbox_sdk::storage::{SqliteJournal, EventKind, LeaseDuration};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let journal = SqliteJournal::open(Path::new("./musterbox.db"))?;

    // Append an outbound event
    let event_id = journal.append_simple(
        EventKind::OutboundMessage,
        &"conv-001".parse()?,
        &b"hello world".to_vec(),
    )?;

    // Claim for delivery
    let leases = journal.claim(ClaimRequest {
        batch_size: 5,
        lease_duration: LeaseDuration::from_secs(30),
    })?;

    // Process and acknowledge
    for lease in &leases {
        println!("Processing event {}", lease.event_id);
        journal.acknowledge(lease.event_id)?;
    }

    // Periodic maintenance
    journal.compact()?;

    // Check health
    let health = journal.health()?;
    println!("Journal status: {:?}", health.status);

    Ok(())
}
```
