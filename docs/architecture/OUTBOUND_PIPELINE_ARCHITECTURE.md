# Outbound Pipeline Architecture

## Overview

The outbound pipeline is a staged processing architecture that transforms SDK messages into wire-format frames and delivers them to the MusterBox backend. Each stage is independently configurable and can be composed to form different processing paths.

## Pipeline Stages

```
┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐
│  Source  │───▶│Serialize │───▶│Compress  │───▶│  Batch   │───▶│  Send    │
│  (SDK)   │    │          │    │          │    │          │    │          │
└──────────┘    └──────────┘    └──────────┘    └──────────┘    └──────────┘
                                                     │
                                                     ▼
                                              ┌──────────┐
                                              │  Rate    │
                                              │  Limit   │
                                              └──────────┘
```

### Stage 1: Serializer

Converts in-memory message structs into a wire format. Supports:

- **MessagePack** (default): Compact binary format, best for performance-sensitive workloads.
- **JSON**: Human-readable, useful for debugging and development.
- **Custom**: User-provided serializer implementing the `Serializer` trait.

### Stage 2: Compressor (Optional)

Compresses serialized payloads to reduce bandwidth. Supports:

- **Zstandard (Zstd)**: Default, configurable compression level (1–22).
- **Snappy**: Lower compression, higher speed.
- Compression is applied per-message or per-batch depending on configuration.

### Stage 3: Batcher (Optional)

Groups multiple messages into a single WebSocket frame to amortize framing overhead.

- Configurable max batch size (bytes) and max batch delay (milliseconds).
- Flushed on: size threshold reached, delay elapsed, or pipeline flush signal.
- Messages are ordered within a batch; batches are delivered in order.

### Stage 4: Rate Limiter (Optional)

Enforces a maximum throughput to prevent overwhelming the backend or triggering server-side rate limits.

- Token bucket algorithm.
- Configurable max rate and burst size.
- Backpressure propagates to the source when the bucket is empty.

### Stage 5: Retry Handler

Manages delivery retries with exponential backoff and jitter.

- Distinguishes transient (retryable) from terminal (non-retryable) errors.
- Preserves message ordering across retries.
- Exhausts retries before returning an error to the source.

## Threading Model

The pipeline is single-threaded for processing but supports concurrent producers. Messages from multiple threads are enqueued into a lock-free channel. A dedicated pipeline worker drains the channel, processes each stage, and delivers the result.

```
Producer Thread 1 ───┐
Producer Thread 2 ───┤  ┌──────────────┐    ┌──────────┐
Producer Thread 3 ───┘──▶│  MPSC Queue  │───▶│ Pipeline │───▶ Transport
                         └──────────────┘    │  Worker  │
                                              └──────────┘
```

## Backpressure

Backpressure flows upstream through each stage:

1. The transport layer applies backpressure when the send buffer is full.
2. The retry handler queues messages awaiting retry.
3. The rate limiter blocks when the token bucket is empty.
4. The batcher signals fullness via a capacity check.
5. The serialization stage propagates backpressure from downstream stages.

When the pipeline's input queue reaches capacity, `send()` returns `PIPELINE_QUEUE_BACKPRESSURE` and the caller must await space before retrying.

## Configuration Validation

Pipeline configuration is validated at construction time:

- Conflicting compressor and serializer combinations are rejected.
- Batch size must not exceed WebSocket max frame size.
- Rate limits must be positive integers.
- Retry delays must satisfy `max_delay >= base_delay`.

## State

The pipeline has three states:

```
Idle ──▶ Running ──▶ Draining ──▶ Shutdown
                        │
                        ▼
                     Error
```

- **Idle**: Pipeline constructed but not started.
- **Running**: Pipeline processing messages.
- **Draining**: Shutdown requested; processing remaining messages.
- **Shutdown**: All processing complete; resources released.
- **Error**: Unrecoverable error; pipeline must be reconstructed.

## See Also

- [`../integration/OUTBOUND_PIPELINE_GUIDE.md`](../integration/OUTBOUND_PIPELINE_GUIDE.md)
- [`../integration/PIPELINE_ERROR_CODES.md`](../integration/PIPELINE_ERROR_CODES.md)
