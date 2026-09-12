# Session Lifecycle

## Overview

A session represents an authenticated, stateful connection between the
MusterBox SDK client and the backend. `SessionManager` (in `musterbox-session`)
owns credentials and drives authentication, refresh, logout, and revocation.

## Session States

```
                  ┌──────────────┐
                  │   Idle       │
                  └──────┬───────┘
                         │ authenticate()
                         ▼
                  ┌──────────────┐
             ┌───▶│  Pending     │
             │    └──────┬───────┘
             │           │ session credentials received
             │           ▼
             │    ┌──────────────┐
             │    │  Active      │◀──────────────┐
             │    └──────┬───────┘               │
             │           │                        │
             │   refresh │  refresh_successful ───┘
             │   needed  │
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

These states describe observable lifecycle behavior; the implementation does
not expose a state enum. `SessionManager` tracks whether credentials exist,
whether the access token is still valid, and when refresh is due.

### Idle

No session exists. The SDK is not connected to the backend.

- **Entry**: SDK initialization or after session termination.
- **Exit**: `authenticate()` transitions to `Pending`.

### Pending

Authentication request has been sent to the backend; awaiting response.

- **Timeout**: Governed by `TransportConfig.request_timeout_ms` (default 10000).
- **On success**: Transitions to `Active` with stored session credentials.
- **On failure**: Returns to `Idle` with `MBX-SESSION-001`
  (`AuthenticationFailed`) or `MBX-SESSION-005` (`CredentialsNotFound`).

### Active

Session is authenticated and ready for use. This is the normal operating state.

- **Refresh check**: `has_valid_access_token()` reports validity;
  `should_refresh()` triggers when remaining token lifetime drops below the
  configured threshold percentage.
- **WebSocket binding**: An `EventPlane` can be built from the session's
  `access_token()` via the `SessionProvider` trait.
- **Exit**: Refresh needed, revocation, expiry, or explicit termination.

### Refreshing

Attempting to obtain a new session token before the current one expires.

- **Trigger**: `should_refresh()` returns true, or `access_token()` finds the
  token at/expired.
- **Mechanism**: `refresh(&refresher)` invokes a `TokenRefresher` and stores
  the new credentials. Network retries use `TransportConfig`
  (`max_retry_attempts`, `retry_base_delay_ms`, `retry_max_delay_ms`).
- **On success**: Transitions back to `Active` with new tokens.
- **On failure**: `RefreshFailed` (`MBX-SESSION-003`) or
  `RefreshFailedTransient` (`MBX-SESSION-006`); if the refresh token itself is
  expired, `TokenExpired` (`MBX-SESSION-002`).

### Revoked

Session explicitly revoked via API or by the backend.

- **Trigger**: `logout()` called, or the server sends a revocation signal
  handled by `handle_revocation()`.
- **Effect**: All associated WebSocket connections are terminated.
- **Exit**: Transitions to `Terminated`.

### Expired

Session token expired and refresh failed or was not attempted.

- **Exit**: A new `authenticate()` is required to return to `Active`.
- **Recovery**: Re-authenticate to create a new session.

### Terminated

Final state. Resources have been released. No further transitions.

## Session Configuration

```rust
use musterbox_config::SessionConfig;

let config = SessionConfig {
    token_refresh_threshold_percent: 75, // refresh at 75% of token lifetime
    credential_store_type: "in_memory".to_string(),
};
```

`SessionManager::new(store, game_id, threshold_pct)` takes the threshold
directly; the SDK wires it from `SessionConfig.token_refresh_threshold_percent`.

## Token Rotation

```
Active ──(lifetime ≤ threshold)──▶ Refreshing ──▶ Active (new token)
```

Tokens are rotated before expiry (default at 75% of remaining lifetime) so the
WebSocket connection is not disrupted during a refresh.

## Resource Cleanup

On session termination:

1. WebSocket connections are gracefully closed.
2. Pending messages in the outbound pipeline are drained or cancelled.
3. Credentials are removed from the credential store (`logout()`).
4. The session state is reset to `Idle`.

## Concurrency

`SessionManager` is `Send + Sync`. Multiple tasks can read
`access_token()`/`has_valid_access_token()` while a refresh is in flight;
`RefreshInProgress` (`MBX-SESSION-004`) signals concurrent refresh attempts.

## See Also

- [`../integration/SESSION_SECURITY_GUIDE.md`](../integration/SESSION_SECURITY_GUIDE.md)
- [`../integration/SESSION_ERROR_CODES.md`](../integration/SESSION_ERROR_CODES.md)
- [`WEBSOCKET_STATE_MACHINE.md`](./WEBSOCKET_STATE_MACHINE.md)
