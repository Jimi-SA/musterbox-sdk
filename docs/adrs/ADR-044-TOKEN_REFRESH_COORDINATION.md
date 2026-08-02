# ADR-044: Token Refresh Coordination with WebSocket State

## Status

Accepted

## Date

2026-07-29

## Context

The MusterBox SDK uses short-lived access tokens (ADR-043) for WebSocket
authentication. These tokens expire after at most 1 hour. When a token
expires or is rejected, the SDK must obtain a new token and re-authenticate.

This creates a coordination problem between the credential lifecycle and the
WebSocket connection state machine (ADR-038):

- **If the token expires while connected**: The server will close the
  WebSocket with a `TOKEN_EXPIRED` close code. The client must obtain a new
  token and reconnect.
- **If the token expires while in backoff**: The client should not reconnect
  with an expired token. It must first refresh the token, then reconnect.
- **If the token is rejected by the server**: The server may reject a token
  that the client believes is valid (clock skew, revoked token, etc.). The
  client must invalidate its cached token and obtain a fresh one.
- **Proactive refresh**: The client could proactively refresh the token before
  it expires, avoiding a disconnect. However, this requires coordination with
  the connection state — the refresh should happen while connected, during a
  quiescent period.

Without explicit coordination, the system may exhibit:
- **Reconnect storms**: Expired token disconnects the client, which
  reconnects with the same expired token, which is rejected again — looping
  until the token is refreshed.
- **Stale token reconnection**: During backoff, the client may attempt to
  reconnect with a token that expired during the backoff period.
- **Concurrent refreshes**: Multiple tasks may trigger token refreshes
  simultaneously, flooding the auth server.

## Decision

We introduce a **TokenRefreshCoordinator** that synchronizes credential
lifecycle with the WebSocket connection state machine.

### Architecture

```rust
pub struct TokenRefreshCoordinator {
    provider: Arc<dyn CredentialProvider>,
    current_token: RwLock<Option<AccessToken>>,
    refresh_task: Mutex<Option<JoinHandle<()>>>,
    state: ConnectionStateHandle,
    config: TokenRefreshConfig,
}

pub struct TokenRefreshConfig {
    /// How early before expiry to proactively refresh. Default: 60 seconds.
    pub refresh_lead_time: Duration,
    /// Minimum interval between refresh attempts. Default: 10 seconds.
    pub min_refresh_interval: Duration,
    /// Maximum backoff between failed refresh attempts. Default: 5 minutes.
    pub max_refresh_backoff: Duration,
}
```

### Coordination Rules

1. **Proactive refresh during connection**: When the connection is in
   `Connected` state and the token's remaining lifetime drops below
   `refresh_lead_time`, the coordinator initiates a refresh. The new token
   is cached and used for future reconnections.

2. **Refresh before reconnect**: Before transitioning from `Backoff` to
   `Connecting`, the state machine checks with the coordinator for a valid
   token. If the cached token is expired, a refresh is performed before
   the connection attempt.

3. **Token rejection during connection**: When the server sends a
   `TOKEN_EXPIRED` close code or rejects authentication:
   a. The connection state transitions to `Disconnecting { reason:
      CredentialExpired }`.
   b. The coordinator is notified and invalidates the cached token.
   c. The coordinator calls `provider.on_rejected()` to obtain a fresh
      token.
   d. The state machine transitions to `Backoff` and then `Connecting`
      with the new token.

4. **Deduplication of refresh attempts**: All token refresh requests
   go through a single `refresh_if_needed()` method that uses a mutex to
   prevent concurrent refreshes:

```rust
pub async fn refresh_if_needed(&self) -> Result<AccessToken, CredentialError> {
    // Fast path: cached token is still valid.
    if let Some(token) = self.current_token.read().await.as_ref() {
        if is_token_valid(token, self.config.refresh_lead_time) {
            return Ok(token.clone());
        }
    }

    // Slow path: acquire refresh lock and refresh.
    let mut guard = self.refresh_lock.lock().await;
    // Double-check after acquiring lock.
    if let Some(token) = self.current_token.read().await.as_ref() {
        if is_token_valid(token, self.config.refresh_lead_time) {
            return Ok(token.clone());
        }
    }

    let new_token = self.provider.get_token().await?;
    *self.current_token.write().await = Some(new_token.clone());
    Ok(new_token)
}
```

### State Machine Integration

```
                  ┌────────────────────────┐
                  │  TokenRefreshCoordinator│
                  │                        │
                  │  - Holds current token │
                  │  - Proactive refresher │
                  │  - Rejection handler   │
                  └─────────┬──────────────┘
                            │
                            │ get_token()
                            │ on_rejected()
                            v
                  ┌────────────────────────┐
                  │ ConnectionStateMachine  │
                  │                        │
                  │  States:               │
                  │  - Connecting          │
                  │  - Connected (active)  │
                  │  - Backoff (waiting)   │
                  │  - Disconnected        │
                  │  - PermanentlyFailed   │
                  └────────────────────────┘
```

#### Refresh Timing

```
Token acquired at T0 (valid for 3600s)
       │
       ├───────────────────────────────────────────────┤
       │                                               │
T0     │                                         T0+3600
       │                                               │
       │  Proactive refresh window (60s)               │
       │  ┌─────────────────────────────────────┐       │
       │  │ refresh_if_needed() called           │       │
       │  │ when remaining < refresh_lead_time   │       │
       │  └─────────────────────────────────────┘       │
       │                                         T0+3540│
       │                                          T0+3600
       │                                         (expires)
```

### Failure Modes

| Scenario | Behavior |
|----------|----------|
| Proactive refresh fails | Token continues to be used. If it expires before next refresh, server disconnects. |
| Server rejects token | Coordinator calls `on_rejected()`, gets new token, reconnects. |
| Refresh during backoff fails | Backoff continues. Next reconnect attempt triggers another refresh. |
| Auth server unavailable | Coordinator backs off (exponential, `max_refresh_backoff`). Connection stays in backoff. |

## Consequences

### Positive

- **No reconnect storms**: The coordinator ensures a valid token is obtained
  before every connection attempt. The `min_refresh_interval` prevents
  rapid-fire refresh attempts.
- **Proactive refresh reduces disconnects**: By refreshing before the token
  expires, the client avoids token-related disconnections during normal
  operation.
- **Single refresh point**: All refresh logic is centralized in the
  coordinator. State machine transitions do not need to understand credential
  details.
- **Clear separation of concerns**: The coordinator handles "when and how to
  refresh tokens." The state machine handles "when to connect." The provider
  handles "where to get tokens from."

### Negative

- **Coordinator becomes a singleton**: All credential-aware code paths must
  go through the coordinator. If any code path bypasses it (e.g., a
  misconfigured test), it may use stale tokens.
- **Memory for cached token**: The coordinator holds the access token in
  memory. If the process is dumped, the token is exposed. Mitigation: tokens
  are short-lived (max 1 hour) and the coordinator zeroes memory on drop.
- **Refresh lock contention**: Under high reconnect rates, the refresh lock
  could be contended. Mitigation: the fast path (cached valid token) avoids
  the lock entirely.

### Risks

- **Coordinator becomes a bottleneck**: If all token operations (refresh,
  validation, cache) go through one struct, it may limit throughput.
  Mitigation: the coordinator is only invoked on connect/disconnect events,
  which are rare relative to message throughput.
- **Proactive refresh during backoff**: If the token expires during backoff,
  the coordinator should refresh before the next connect attempt. But if the
  backoff is very long (e.g., 5 minutes), a proactive refresh during backoff
  may obtain a token that expires before the backoff completes. Mitigation:
  the coordinator defers refresh until the connection attempt is imminent
  (within `refresh_lead_time` of the backoff timer elapsing).
