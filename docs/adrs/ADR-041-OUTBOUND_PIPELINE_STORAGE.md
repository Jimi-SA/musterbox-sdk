# ADR-041: Outbound Pipeline Uses Storage Journal for Crash Safety

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK's outbound pipeline sends messages from the application to
the backend over WebSocket. When the application calls `send()`, the message
enters a multi-stage pipeline:

```
Application → Enqueue → Serialize → Send → Ack
```

If the process crashes at any point before the server acknowledges receipt,
the message may be lost. Naive approaches have significant drawbacks:

- **In-memory queue**: All unacknowledged messages are in RAM. A crash loses
  them with no recovery path.
- **Direct send**: The application blocks until the server acknowledges. This
  couples application availability to network availability.
- **Separate write-ahead log**: Maintaining a dedicated WAL for outbound
  messages adds complexity and duplicates the journal infrastructure.

The SDK already has a durable event journal (ADR-026, ADR-027) for inbound
message persistence. The question is whether to reuse it for outbound messages
or build separate infrastructure.

## Decision

The outbound pipeline reuses the same `EventJournal` trait used for inbound
persistence. Every enqueued outbound message is written to the journal before
any network I/O occurs.

### Pipeline Flow

```
Application calls send(msg)
       │
       v
┌──────────────────────┐
│ 1. Journal.append()   │  ← Crash-safe: message is durably stored
│    status = PENDING   │
└──────────┬───────────┘
           v
┌──────────────────────┐
│ 2. Serialize → Send   │  ← Network I/O
│    via WebSocket      │
└──────────┬───────────┘
           v
┌──────────────────────┐
│ 3. Await server ack   │
│    or failure         │
└──────────┬───────────┘
           │
     ┌─────┴─────┐
     │           │
     v           v
  Ack'd       Failed/Timeout
     │           │
     v           v
┌─────────┐ ┌──────────┐
│ mark     │ │ mark      │
│ COMPLETE │ │ PENDING   │
│          │ │ (retry)   │
└─────────┘ └──────────┘
```

### Journal Schema for Outbound Messages

```rust
pub enum OutboundStatus {
    /// Written to journal, not yet sent.
    Pending,
    /// Sent, awaiting server acknowledgment.
    InFlight,
    /// Server acknowledged receipt.
    Complete,
    /// Server rejected or transient failure; will retry.
    Failed { retry_count: u32, next_retry: DateTime<Utc> },
    /// Permanently failed after exhausting retries.
    DeadLetter,
}
```

The journal entry stores the full canonical envelope along with outbound
metadata (target topic, priority, expiry). The envelope bytes are opaque
to the journal.

### Recovery on Startup

On startup, the outbound pipeline queries the journal for messages with status
`Pending` or `Failed` and enqueues them for (re)transmission:

```rust
pub async fn recover_outbound(&self) -> Result<Vec<OutboundEnvelope>, StorageError> {
    self.journal
        .query(JournalQuery {
            status: Some(vec![OutboundStatus::Pending, OutboundStatus::Failed]),
            limit: 10_000,
            order: Order::Ascending,
        })
        .await
}
```

### What Storage Guarantees

| Property              | Guarantee                                |
|-----------------------|------------------------------------------|
| Durability            | Message is fsynced before send           |
| Ordering              | Messages are sent in journal order       |
| At-least-once         | Message retried until Complete or Dead   |
| Crash recovery        | Pending/InFlight messages retried on boot|
| No double-send on ack | Server idempotency key prevents dups     |

### Idempotency

Each outbound message carries a unique `message_id` (UUIDv7). The server uses
this as an idempotency key. If the client crashes after sending but before
receiving the ack, the retransmitted message is recognized as a duplicate
by the server.

## Consequences

### Positive

- **Crash safety**: Messages are durably persisted before any network I/O. A
  crash at any point in the pipeline does not lose messages.
- **Reuse of existing infrastructure**: No new database tables or storage
  backends. The `EventJournal` trait and its implementations (MemoryJournal,
  SqliteJournal) serve both inbound and outbound paths.
- **Unified lifecycle management**: Retention, compaction, and backup policies
  apply to both inbound and outbound messages uniformly.
- **Observability**: The journal provides an auditable log of all outbound
  messages, including their current status and retry history.
- **Retry without state loss**: Failed messages remain in the journal with
  their retry count and next retry time. Restarting the process does not reset
  the retry budget.

### Negative

- **Journal write latency**: Every `send()` incurs a journal append before
  network I/O. For latency-sensitive applications, this adds ~1-5 ms (SSD)
  before the message even leaves the device.
- **Storage amplification**: Messages are stored twice — once in the journal
  and once in transit. After acknowledgment, the journal entry is retained
  until retention/compaction policies reclaim it.
- **Journal contention**: Both inbound and outbound paths share the same
  journal. Under high throughput, lock contention on the journal's append
  slot could be a bottleneck. Mitigation: batch appends and use a dedicated
  append channel.

### Risks

- **InFlight ambiguity**: If a process crashes with messages in InFlight status,
  on recovery those messages will be retransmitted. The server's idempotency
  key prevents duplicate delivery, but the client may see a latency spike as
  it re-sends potentially already-acknowledged messages. Mitigation: keep
  InFlight windows small (default: 100 messages) to limit recovery retransmits.
- **Journal compaction deletes unacknowledged messages**: If retention policy
  compacts outbound messages before they are acknowledged, data loss occurs.
  Mitigation: compaction policies respect OutboundStatus — messages in Pending
  or InFlight status are exempt from compaction.
