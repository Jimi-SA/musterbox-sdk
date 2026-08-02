# ADR-035: Exponential Backoff with Jitter and Strict Adherence to `Retry-After`

**Status:** Accepted  
**Date:** 2026-07-30  
**Deciders:** SDK Architecture Team  
**Tags:** transport, retry, reliability, rate-limiting

## Context

The HTTP control-plane client must handle transient failures (network blips, server overload, rate limiting) without overwhelming the server or producing unacceptable latency for the caller.

## Decision

Implement a configurable retry policy with:

### Exponential Backoff with Jitter

```
delay = min(max_delay, base_delay * 2^attempt + random_jitter(0, delay/2))
```

Where:
- `base_delay`: Configurable (default 200ms).
- `max_delay`: Configurable (default 10s).
- `attempt`: Zero-indexed attempt number.
- `jitter`: Random value between 0 and 50% of the computed delay.

### Retry-After Respect

When the server returns a `Retry-After` header (either delta-seconds or HTTP-date format), the client MUST:

1. Parse the header value.
2. Wait the specified duration before retrying.
3. NOT apply exponential backoff on top of `Retry-After`.

If `X-RateLimit-Reset` or similar headers are present and `Retry-After` is absent, those may be used as a fallback.

### Non-Retryable Errors

The following status codes are NEVER retried:
- 400 (Bad Request) — client protocol error
- 401 (Unauthorized) — authentication required
- 403 (Forbidden) — authorization denied
- 409 (Conflict) — idempotency key collision
- 413 (Payload Too Large) — request too large
- Any 4xx except 429

The following status codes ARE retried:
- 429 (Too Many Requests) — with `Retry-After` respect
- 5xx (Server Error) — with exponential backoff
- Connection errors, timeouts, TLS failures — with exponential backoff

### Cancellation

A `CancellationToken` can abort the retry loop immediately. If the token is cancelled during a delay, the retry is abandoned and the error is surfaced as `MBX-HTTP-012`.

## Consequences

- Retry adds latency proportional to the number of retries.
- Jitter prevents thundering herd on server recovery.
- `Retry-After` prevents hammering rate-limited endpoints.
- Maximum total retry time is bounded by `max_attempts * max_delay`.

## Related

- ADR-034: Idempotency key generation and reuse
- RFC 7231 Section 7.1.3: Retry-After
