# Outbound Pipeline Architecture

## Overview

The outbound pipeline (`OutboundPipeline` in `musterbox-client`) delivers
validated canonical envelopes from the application to the MusterBox backend.
It is a crash-safe, journal-first pipeline: every message is durably persisted
to the `EventJournal` before any network I/O, so a crash at any point never
loses a message.

```
Application ──submit_event()──▶ Journal.append_batch() ──▶ flush_batch() ──▶ Backend
                                        │                        │
                                        ▼                        ▼
                                   flush_loop()             (claims + acks)
                                (interval + notify)
```

## Pipeline Components

The pipeline is not a chain of serialization/compression/batching stages.
It owns four responsibilities:

1. **Journal-first persistence** — `submit_event()` builds an `AppendRequest`
   (assigning a monotonically increasing sequence number per session) and
   appends it to the journal before anything else. The message is durable the
   moment the caller gets a `StoredEvent` back.
2. **Flush trigger** — after an append, `submit_event()` notifies the flush
   worker. `flush_batch()` claims a batch of pending events (bounded by
   `EventConfig.batch_size` and a byte budget) using a 30-second lease.
3. **Delivery** — claimed events are delivered via the `EventPlane` (WebSocket)
   and acknowledged with `journal.acknowledge()`. A failed acknowledgment is
   logged; the lease then expires and `recover_expired_claims` returns the
   event to `pending`.
4. **Lifecycle** — `start()`, `drain()`, `shutdown()`, `status()`, and
   `recover_expired_claims()` manage the pipeline state.

## Threading Model

The pipeline is concurrency-safe for producers. A submission semaphore
(`submit_semaphore`, capacity derived from `batch_size`) applies backpressure
to `submit_event()` when too many messages are in flight. The flush worker
runs as an async task (`flush_loop()`); it wakes on a fixed
`flush_interval_ms` ticker or on a flush notification after each append.

```
Producer Thread 1 ───┐
Producer Thread 2 ───┤──▶ submit_event() ──▶ journal ──▶ flush_loop() ──▶ backend
Producer Thread 3 ───┘        (semaphore)        │            │
                                                ▼            ▼
                                        append_batch   claim_pending/ack
```

## Backpressure

Backpressure is applied at submission time, not in per-stage buffers:

1. `submit_event()` returns `PipelineNotRunning` if the pipeline is not
   `Running`.
2. If the submission semaphore is exhausted, `submit_event()` returns
   `SubmissionQueueFull` (MBX-PIPELINE-007) and the caller must retry.
3. `flush_batch()`/`drain()` bound their work with `ClaimRequest.maximum_events`
   and `maximum_bytes`, so the journal never hands the pipeline an unbounded
   batch.

## Delivery Guarantees

| Property | Guarantee |
|---|---|
| Durability | Message is persisted before the call returns a `StoredEvent` |
| Ordering | Sequence numbers are assigned per session at append time |
| At-least-once | Unacknowledged/expired-lease events are reclaimed and retried |
| Crash safety | Expired leases revert to `pending`; nothing is lost on restart |
| Idempotency | Each message carries a unique client `message_id` |

## State

The pipeline has five states (`PipelineStatus`):

```
Running ◀──▶ Degraded
   │
   ▼
Draining ──▶ Drained
   │
   ▼
Stopped
```

- **Running**: Pipeline started; `submit_event` accepts messages.
- **Draining**: `drain()` called; claiming batches until the journal is empty.
- **Drained**: Draining finished; all pending events acknowledged.
- **Degraded**: Some deliveries failing; available for future use.
- **Stopped**: Shutdown requested; `submit_event` rejects.

## Configuration

`EventConfig` (from `musterbox-config`) governs the pipeline: `batch_size`
(25), `flush_interval_ms` (1000), `max_event_size_bytes` (65,536). There is
no separate pipeline config crate and no serializer/compressor/batcher/rate
limiter configuration — see the note at the top of
[`../integration/OUTBOUND_PIPELINE_GUIDE.md`](../integration/OUTBOUND_PIPELINE_GUIDE.md).

## See Also

- [`../integration/OUTBOUND_PIPELINE_GUIDE.md`](../integration/OUTBOUND_PIPELINE_GUIDE.md)
- [`../integration/PIPELINE_ERROR_CODES.md`](../integration/PIPELINE_ERROR_CODES.md)
