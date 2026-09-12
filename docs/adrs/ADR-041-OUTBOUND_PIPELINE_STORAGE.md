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
│    state = 'pending'  │
└──────────┬───────────┘
           v
┌──────────────────────┐
│ 2. Claim batch → Send │  ← Network I/O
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
  Ack'd      Failed/Timeout
     │           │
     v           v
┌─────────┐ ┌──────────────┐
│ mark     │ │ release/     │
│ ack'd    │ │ retry;       │
│          │ │ exhausts →   │
│          │ │ dead_letter  │
└─────────┘ └──────────────┘
```

### Journal Schema for Outbound Messages

Outbound messages reuse the shared journal state model — there is no separate
`OutboundStatus` enum. The `sdk_event_journal.state` column drives the
pipeline:

| State          | Meaning                                             |
|----------------|-----------------------------------------------------|
| `pending`      | Written, not yet claimed for send                   |
| `claimed`      | Lease held by the pipeline while sending            |
| `acknowledged` | Server acknowledged receipt                         |
| `rejected`     | Server rejected; will not retry                     |
| `dead_letter`  | Permanently failed via explicit `dead_letter()` (caller-initiated) |
| `discarded`    | Dropped by operator or policy                       |

The journal entry stores the full canonical envelope along with outbound
metadata (attempt count, last error, lease). The envelope bytes are opaque
to the journal.

### Recovery on Startup

On startup, the outbound pipeline claims pending messages for
(re)transmission and recovers stale leases:

```rust
// Claim a batch of pending events for transmission.
let batch = self
    .journal
    .claim_pending(ClaimRequest {
        owner: lease_owner,
        maximum_events: config.batch_size as usize,
        maximum_bytes: max_batch_bytes,
        lease_duration_secs: lease_duration,
        now_ms,
    });

// Revert leases left behind by a previous crash.
let report = self.journal.recover_expired_claims(now_ms);
```

There is no background auto-recovery; the pipeline (or operator via
`OutboundPipeline::recover_expired_claims`) invokes it explicitly.

### What Storage Guarantees

| Property              | Guarantee                                |
|-----------------------|------------------------------------------|
| Durability            | Message is persisted before send         |
| Ordering              | Messages are sent in journal order       |
| At-least-once         | Message retried until ack, reject, or dead-letter |
| Crash recovery        | Expired leases reverted; pending messages retried on next claim |
| No double-send on ack | Server idempotency key prevents dups     |

### Idempotency

Each outbound message carries a unique `message_id` (UUIDv4). The server uses
this as an idempotency key. If the client crashes after sending but before
receiving the ack, the retransmitted message is recognized as a duplicate
by the server.

## Consequences

### Positive

- **Crash safety**: Messages are durably persisted before any network I/O. A
  crash at any point in the pipeline does not lose messages.
- **Reuse of existing infrastructure**: No new database tables or storage
  backends. The `EventJournal` trait and its implementations
  (`MemoryEventJournal`, `SqliteEventJournal`) serve both inbound and outbound
  paths.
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

- **Lease ambiguity**: If a process crashes while a message is claimed, on
  recovery its expired lease is reverted and the message is retransmitted.
  The server's idempotency key prevents duplicate delivery, but the client may
  see a latency spike as it re-sends potentially already-acknowledged
  messages. Mitigation: keep leases short and recover promptly.
- **Journal compaction deletes unacknowledged messages**: If retention compacts
  outbound messages before they are acknowledged, data loss occurs.
  Mitigation: retention only touches terminal states
  (`dead_letter`, `discarded`); `pending`/`claimed`/`acknowledged`/`rejected`
  are never removed by `run_retention`.
