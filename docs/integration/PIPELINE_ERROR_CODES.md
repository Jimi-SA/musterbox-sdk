# Pipeline Error Codes

All outbound pipeline errors use the `MBX-PIPELINE-NNN` prefix.

| Code | Name | Description | Retryable |
|------|------|-------------|-----------|
| 001 | SerializationFailed | Message serialization failed | No |
| 002 | CompressionFailed | Message compression failed | No |
| 003 | BatchAssemblyFailed | Failed to assemble message batch | No |
| 004 | BatchFull | Batch capacity reached; sender should await flush | No |
| 005 | RateLimitExceeded | Rate limiter queue capacity exceeded | No |
| 006 | QueueBackpressure | Pipeline queue full; sender should apply backpressure | Yes |
| 007 | DeliveryTimeout | Message delivery timed out | Yes |
| 008 | RetryExhausted | All retry attempts exhausted | No |
| 009 | PipelineClosed | Pipeline is closed and cannot accept new messages | No |
| 010 | InvalidMessageFormat | Message failed schema validation | No |
| 011 | MessageTooLarge | Message or batch exceeds maximum permitted size | No |
| 012 | TransportError | Underlying transport returned an error | Yes |
| 013 | ShutdownInProgress | Pipeline is shutting down; new messages rejected | No |
| 014 | ConfigurationError | Pipeline configuration is invalid | No |
| 015 | InternalError | Unexpected internal pipeline error | No |

## Retryability

Each error has an associated `Retryability`:

- **SafeToRetry**: The operation can be retried after a delay.
- **DoNotRetry**: The error is terminal; do not retry.

## Remediation

| Code | Recommended Action |
|------|-------------------|
| 001 | Check message format compatibility with serializer |
| 002 | Verify compressor configuration and data format |
| 003 | Check batch size and message count limits |
| 004 | Await current batch flush before sending more messages |
| 005 | Increase rate limit or reduce message throughput |
| 006 | Increase pipeline capacity or slow message production |
| 007 | Increase delivery timeout or check network connectivity |
| 008 | Check server availability and increase max retry attempts |
| 009 | Create a new pipeline instance |
| 010 | Validate message against pipeline schema |
| 011 | Reduce message or batch payload size |
| 012 | Check transport status and connectivity |
| 013 | Wait for shutdown to complete or create new pipeline |
| 014 | Review pipeline configuration parameters |
| 015 | Report to SDK maintainers with pipeline state snapshot |
