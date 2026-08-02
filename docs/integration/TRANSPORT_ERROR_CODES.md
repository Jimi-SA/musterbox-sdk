# Transport Error Codes

All HTTP transport errors use the `MBX-HTTP-NNN` prefix.

| Code | Name | Description | Retryable |
|------|------|-------------|-----------|
| 001 | RequestTimeout | Request timed out | Yes |
| 002 | ConnectionFailed | Connection refused or DNS failure | Yes |
| 003 | TlsHandshakeFailed | TLS handshake failure | Yes |
| 004 | InvalidResponseFormat | Response is not valid JSON | No |
| 005 | ProtocolVersionMismatch | Response has incompatible protocol version | No |
| 006 | RateLimitExceeded | HTTP 429 received | Yes (with Retry-After) |
| 007 | IdempotencyCollision | HTTP 409 — idempotency key collision | No |
| 008 | AuthenticationRequired | HTTP 401 — authentication required | No |
| 009 | AuthorizationForbidden | HTTP 403 — forbidden | No |
| 010 | PayloadTooLarge | HTTP 413 — payload too large | No |
| 011 | RetryExhausted | All retry attempts exhausted | No |
| 012 | RequestCancelled | Request was cancelled via token | No |
| 013 | EndpointResolutionFailed | Could not resolve endpoint URL | No |
| 014 | InvalidIdempotencyKey | Idempotency key generation failed | No |

## Retryability

Each error has an associated `Retryability`:

- **SafeToRetry**: The operation can be retried with exponential backoff.
- **RetryAfterDelay(delay)**: Must wait for the specified delay before retrying.
- **DoNotRetry**: The error is terminal; do not retry.

## HTTP Status Code Mapping

| Status | Error Code | Notes |
|--------|------------|-------|
| 200-299 | — | Success |
| 400 | 004 | Invalid request format |
| 401 | 008 | Authentication required |
| 403 | 009 | Authorization forbidden |
| 409 | 007 | Idempotency key collision |
| 413 | 010 | Payload too large |
| 429 | 006 | Rate limit exceeded |
| 500-599 | 002 | Server error (retryable) |

## Remediation

| Code | Recommended Action |
|------|-------------------|
| 001 | Increase timeout or reduce network latency |
| 002 | Check network connectivity and endpoint URL |
| 003 | Verify TLS configuration and certificates |
| 004 | Ensure response is valid JSON and matches protocol schema |
| 005 | Update SDK version to match server protocol |
| 006 | Reduce request rate or implement server-side backoff |
| 007 | Do not retry; the operation was already received |
| 008 | Provide valid authentication credentials |
| 009 | Check permissions for the requested operation |
| 010 | Reduce payload size |
| 011 | Check server availability and increase max retry if appropriate |
| 012 | The operation was cancelled; check cancellation reason |
| 013 | Verify endpoint configuration and environment settings |
| 014 | This is a client bug; report to SDK maintainers |
