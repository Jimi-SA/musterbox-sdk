# ADR-039: Resume Token Protocol for Reconnection

## Status

Accepted

## Date

2026-07-29

## Context

When a WebSocket connection drops, the SDK must reconnect without losing
messages or causing duplicates. Simple approaches have significant drawbacks:

- **Full re-sync**: After reconnect, the client re-requests all missed messages
  from the server. This is bandwidth-intensive and introduces latency.
- **Last-known sequence number**: The client sends its last processed sequence
  number. The server replays everything after it. However, this approach breaks
  if the server's log has been compacted or pruned past that sequence number.
- **No resumption**: The client reconnects as a brand-new session. The server
  has no memory of prior state. This forces the client to re-subscribe or
  re-register for topics, channels, or subscriptions.

MusterBox needs a reconnection strategy that:
1. Survives server-side log compaction.
2. Requires minimal state on both sides.
3. Handles the case where the client missed messages during the disconnection.
4. Avoids duplicate delivery of already-processed messages.

## Decision

We adopt a **resume token protocol** where the server issues an opaque,
cryptographically signed token on each successful connection. The client stores
the most recent resume token and presents it on reconnection.

### Protocol Flow

```
Client                     Server
  |                          |
  |── CONNECT ──────────────>|
  |  (auth token)            |
  |                          |── Validate auth
  |                          |── Create session
  |                          |── Sign resume token
  |<── CONNECTED ────────────|
  |    resume_token="abc..." |
  |                          |
  |  ... normal messaging ...|
  |                          |
  |  DISCONNECT (or timeout) |
  |                          |
  |── RECONNECT ────────────>|
  |  (auth token,            |
  |   resume_token="abc...") |
  |                          |── Verify resume token
  |                          |── Check session still valid
  |                          |── Queue missed messages
  |<── RECONNECTED ──────────|
  |    resume_token="xyz..." |
  |    missed=[...]          |
```

### Resume Token Format

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeToken {
    /// Unique token identifier (UUIDv4).
    pub token_id: Uuid,
    /// Unique session ID (UUIDv4).
    pub session_id: Uuid,
    /// Issuance time in ms since epoch.
    pub issued_at_ms: u64,
    /// Expiry time in ms since epoch.
    pub expires_at_ms: u64,
    /// Last inbound sequence number at connection time.
    pub last_inbound_seq: u64,
    /// Last outbound sequence number at connection time.
    pub last_outbound_seq: u64,
    /// Server signature over the token bytes.
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct ResumeState {
    pub token: Option<ResumeToken>,
    pub last_inbound_seq: u64,
    pub last_outbound_seq: u64,
    pub resume_attempts: u32,
}
```

Helpers: `is_expired()`, `ttl_ms()`, and the `ResumeState` methods
(`record_sequence`, `set_token`, `clear_token`, `has_valid_token`,
`increment_attempt`, `reset_attempts`) live in
`musterbox_event_plane::resume`.

### Client-Side Behavior

1. **On successful CONNECT**: Store the `ResumeToken` in memory.
2. **On disconnect**: Retain the resume token. Do not clear it.
3. **On RECONNECT**: Present the stored resume token alongside the auth token.
4. **On successful RECONNECT**: Replace the old resume token with the new one.
5. **On RECONNECT rejection**: Fall back to a full CONNECT. Clear the resume
   token. The server responds with all missed messages since the last
   acknowledged sequence.
6. **Token expiry**: If `expires_at_ms` is in the past, treat the token as
   invalid and fall back to CONNECT.

### Server-Side Behavior

1. **On CONNECT**: Create a session, generate a resume token, sign it, send it.
2. **On RECONNECT**: Verify the token signature. Check session expiry. If
   valid, replay messages queued since the session's sequence point.
3. **Session retention**: The server retains session state for a configurable
   window (default: 5 minutes after disconnect). After that, the resume token
   is rejected and the client must CONNECT.

### Fallback Strategy

If RECONNECT fails for any reason (invalid token, expired session, server
reset), the client falls back to a full CONNECT with a `since_sequence`
parameter:

```json
{
  "command": "CONNECT",
  "auth_token": "...",
  "since_sequence": 42
}
```

The server then replays all messages from sequence 43 onward, subject to its
retention policy. If sequence 42 has been compacted, the server responds with
a full snapshot or the earliest available sequence.

## Consequences

### Positive

- **Bandwidth efficient**: Resumption sends minimal data (a signed token)
  rather than re-establishing full subscription state.
- **Server compaction friendly**: The since_sequence fallback handles log
  compaction gracefully.
- **Stateless (server-side) friendly**: The resume token is self-contained
  (signed). The server can verify it without per-session storage.
- **No duplicate delivery**: The server knows exactly what the client has
  received (up to the sequence in the resume token).
- **Cryptographically bound**: The signature prevents token forgery. The
  client cannot manipulate the sequence number or session scope.

### Negative

- **Token signing overhead**: The server must sign each resume token. Ed25519
  signing is fast (~100 microseconds) but is an additional operation per
  connection.
- **Token management complexity**: The client must track token lifecycle
  (valid, expired, rejected) and handle each case.
- **Clock skew sensitivity**: Token expiry depends on server-client clock
  alignment. Mitigation: tokens include a grace period (30 seconds) beyond
  expiry.
- **State retention on server**: Sessions must be retained for the resume
  window. Memory-bound servers may need to limit concurrent sessions.

### Risks

- **Stale token replay**: An attacker who captures a resume token could
  reconnect before it expires. Mitigation: tokens are scoped to the
  authenticated device, and the server validates the auth token alongside
  the resume token.
- **Token size growth**: If `SessionScope` grows large (many channels), the
  token payload could become unwieldy. Mitigation: scope references a server-
  side registry; the token stores only a scope ID.
