# Redaction Policy

## Overview

The MusterBox SDK redacts sensitive information from all log output, error messages, and tracing spans to prevent credential leakage. This document specifies what is redacted, when, and how the redaction is applied.

## Redacted Fields

### HTTP Headers

The following headers are redacted in all HTTP and WebSocket logging (replaced with `[REDACTED]`):

- `Authorization`
- `Cookie`
- `Set-Cookie`
- `X-Api-Key`
- `X-Auth-Token`
- `Proxy-Authorization`
- `X-Session-Token`
- `X-Refresh-Token`

### JSON Body Fields

The following JSON fields are redacted in log output at all levels:

- `token`, `access_token`, `refresh_token`
- `secret`, `password`, `passphrase`
- `api_key`, `apiKey`
- `private_key`, `privateKey`
- `client_secret`, `clientSecret`
- `authorization_code`, `auth_code`
- `credential`, `credentials`
- `session_token`, `sessionToken`

### URLs

URLs containing credentials (e.g., `https://user:pass@host/path`) are redacted to `https://[REDACTED]@host/path` before logging.

### Query Parameters

The following query parameters are redacted from URL logging:

- `token`
- `api_key`
- `access_token`
- `auth_code`

## Redaction Levels

### Debug Logging

At debug level, redacted fields show `[REDACTED]` with the field name preserved for debugging structure:

```
Authorization: [REDACTED]
body.token: [REDACTED]
```

### Info and Above

At info level and above, entire log entries containing redactable data may be suppressed if their primary purpose is to log sensitive information.

### Tracing Spans

Tracing span attributes containing sensitive fields are redacted at the source. No sensitive data reaches the tracing subscriber.

## Implementation

Redaction is performed at the serialization boundary within the `musterbox-transport` and `musterbox-diagnostics` crates. The redactor inspects structured log data before emitting it to the logging backend.

```rust
fn redact_value(key: &str, value: &mut serde_json::Value) {
    if REDACTED_KEYS.contains(&key) {
        *value = serde_json::Value::String("[REDACTED]".to_string());
    }
}
```

## Testing

The redaction behavior is covered by property-based tests that verify:

1. Known sensitive field names are always redacted.
2. Non-sensitive fields with similar values are not redacted.
3. Nested JSON objects are recursively inspected.
4. Arrays containing sensitive fields are handled correctly.

## Edge Cases

| Scenario | Behavior |
|----------|----------|
| Empty string in sensitive field | Still redacted |
| Null value in sensitive field | Still redacted (field name shown, value hidden) |
| Nested sensitive key | Recursively redacted |
| Sensitive key in array element | Redacted |
| Custom field matching sensitive pattern | Redacted (conservative matching) |

## Non-Redaction

The following are explicitly **not** redacted:

- Error codes and error descriptions (e.g., `MBX-WS-001`)
- Message types and channel names
- Timestamps and durations
- Correlation IDs and request IDs
- Non-sensitive configuration values (timeouts, limits, etc.)

## See Also

- [`CREDENTIAL_SECURITY.md`](./CREDENTIAL_SECURITY.md)
- [`../integration/TRANSPORT_SECURITY.md`](../integration/TRANSPORT_SECURITY.md)
