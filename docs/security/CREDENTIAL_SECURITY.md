# Credential Security

## Overview

This document describes how the MusterBox SDK handles credentials — API keys, session tokens, refresh tokens, and any other secrets used for authentication. The SDK follows a strict policy of minimizing credential exposure in memory, logs, and error messages.

## Credential Types

| Credential | Source | Lifetime | Storage |
|------------|--------|----------|---------|
| API Key | Configuration or environment | Permanent (until rotated) | Process memory |
| Session Token | Server-issued | Short-lived (default: 1h) | Process memory |
| Refresh Token | Server-issued | Long-lived (default: 24h) | Process memory |
| Auth Code | OAuth callback | Single-use | Never stored |

## Memory Management

### Allocation

- All credentials are stored in heap-allocated buffers, not stack-allocated.
- The SDK uses `secrecy::SecretString` and `secrecy::SecretVec<u8>` for sensitive data.
- Secret types implement `Drop` that zeroes memory before deallocation.

### Zeroing

```rust
impl Drop for SessionToken {
    fn drop(&mut self) {
        self.0.as_mut().zeroize();
    }
}
```

### Protection

- Credentials are never copied unnecessarily; the SDK uses move semantics.
- `Clone` is intentionally not implemented for credential types.
- Debug formatting for credential types is explicitly disabled.

## Transmission

- Credentials are sent only over TLS-encrypted channels.
- Session tokens are included in WebSocket connection headers, not query strings.
- API keys are sent in the `Authorization` header using a Bearer scheme.
- Credentials are never included in log messages (see [Redaction Policy](./REDACTION_POLICY.md)).

## Logging and Error Messages

- Credential values are redacted from all log output, including debug logs.
- Error messages may include credential types (`"session token expired"`) but never values.
- The SDK does not include credential values in panic messages.

## Environment Variables

The following environment variables are recognized for credential provisioning:

| Variable | Purpose |
|----------|---------|
| `MUSTERBOX_API_KEY` | API key for authentication |
| `MUSTERBOX_AUTH_TOKEN` | OAuth or pre-issued auth token |

These variables are read once at initialization and the process environment is not re-scanned.

## Best Practices for Integrators

1. **Supply credentials at runtime** — never hardcode credentials in source files.
2. **Use environment variables or secure vaults** — avoid configuration files with secrets.
3. **Rotate API keys regularly** — the SDK supports live credential updates via `SessionManager::store_credentials()`.
4. **Revoke unused sessions** — call `SessionManager::logout()` when a session is no longer needed.
5. **Do not log credentials** — if you wrap the SDK, ensure your logging does not capture credential values.
6. **Limit credential scope** — use the least-privileged API key possible for your integration.

## Incident Response

If credentials are suspected compromised:

1. Revoke all active sessions via the backend API.
2. Rotate API keys.
3. Issue new credentials.
4. Audit logs for unauthorized access using correlation IDs.

## See Also

- [`REDACTION_POLICY.md`](./REDACTION_POLICY.md)
- [`WEBSOCKET_TRUST_MODEL.md`](./WEBSOCKET_TRUST_MODEL.md)
