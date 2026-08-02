# Session Lifecycle

## Overview

A session represents an authenticated, stateful connection between the MusterBox SDK client and the backend. Sessions have a well-defined lifecycle spanning creation, active use, and termination.

## Session States

```
                    ┌──────────────┐
                    │    Idle      │
                    └──────┬───────┘
                           │ create_session()
                           ▼
                    ┌──────────────┐
               ┌───▶│  Pending     │
               │    └──────┬───────┘
               │           │ session_token received
               │           ▼
               │    ┌──────────────┐
               │    │  Active      │◀──────────────┐
               │    └──────┬───────┘               │
               │           │                        │
               │    refresh│  refresh_successful ───┘
               │    needed │
               │           ▼
               │    ┌──────────────┐
               │    │  Refreshing  │
               │    └──────┬───────┘
               │           │ refresh failed
               │           ▼
          ┌────┴────┐ ┌──────────┐
          │ Revoked │ │ Expired  │
          └────┬────┘ └────┬─────┘
               │           │
               ▼           ▼
          ┌────────────────────┐
          │    Terminated      │
          └────────────────────┘
```

### Idle

No session exists. The SDK is not connected to the backend.

- **Entry**: SDK initialization or after session termination.
- **Exit**: `create_session()` transitions to `Pending`.

### Pending

Session creation request has been sent to the backend; awaiting response.

- **Timeout**: Configurable via `SessionConfig.request_timeout_ms`.
- **On success**: Transitions to `Active` with a session token and refresh token.
- **On failure**: Returns to `Idle` with `MBX-SESSION-001` or `MBX-SESSION-002`.

### Active

Session is authenticated and ready for use. This is the normal operating state.

- **Token expiry timer**: Monitors remaining token lifetime.
- **Refresh window**: When remaining lifetime drops below `refresh_window_secs`, transitions to `Refreshing`.
- **WebSocket binding**: An `EventPlaneClient` can be bound to the session.
- **Exit**: Refresh needed, revocation, expiry, or explicit termination.

### Refreshing

Attempting to obtain a new session token before the current one expires.

- **Retry**: Up to `max_refresh_attempts` with `refresh_backoff_ms` delay.
- **On success**: Transitions back to `Active` with new tokens.
- **On failure**: Transitions to `Expired` with `MBX-SESSION-005` or `MBX-SESSION-006`.

### Revoked

Session explicitly revoked via API or by the backend.

- **Trigger**: `session.revoke()` called, or server sends revocation signal.
- **Effect**: All associated WebSocket connections are terminated.
- **Exit**: Transitions to `Terminated`.

### Expired

Session token expired and refresh failed or was not attempted.

- **Exit**: New `create_session()` required to return to `Active` (via `Pending`).
- **Recovery**: Must re-authenticate to create a new session.

### Terminated

Final state. Resources have been released. No further transitions.

## Session Configuration

```rust
use musterbox_session::SessionConfig;

let config = SessionConfig {
    request_timeout_ms: 10000,
    refresh_window_secs: 300,      // Refresh 5 min before expiry
    max_refresh_attempts: 3,
    refresh_backoff_ms: 1000,
    session_ttl_secs: 3600,        // 1 hour
    refresh_token_ttl_secs: 86400, // 24 hours
};
```

## Token Rotation

```
Active ──(t - refresh_window)──▶ Refreshing ──▶ Active (new token)
                                                     │
                                          old token expires
                                                     │
                                                     ▼
                                              Still Active
                                         (new token valid)
```

Tokens are rotated silently in the background. The WebSocket connection is not disrupted during a refresh. The old token remains valid until its natural expiry, but the client switches to the new token immediately.

## Resource Cleanup

On session termination:

1. WebSocket connections are gracefully closed.
2. Pending messages in the outbound pipeline are drained or cancelled.
3. Tokens are zeroed in memory.
4. The session state is reset to `Idle`.

## Concurrency

`SessionManager` is `Send + Sync`. Multiple tasks can:

- Create sessions concurrently (each gets an independent session handle).
- Monitor session state via shared `SessionHandle` references.
- Receive session lifecycle events through a broadcast channel.

## See Also

- [`../integration/SESSION_SECURITY_GUIDE.md`](../integration/SESSION_SECURITY_GUIDE.md)
- [`../integration/SESSION_ERROR_CODES.md`](../integration/SESSION_ERROR_CODES.md)
- [`WEBSOCKET_STATE_MACHINE.md`](./WEBSOCKET_STATE_MACHINE.md)
