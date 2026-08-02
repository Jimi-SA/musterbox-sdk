# Outbound Pipeline Integration Guide

## Overview

The outbound pipeline is a configurable processing chain that transforms, validates, and delivers messages from the SDK to the MusterBox backend. It sits between the runtime and the transport layer, providing reliability guarantees and observability.

## Architecture

```
Runtime → OutboundPipeline → Transport → Backend
             │
             ├── Serializer
             ├── Compressor
             ├── Batcher
             ├── RateLimiter
             └── RetryHandler
```

## Pipeline Configuration

```rust
use musterbox_pipeline::{
    OutboundPipeline, PipelineConfig, SerializerConfig,
    CompressorConfig, BatcherConfig, RateLimiterConfig,
};

let config = PipelineConfig {
    serializer: SerializerConfig::MessagePack,
    compressor: Some(CompressorConfig::Zstd {
        level: 3,
    }),
    batcher: Some(BatcherConfig {
        max_batch_size: 1024 * 64,  // 64KB
        max_batch_delay_ms: 50,
    }),
    rate_limiter: Some(RateLimiterConfig {
        max_messages_per_second: 1000,
        burst_size: 100,
    }),
    retry: RetryConfig {
        max_attempts: 3,
        base_delay_ms: 100,
        max_delay_ms: 5000,
    },
};

let pipeline = OutboundPipeline::new(config);
```

## Sending Messages

```rust
use musterbox_pipeline::OutboundMessage;

let message = OutboundMessage::new("player:move", payload)?;
pipeline.send(message).await?;
```

## Batch Processing

When batching is enabled, messages are buffered until either the batch size or delay threshold is reached. The batcher then flushes the batch as a single WebSocket frame.

## Rate Limiting

The rate limiter enforces a maximum throughput. Messages exceeding the limit are queued and released at the configured rate. If the queue exceeds capacity, backpressure is applied to the sender.

## Retry Handling

Messages that fail to send are retried according to the retry configuration. The retry handler distinguishes between:

- **Transient failures**: Connection drops, timeouts — retried with backoff.
- **Terminal failures**: Invalid message format, authentication errors — returned as errors immediately.

## Monitoring

The pipeline emits metrics for every stage:

| Metric | Description |
|--------|-------------|
| `pipeline.messages.sent` | Total messages sent |
| `pipeline.messages.failed` | Total failures |
| `pipeline.batch.size` | Current batch size |
| `pipeline.rate.queue_depth` | Rate limiter queue depth |
| `pipeline.retry.attempts` | Retry attempt count |

## Error Handling

See [`PIPELINE_ERROR_CODES.md`](./PIPELINE_ERROR_CODES.md) for the complete list of pipeline error codes and remediation steps.
