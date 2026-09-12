# ADR-042: Batching Strategy (Count, Size, Interval)

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK's outbound pipeline writes messages to the journal and then
sends them over WebSocket. Sending each message individually incurs per-message
overhead:

- **WebSocket frame overhead**: 2-14 bytes per frame for framing, masking, and
  headers.
- **TLS record overhead**: Each TLS record adds ~5-50 bytes of overhead,
  depending on record size.
- **System call overhead**: Individual `write()` syscalls per message increase
  context switches.
- **Server processing overhead**: The server processes each frame as a separate
  event, incurring per-event parsing, validation, and sequencing costs.

Batching mitigates these overheads but introduces trade-offs:

- **Latency**: Waiting to accumulate a batch delays message delivery.
- **Memory pressure**: Buffering messages in memory consumes RAM.
- **Complexity**: Batch lifecycle (accumulate, flush, retry partial batches)
  adds protocol complexity.

## Decision

Batching is expressed as three knobs on `EventConfig` and enforced by the
outbound pipeline when it claims work from the journal:

| Knob | Default | Effect |
|---|---|---|
| `batch_size` (count) | 25 | Max events claimed in one flush (`ClaimRequest.maximum_events`) |
| `max_event_size_bytes` (size) | 65,536 | Per-event cap; the batch byte budget is `max_event_size_bytes * batch_size` |
| `flush_interval_ms` (interval) | 1000 | Ticker interval for the `flush_loop()` worker |

A flush happens when _either_ of two triggers fires:

1. **Notification**: each `submit_event()` persists a message and notifies the
   flush worker (`flush_notify`), so the pipeline flushes promptly after work
   arrives.
2. **Interval**: the `flush_loop()` ticker fires at `flush_interval_ms`,
   catching stragglers even with no new submissions.

### Batch Lifecycle

```
Message enqueued via submit_event()
      │
      v
┌──────────────────────┐
│ 1. Journal.append()   │  ← durable before anything else
│    (assigns seq)      │
└──────────┬───────────┘
           │ flush_notify
           v
┌──────────────────────┐
│ 2. claim_pending(     │
│    maximum_events,    │
│    maximum_bytes,     │
│    lease 30s)         │
└──────────┬───────────┘
           v
┌──────────────────────┐
│ 3. Deliver via        │
│    EventPlane         │
└──────────┬───────────┘
           v
┌──────────────────────┐
│ 4. acknowledge() each │
│    claimed event      │
└──────────────────────┘
```

There is no separate `Batcher`/`BatcherConfig` struct and no batch wire
format: messages are appended and claimed individually. "Batching" is the
pipeline grouping work per flush cycle.

### Backpressure

Backpressure is applied at submission time, not on an in-flight batch count:

```rust
let _permit = self.submit_semaphore.acquire().await
    .map_err(|_| PipelineError::new(
        PipelineErrorCode::SubmissionQueueFull,
        "submission queue is full",
    ))?;
```

The semaphore capacity is derived from `batch_size` (`batch_size * 40`, min
1000), bounding concurrent submissions and journal I/O. A full queue surfaces
`MBX-PIPELINE-007` instead of unbounded buffering.

### Retry Strategy

Retries are lease-based, not batch-based:

1. A claimed event that is not acknowledged keeps its lease
   (`lease_duration_secs: 30`). Each claim increments `attempt_count`.
2. On a transient failure, the caller releases the claim with
   `reschedule: true`, returning the event to `pending`.
3. Expired leases are reverted to `pending` by `recover_expired_claims()`.
4. The next `flush_batch()`/`drain()` re-claims and re-delivers the event.
5. The caller decides when to stop retrying: `release_claim(reschedule: false)`
   or the explicit `dead_letter()` moves the event to `dead_letter` with the
   last error code and message.

There is no partial-batch splitting; each event is tracked independently in
the journal.

## Consequences

### Positive

- **Crash safety**: Batching happens after durable append; a crash never loses
  a batched message.
- **Reduced overhead**: Fewer flush cycles means fewer frames, TLS records, and
  syscalls per message.
- **Tunable latency**: `flush_interval_ms` provides a hard upper bound on
  batching delay. Applications with strict latency requirements can lower it.
- **Bounded memory**: The submission semaphore bounds in-flight buffering.
- **Graceful degradation**: When the network is slow, backpressure surfaces at
  submission time rather than accumulating unbounded buffers.
- **Simple recovery**: Individual event tracking makes retry and dead-lettering
  independent of batch boundaries.

### Negative

- **Latency floor**: Interval-based flushing adds up to `flush_interval_ms` of
  delay for low-traffic streams. Applications needing immediate delivery can
  rely on the flush notification path and a short interval.
- **Lease window**: Claimed-but-undelivered events are held for up to the lease
  duration before recovery reverts them.

### Risks

- **Head-of-line blocking**: A slow delivery delays the rest of the batch.
  Mitigation: `maximum_events`/`maximum_bytes` bound batch size; per-event
  leases mean a stuck event only delays its own claim.
- **Acknowledgment loss**: If an ack is lost, the event is retransmitted on
  recovery. Mitigation: idempotency keys on each message allow the server to
  deduplicate.
