# Outbound Pipeline Guide

## Overview

The outbound pipeline lives in the `musterbox-client` crate as
`OutboundPipeline`. It connects the durable event journal
(`musterbox-storage`), the real-time event plane (`musterbox-event-plane`),
and the session (`musterbox-session`): submitted events are appended to the
journal, claimed in batches, and flushed to the backend over the event plane.

> There is no `musterbox-pipeline` crate, no `PipelineConfig` /
> `SerializerConfig` / `CompressorConfig` / `BatcherConfig` / `RateLimiterConfig`,
> and no `pipeline.send(message)` API. Serialization, compression, and rate
> limiting are backend/platform concerns, not separate SDK config surfaces.

## Core Type

```rust
use musterbox_client::{OutboundPipeline, PipelineStatus, PipelineEvent};
use musterbox_client::{PipelineError, PipelineErrorCode};
```

```rust
impl OutboundPipeline {
    pub fn new(
        journal: Arc<dyn EventJournal>,
        plane: Arc<EventPlane>,
        session: Arc<SessionManager>,
        config: EventConfig,
    ) -> Self;

    pub async fn start(&self) -> Result<(), PipelineError>;
    pub async fn submit_event(
        &self,
        message_id: &str,
        canonical_envelope: &[u8],
        content_fingerprint: &str,
        envelope_fingerprint: &str,
        session_id: Option<&str>,
        game_id: Option<&str>,
        now_ms: u64,
    ) -> Result<StoredEvent, PipelineError>;
    pub async fn flush_batch(&self) -> Result<(), PipelineError>;
    pub async fn flush_loop(&self);
    pub async fn drain(&self) -> Result<(), PipelineError>;
    pub async fn shutdown(&self);
    pub async fn status(&self) -> PipelineStatus;
    pub fn recover_expired_claims(&self) -> Result<u64, PipelineError>;
}
```

## Configuration

`EventConfig` (from `musterbox-config`, nested under the config file):

| Field | Default | Purpose |
|---|---|---|
| `batch_size` | 25 | Events to accumulate before an automatic flush |
| `flush_interval_ms` | 1000 | Maximum interval between flushes |
| `max_event_size_bytes` | 65,536 | Per-event size cap |

## Pipeline Lifecycle

```rust
let pipeline = OutboundPipeline::new(journal, plane, session, EventConfig::default());
pipeline.start().await?;

// Submit a validated canonical envelope.
pipeline.submit_event(
    "msg-123", &canonical_bytes, &content_fp, &envelope_fp,
    Some(&session_id), Some(&game_id), now_ms,
).await?;

// Batch flush (manual mode) or run flush_loop() on a worker (continuous).
pipeline.flush_batch().await?;

// Status: Running | Draining | Drained | Degraded | Stopped
let status = pipeline.status().await;

// Graceful drain and shutdown.
pipeline.drain().await?;
pipeline.shutdown().await;
```

`PipelineStatus` transitions:
- `Stopped` → `start()` → `Running`
- `drain()` → `Draining` → `Drained`
- Delivery failures with retryable transport errors move the pipeline to
  `Degraded`; expired claims are recovered by `recover_expired_claims`.

`PipelineEvent` carries `event_type`, `message`, and an optional `sequence`
and is used for observability.

## Error Handling

See `PIPELINE_ERROR_CODES.md` for the full `PipelineErrorCode` list
(`PipelineNotRunning`, `SubmissionQueueFull`, `StorageAppendFailed`, etc.).

## Related Documents

- `docs/integration/PIPELINE_ERROR_CODES.md`
- `docs/integration/STORAGE_API_GUIDE.md` — the journal behind the pipeline
- `docs/integration/WEBSOCKET_API_GUIDE.md` — the event plane the pipeline flushes to
- `docs/architecture/OUTBOUND_PIPELINE_ARCHITECTURE.md`
- ADR-041 (outbound pipeline storage), ADR-042 (batching strategy)
