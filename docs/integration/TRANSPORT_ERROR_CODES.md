# Transport Error Codes

All HTTP transport errors use the `MBX-HTTP-NNN` prefix.

| Code | Name | Description | Retryable |
|------|------|-------------|-----------|
| MBX-HTTP-001 | RequestTimeout | Request timed out | Yes |
| MBX-HTTP-002 | ConnectionFailed | Connection refused or DNS failure | Yes |
| MBX-HTTP-003 | TlsHandshakeFailed | TLS handshake failure | Yes |
| MBX-HTTP-004 | InvalidResponseFormat | Response is not valid JSON | No |
| MBX-HTTP-005 | ProtocolVersionMismatch | Response has incompatible protocol version | No |
| MBX-HTTP-006 | RateLimitExceeded | HTTP 429 received | Yes (with Retry-After) |
| MBX-HTTP-007 | IdempotencyCollision | HTTP 409 — idempotency key collision | No |
| MBX-HTTP-008 | AuthenticationRequired | HTTP 401 — authentication required | No |
| MBX-HTTP-009 | AuthorizationForbidden | HTTP 403 — forbidden | No |
| MBX-HTTP-010 | PayloadTooLarge | HTTP 413 — payload too large | No |
| MBX-HTTP-011 | RetryExhausted | All retry attempts exhausted | No |
| MBX-HTTP-012 | RequestCancelled | Request was cancelled via token | No |
| MBX-HTTP-013 | EndpointResolutionFailed | Could not resolve endpoint URL | No |
| MBX-HTTP-014 | InvalidIdempotencyKey | Idempotency key generation failed | No |

## Retryability

Each error has an associated `Retryability`:

- **SafeToRetry**: The operation can be retried with exponential backoff.
- **RetryAfterDelay(delay)**: Must wait for the specified delay before retrying.
- **DoNotRetry**: The error is terminal; do not retry.

## HTTP Status Code Mapping

| Status | Error Code | Notes |
|--------|------------|-------|
| 200-299 | — | Success |
| 400 | MBX-HTTP-004 | Invalid request format |
| 401 | MBX-HTTP-008 | Authentication required |
| 403 | MBX-HTTP-009 | Authorization forbidden |
| 409 | MBX-HTTP-007 | Idempotency key collision |
| 413 | MBX-HTTP-010 | Payload too large |
| 429 | MBX-HTTP-006 | Rate limit exceeded |
| 500-599 | MBX-HTTP-002 | Server error (retryable) |

## Remediation

| Code | Recommended Action |
|------|-------------------|
| MBX-HTTP-001 | Increase timeout or reduce network latency |
| MBX-HTTP-002 | Check network connectivity and endpoint URL |
| MBX-HTTP-003 | Verify TLS configuration and certificates |
| MBX-HTTP-004 | Ensure response is valid JSON and matches protocol schema |
| MBX-HTTP-005 | Update SDK version to match server protocol |
| MBX-HTTP-006 | Reduce request rate or implement server-side backoff |
| MBX-HTTP-007 | Do not retry; the operation was already received |
| MBX-HTTP-008 | Provide valid authentication credentials |
| MBX-HTTP-009 | Check permissions for the requested operation |
| MBX-HTTP-010 | Reduce payload size |
| MBX-HTTP-011 | Check server availability and increase max retry if appropriate |
| MBX-HTTP-012 | The operation was cancelled; check cancellation reason |
| MBX-HTTP-013 | Verify endpoint configuration and environment settings |
| MBX-HTTP-014 | This is a client bug; report to SDK maintainers |
