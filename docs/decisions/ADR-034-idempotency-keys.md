# ADR-034: Idempotency Key Generation and Reuse Strategy for Control-Plane Mutations

**Status:** Accepted  
**Date:** 2026-07-30  
**Deciders:** SDK Architecture Team  
**Tags:** transport, idempotency, safety, retry

## Context

Control-plane mutations (session creation, token refresh, event submission) must be safe to retry. The server uses idempotency keys to detect duplicate requests. The client must:

1. Generate a unique key per logical operation.
2. Reuse the same key across retries of the same operation.
3. Never reuse a key across different operations.
4. Discard keys only after the operation succeeds or is abandoned.

## Decision

Use a centralized `IdempotencyTracker` that maps operation identifiers (string keys derived from the request path and logical parameters) to `IdempotencyKey` values (UUIDv4).

### Key Generation

- Keys are generated using `uuid::Uuid::new_v4()` (random UUIDv4).
- The tracker generates a key on first request for a given operation string.
- The key is stored in memory for the lifetime of the operation.
- Retries for the same operation use `get_or_create_key()`, which returns the stored key.

### Key Reuse Rules

- **Same logical operation, same retry**: Reuse the same key.
- **Different logical operations**: Different keys (different operation strings).
- **After success**: The key should be removed from the tracker to allow new operations with different keys.
- **After failure (terminal)**: The key should be removed.

### Mapping Strategy

Operation identifiers are constructed as:
```
{http_method}:{path}:{body_fingerprint}
```

This ensures that:
- Retries of the same PUT to `/v1/session` with the same body get the same key.
- A new session request with different parameters gets a different key.
- GET requests (idempotent by nature) do not need keys.

## Consequences

- In-memory tracker grows with concurrent operations; bounded by the number of in-flight requests.
- Keys are lost on process restart; the server's Idempotency-Key TTL handles this.
- No persistence needed; keys are ephemeral.

## Related

- ADR-035: Exponential backoff with jitter and retry-after
- RFC 7231: Idempotent methods
