# Pipeline Error Codes

All outbound pipeline errors use the `MBX-PIPELINE-NNN` prefix. The canonical
source is `PipelineErrorCode` in `crates/musterbox-client/src/error.rs`.

| Code | Name | Description |
|------|------|-------------|
| MBX-PIPELINE-001 | `InvalidEventPayload` | Invalid event payload |
| MBX-PIPELINE-002 | `SequenceOverflow` | Sequence number overflow |
| MBX-PIPELINE-003 | `EventIdGenerationFailed` | Event ID generation failed |
| MBX-PIPELINE-004 | `StorageAppendFailed` | Storage append failed |
| MBX-PIPELINE-005 | `BatchFormationFailed` | Batch formation failed |
| MBX-PIPELINE-006 | `SendFailed` | Send failed |
| MBX-PIPELINE-007 | `SubmissionQueueFull` | Submission queue is full |
| MBX-PIPELINE-008 | `AcknowledgementTimeout` | Acknowledgement timeout |
| MBX-PIPELINE-009 | `ExplicitRejection` | Explicit rejection from backend |
| MBX-PIPELINE-010 | `RetryExhausted` | Retry budget exhausted |
| MBX-PIPELINE-011 | `DeadLetterTransition` | Dead letter transition |
| MBX-PIPELINE-012 | `RecoveryFailed` | Recovery failed |
| MBX-PIPELINE-013 | `ShutdownWithPendingEvents` | Shutdown with pending events |
| MBX-PIPELINE-014 | `DuplicateEventDetected` | Duplicate event detected |
| MBX-PIPELINE-015 | `PipelineNotRunning` | Pipeline is not running |

`PipelineError` carries a `code` (this enum) and a `message`. Display format is
`MBX-PIPELINE-NNN: <message>`.

## Scope

These codes are the outbound-pipeline namespace (`musterbox-client`
`OutboundPipeline`). Related namespaces:

- Delivery/transport failures surface as `MBX-TRANSPORT-NNN`
  (see `TRANSPORT_ERROR_CODES.md`).
- Submission-queue capacity on the SDK handle surfaces as
  `MBX-SDK-005 PipelineFull` (see the SDK error reference).
- Storage persistence failures inside the pipeline wrap `MBX-STORAGE-NNN`
  (see `STORAGE_ERROR_CODES.md`).

## Handling

Match on `PipelineErrorCode` by code string for programmatic handling; treat
`SubmissionQueueFull`, `SendFailed`, and `RetryExhausted` as the expected
retry/backpressure signals in the outbound path.
