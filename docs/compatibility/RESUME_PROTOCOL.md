# Resume Protocol Specification

## Overview

The Resume Protocol allows a WebSocket connection to be re-established after a transient disconnection without requiring a full session re-authentication or loss of event subscriptions. It provides at-most-once delivery guarantees for the reconnection window.

## Motivation

Game server WebSocket connections can drop due to network blips, backend deploys, or load balancer timeouts. Without a resume mechanism, each reconnect requires:

1. Full TLS handshake (2+ round trips).
2. Session token exchange.
3. Re-subscription to all event channels.
4. Potential loss of events during the gap.

The Resume Protocol reduces reconnection latency by allowing the client to present a resume token that proves prior authentication state.

## Resume Token

When a session is in the `Active` state, the server issues a **resume token** alongside the session token. The resume token:

- Is a cryptographically signed blob (HMAC-SHA256).
- Encodes: `session_id`, `connection_id`, `issued_at`, `expires_at`, and a server-side nonce.
- Has a shorter lifetime than the session token (default: 30 seconds).
- Can be used only once (consumed on successful resume or on expiry).

```rust
pub struct ResumeToken {
    inner: String,
    expires_at: Instant,
}
```

## Resume Flow

```
Client                     Server
  │                          │
  │── WebSocket Connect ────▶│
  │── Resume { token } ─────▶│
  │                          │── Verify signature
  │                          │── Check expiry
  │                          │── Check not already consumed
  │                          │── Restore connection state
  │◀── ResumeAck ───────────│
  │                          │
  │── (continue as normal) ─▶│
```

### Client Behavior

1. On disconnect, the client stores the most recent resume token.
2. On reconnection, the client sends the resume token immediately after the WebSocket upgrade.
3. If the server responds with `ResumeAck`, the connection resumes with all prior subscriptions intact.
4. If the server responds with `ResumeRejected`, the client falls back to full authentication.

### Server Behavior

1. On receiving a resume token, the server verifies the cryptographic signature.
2. The server checks that the token has not expired and has not been consumed.
3. If valid, the server restores the connection state (subscriptions, buffers) and marks the token as consumed.
4. If invalid, the server returns `ResumeRejected` and waits for standard authentication.

## Fallback

If the resume token is expired, consumed, or invalid, the client falls back to the standard authentication flow:

```
Client                     Server
  │                          │
  │── WebSocket Connect ────▶│
  │── Resume { token } ─────▶│
  │◀── ResumeRejected ──────│
  │── Authenticate { sess } ─▶│
  │◀── Authenticated ───────│
```

## Event Delivery Guarantees

### At-Most-Once During Resume

Events sent by the server during the disconnection window:

- **May be delivered**: If the server buffered them and the client reconnects within the resume window.
- **May be lost**: If the buffer overflows or the resume token expires.
- **Will not be duplicated**: The resume token consumption ensures exactly one state restoration.

Clients should design for at-most-once delivery by:

- Polling the control plane for missed state on reconnect.
- Using idempotent event handling.
- Implementing periodic state reconciliation from the backend.

## Configuration

```rust
use musterbox_websocket::ResumeConfig;

let config = ResumeConfig {
    enabled: true,
    token_ttl_secs: 30,
    server_buffer_size: 1024,   // Max buffered events per connection
    fallback_on_reject: true,   // Auto-fallback to full auth
};
```

## Limitations

- The resume token is single-use; each reconnect consumes a new token.
- The resume window is intentionally short (30s) to limit server-side buffer requirements.
- Server-side event buffering is best-effort; buffer overflow results in silent event loss.
- The Resume Protocol does not provide exactly-once delivery semantics.

## See Also

- [`WEBSOCKET_STATE_MACHINE.md`](../architecture/WEBSOCKET_STATE_MACHINE.md)
- [`WEBSOCKET_ERROR_CODES.md`](../integration/WEBSOCKET_ERROR_CODES.md)
- [`SESSION_LIFECYCLE.md`](../architecture/SESSION_LIFECYCLE.md)
