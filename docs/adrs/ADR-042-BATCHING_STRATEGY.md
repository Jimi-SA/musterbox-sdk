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

The SDK implements a **three-dimensional batching strategy** that flushes when
_any_ of three thresholds is reached: count, size, or interval.

### Batcher Design

```rust
pub struct BatcherConfig {
    /// Maximum number of messages per batch. Default: 100.
    pub max_count: usize,
    /// Maximum total bytes per batch (serialized payload). Default: 256 KB.
    pub max_bytes: usize,
    /// Maximum time before a partial batch is flushed. Default: 100 ms.
    pub max_interval: Duration,
    /// Maximum concurrent in-flight batches. Default: 5.
    pub max_inflight: usize,
}

pub struct Batcher {
    config: BatcherConfig,
    /// Current accumulating batch.
    current: Option<Batch>,
    /// Timer for interval-based flush.
    flush_timer: tokio::time::Interval,
    /// Semaphore limiting in-flight batches.
    inflight: Semaphore,
}

struct Batch {
    messages: Vec<Envelope>,
    accumulated_bytes: usize,
    created_at: Instant,
}
```

### Flush Triggers

| Trigger       | Condition                                  | Use Case                        |
|---------------|--------------------------------------------|---------------------------------|
| Count         | `messages.len() >= max_count`              | High-throughput streams         |
| Size          | `accumulated_bytes >= max_bytes`           | Large message payloads          |
| Interval      | `elapsed >= max_interval` since first msg  | Low-latency requirements        |

### Batch Lifecycle

```
Message enqueued
      │
      v
┌─────────────────┐    ┌─────────────────┐
│ No active batch │───>│ Create batch     │
│                 │    │ start timer      │
└─────────────────┘    └────────┬────────┘
                                │
                     ┌──────────┴──────────┐
                     │                     │
                     v                     v
              ┌──────────────┐    ┌──────────────┐
              │ Add to batch │    │ Flush trigger │
              │ check trig.  │    │ (timer)       │
              └──────┬───────┘    └──────┬───────┘
                     │                   │
                     v                   v
              ┌─────────────────────────────────┐
              │ Serialize batch into single      │
              │ WebSocket message                │
              └──────────────┬──────────────────┘
                             │
                             v
              ┌─────────────────────────────────┐
              │ Acquire inflight semaphore       │
              │ Send batch over WebSocket        │
              └──────────────┬──────────────────┘
                             │
                     ┌───────┴───────┐
                     │               │
                     v               v
              ┌──────────┐   ┌──────────────┐
              │ Server   │   │ Transient     │
              │ ack'd    │   │ failure →     │
              │ → done   │   │ retry batch   │
              └──────────┘   └──────────────┘
```

### Batch Wire Format

A batch is a single WebSocket text message containing a JSON array:

```json
{
  "type": "batch",
  "batch_id": "01HXYZ...",
  "messages": [
    { "id": "...", "topic": "...", "data": "..." },
    { "id": "...", "topic": "...", "data": "..." }
  ]
}
```

The server processes each message independently but sends a single batch-level
acknowledgment:

```json
{
  "type": "batch_ack",
  "batch_id": "01HXYZ...",
  "results": {
    "accepted": ["msg1", "msg2"],
    "rejected": { "msg3": "invalid_topic" }
  }
}
```

### Backpressure

If the number of in-flight batches reaches `max_inflight`, the enqueue path
applies backpressure:

```rust
pub async fn enqueue(&self, msg: Envelope) -> Result<(), BackpressureError> {
    // If we already have max_inflight batches outstanding, wait.
    let _permit = self.inflight.acquire().await;
    // ... add to current batch or flush ...
}
```

This prevents unbounded memory growth when the network or server is slow.

### Retry Strategy for Partial Batches

If a batch send fails transiently (network error, server busy):

1. Split the batch back into individual messages.
2. Re-enqueue each message with an incremented retry count.
3. They will be re-batched on the next flush cycle.

This avoids retransmitting the entire batch when only some messages caused
the failure.

## Consequences

### Positive

- **Reduced overhead**: Fewer WebSocket frames, TLS records, and syscalls per
  message. Expected efficiency gain: 3-5x for small messages.
- **Tunable latency**: The `max_interval` parameter provides a hard upper
  bound on batching delay. Applications with strict latency requirements can
  set a low interval (e.g., 10 ms).
- **Bounded memory**: `max_bytes` per batch and `max_inflight` batches provide
  hard bounds on memory used for buffering.
- **Graceful degradation**: When the network is slow, backpressure propagates
  to the enqueue path rather than accumulating unbounded buffers.
- **Server efficiency**: Batch processing reduces per-message parsing and
  sequencing overhead on the server.

### Negative

- **Latency floor**: Even with a low interval, batching adds some delay
  (typically 10-100 ms). Applications that need sub-millisecond delivery
  should use unbatch d mode or set `max_count: 1`.
- **Batch acknowledgment complexity**: Partial batch failures require splitting
  and re-enqueuing messages. This adds code paths that must be tested.
- **Serialization cost**: Batching adds a serialization step (JSON array
  wrapping) that would not exist for individual sends.

### Risks

- **Head-of-line blocking**: A single large message in a batch delays all
  other messages in the batch. Mitigation: size-based flushing (`max_bytes`)
  prevents oversized batches. Large messages (>64 KB) can optionally bypass
  batching and be sent individually.
- **Batch acknowledgment loss**: If the batch ack is lost, the entire batch
  is retransmitted, even if the server already accepted some messages.
  Mitigation: idempotency keys on each message within the batch allow the
  server to deduplicate.
