# Session Security Integration Guide

## Overview

Session security encompasses authentication, authorization, and token management for MusterBox SDK sessions. The `musterbox-session` crate handles credential validation, token refresh, and secure session binding.

## Authentication Flow

```
Client                  SDK                   Backend
  │                      │                      │
  │── connect(token) ───▶│── POST /session ────▶│
  │                      │                      │
  │                      │◀── session_token ────│
  │                      │    refresh_token      │
  │                      │    expires_at         │
  │                      │                      │
  │◀────── Ok ──────────│                      │
```

## Token Management

### Session Tokens

Session tokens are short-lived credentials used for WebSocket authentication. They are obtained during session creation and must be kept confidential.

```rust
use musterbox_session::SessionManager;

let manager = SessionManager::new();
let session = manager
    .create_session(auth_token)
    .await?;

// Session token for WebSocket connection
let ws_token = session.session_token();
```

### Token Refresh

The SDK automatically refreshes session tokens before expiry. Configure the refresh window in `SessionConfig`.

```rust
use musterbox_session::SessionConfig;

let config = SessionConfig {
    refresh_window_secs: 300,  // Refresh 5 minutes before expiry
    max_refresh_attempts: 3,
    refresh_backoff_ms: 1000,
};
```

### Token Revocation

Tokens can be revoked explicitly:

```rust
session.revoke().await?;
```

After revocation, the session token is invalidated and any active WebSocket connections are terminated.

## Session Binding

Each WebSocket connection is cryptographically bound to a session token. The binding prevents token reuse across different connections and provides:

- **Replay protection**: Each binding includes a unique nonce.
- **Connection association**: The server verifies the binding before accepting messages.
- **Session isolation**: Messages from one session cannot be injected into another.

## Expiration and Cleanup

| State | Action |
|-------|--------|
| Token expired | Session is terminated; client must re-authenticate |
| Refresh succeeds | New tokens issued; existing connections preserved |
| Refresh fails | Session terminated with `MBX-SESSION-006` |
| Token revoked | Immediate termination of all associated connections |

## Security Considerations

- Store tokens in secure storage (keychain, encrypted file, or environment variable).
- Never log session tokens or refresh tokens.
- Use short-lived session tokens and rely on automatic refresh.
- Revoke sessions on client disconnect or user logout.

## Error Handling

See [`SESSION_ERROR_CODES.md`](./SESSION_ERROR_CODES.md) for the complete list of session error codes and remediation steps.
