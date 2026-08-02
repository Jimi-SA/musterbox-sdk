# WebSocket Error Codes

All WebSocket event-plane errors use the `MBX-WS-NNN` prefix.

| Code | Name | Description | Retryable |
|------|------|-------------|-----------|
| 001 | ConnectionFailed | WebSocket connection refused or DNS failure | Yes |
| 002 | TlsUpgradeFailed | TLS upgrade during WebSocket handshake failed | Yes |
| 003 | HandshakeTimeout | WebSocket handshake timed out | Yes |
| 004 | InvalidUpgradeResponse | Server returned non-101 status during upgrade | No |
| 005 | ProtocolNegotiationFailed | Subprotocol version mismatch | No |
| 006 | HeartbeatTimeout | No heartbeat acknowledgment received | Yes |
| 007 | FrameDecodeError | Received malformed WebSocket frame | No |
| 008 | MessageSerializeFailed | Outbound message serialization failed | No |
| 009 | MessageDeserializeFailed | Inbound message deserialization failed | No |
| 010 | MaxMessageSizeExceeded | Message exceeds configured size limit | No |
| 011 | ChannelSubscribeFailed | Failed to subscribe to event channel | No |
| 012 | ChannelUnsubscribeFailed | Failed to unsubscribe from event channel | No |
| 013 | ReconnectExhausted | All reconnection attempts exhausted | No |
| 014 | SessionExpired | Session token expired during connection | No |
| 015 | InvalidSessionToken | Session token rejected by server | No |
| 016 | RateLimited | Server enforced rate limit on outgoing messages | Yes (with backoff) |
| 017 | InternalServerError | Server closed connection with internal error | Yes |

## Retryability

Each error has an associated `Retryability`:

- **SafeToRetry**: The operation can be retried with exponential backoff.
- **DoNotRetry**: The error is terminal; do not retry.

## Remediation

| Code | Recommended Action |
|------|-------------------|
| 001 | Check network connectivity and WebSocket endpoint URL |
| 002 | Verify TLS configuration and certificate chain |
| 003 | Increase handshake timeout or reduce network latency |
| 004 | Ensure server supports WebSocket upgrades |
| 005 | Update SDK version to match server protocol version |
| 006 | Increase heartbeat interval or check network stability |
| 007 | Verify frame construction; this may indicate a client bug |
| 008 | Check message payload format and size |
| 009 | Verify server message format matches expected schema |
| 010 | Reduce message payload size or increase limit |
| 011 | Verify channel name format and permissions |
| 012 | Verify channel name format |
| 013 | Check server availability and increase max reconnect attempts |
| 014 | Re-authenticate and obtain a new session token |
| 015 | Verify session token is valid and not expired |
| 016 | Reduce message rate or implement client-side backoff |
| 017 | Check server status and retry later |
