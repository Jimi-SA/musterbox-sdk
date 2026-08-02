# WebSocket State Machine

## Overview

The WebSocket event-plane client implements a deterministic state machine to manage connection lifecycle, reconnection, and session binding. Each state defines valid transitions, allowed operations, and error handling behavior.

## State Diagram

```
                    ┌──────────────┐
                    │   Disconnected│
                    └──────┬───────┘
                           │ connect()
                           ▼
                    ┌──────────────┐
              ┌────▶│  Connecting  │
              │     └──────┬───────┘
              │            │ handshake complete
              │            ▼
              │     ┌──────────────┐
              │     │  Handshake   │
              │     │  Negotiating │
              │     └──────┬───────┘
              │            │ subprotocol accepted
              │            ▼
              │     ┌──────────────┐
              │     │ Authenticating│
              │     └──────┬───────┘
              │            │ session bound
              │            ▼
              │     ┌──────────────┐
              │     │   Connected  │◀────┐
              │     └──────┬───────┘     │
              │            │             │
              │    disconnect│           │ heartbeat timeout
              │            │   ┌────────┴───┐
              │            ▼   │            │
              │     ┌──────────┴──┐         │
              │     │Reconnecting │─────────┘
              │     └──────┬───────┘
              │            │ reconnect
              │            │ exhausted
              │            ▼
              │     ┌──────────────┐
              └─────│   Disconnected│
                    └──────────────┘
```

## States

### Disconnected

Initial state. No WebSocket connection exists.

- **Entry**: None.
- **Exit**: `connect()` transitions to `Connecting`.
- **Allowed operations**: `connect()`.

### Connecting

DNS resolution and TCP/TLS connection in progress.

- **Timeout**: `handshake_timeout_ms` from config.
- **On success**: Transitions to `HandshakeNegotiating`.
- **On failure**: Transitions to `Reconnecting` (if retries remain) or `Disconnected`.
- **Allowed operations**: None (connect already in flight).

### HandshakeNegotiating

WebSocket upgrade in progress; negotiating subprotocol version.

- **Server response**: Must include supported subprotocol version.
- **On success**: Transitions to `Authenticating`.
- **On failure**: Transitions to `Reconnecting` or `Disconnected` with `MBX-WS-005`.
- **Allowed operations**: None.

### Authenticating

Sending session token and binding the session to the connection.

- **Message**: `Authenticate { session_token, connection_nonce }`.
- **On success**: Transitions to `Connected`.
- **On failure**: Transitions to `Disconnected` with `MBX-WS-014` or `MBX-WS-015`.
- **Allowed operations**: None.

### Connected

Active connection. Messages can be sent and received.

- **Heartbeat**: Timer started; expects periodic `HeartbeatAck`.
- **On heartbeat timeout**: Transitions to `Reconnecting`.
- **On server close**: Transitions to `Reconnecting` or `Disconnected`.
- **On explicit disconnect**: Transitions to `Disconnected`.
- **Allowed operations**: `send()`, `subscribe()`, `unsubscribe()`, `disconnect()`.

### Reconnecting

Waiting before reconnection attempt.

- **Delay**: Exponential backoff with jitter: `base_delay * 2^attempt + random(0, jitter)`.
- **On retry available**: Transitions to `Connecting`.
- **On retry exhausted**: Transitions to `Disconnected` with `MBX-WS-013`.
- **Allowed operations**: `disconnect()` (cancels reconnection).

## Transitions

| From | To | Trigger |
|------|----|---------|
| Disconnected | Connecting | `connect()` called |
| Connecting | HandshakeNegotiating | TCP/TLS established |
| Connecting | Reconnecting | Connection failure |
| HandshakeNegotiating | Authenticating | Subprotocol accepted |
| HandshakeNegotiating | Reconnecting | Subprotocol rejected |
| Authenticating | Connected | Session bound |
| Authenticating | Disconnected | Authentication failure |
| Connected | Reconnecting | Disconnect or heartbeat timeout |
| Connected | Disconnected | Explicit `disconnect()` |
| Reconnecting | Connecting | Retry delay elapsed |
| Reconnecting | Disconnected | Retries exhausted |

## Thread Safety

The state machine is protected by a `RwLock` and can be accessed from multiple threads:

- `connect()`, `disconnect()`, `send()`: Acquire write lock.
- `state()`: Acquire read lock.
- Connection state changes from the worker thread acquire write lock.

## Error Recovery

- Transient errors (network, timeout) trigger reconnection.
- Authentication errors are terminal and return to `Disconnected`.
- Protocol negotiation failures are terminal and return to `Disconnected`.

## See Also

- [`../integration/WEBSOCKET_API_GUIDE.md`](../integration/WEBSOCKET_API_GUIDE.md)
- [`../integration/WEBSOCKET_ERROR_CODES.md`](../integration/WEBSOCKET_ERROR_CODES.md)
- [`SESSION_LIFECYCLE.md`](./SESSION_LIFECYCLE.md)
