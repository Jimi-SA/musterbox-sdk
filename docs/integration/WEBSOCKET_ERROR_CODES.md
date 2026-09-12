# WebSocket Event-Plane Error Codes

All event-plane (WebSocket) errors use the `MBX-WS-NNN` prefix. The canonical
source is `WsErrorCode` in `crates/musterbox-event-plane/src/error.rs`.

| Code | Name | Description |
|------|------|-------------|
| MBX-WS-001 | `InvalidStateTransition` | Invalid state transition |
| MBX-WS-002 | `ConnectionFailed` | Connection failed |
| MBX-WS-003 | `TlsHandshakeFailed` | TLS handshake failed |
| MBX-WS-004 | `AuthenticationRejected` | Authentication rejected |
| MBX-WS-005 | `AuthenticationTimeout` | Authentication timed out |
| MBX-WS-006 | `HeartbeatTimeout` | Heartbeat timeout |
| MBX-WS-007 | `ResumeTokenInvalid` | Resume token is invalid |
| MBX-WS-008 | `ResumeRejected` | Resume request was rejected |
| MBX-WS-009 | `ResumeTimeout` | Resume request timed out |
| MBX-WS-010 | `MessageTooLarge` | Message exceeds maximum size |
| MBX-WS-011 | `MalformedMessage` | Malformed message received |
| MBX-WS-012 | `SequenceGapUnresolved` | Sequence gap could not be resolved |
| MBX-WS-013 | `ProtocolVersionIncompatible` | Protocol version incompatible |
| MBX-WS-014 | `ShutdownTimeout` | Shutdown timed out |
| MBX-WS-015 | `SendQueueFull` | Send queue is full |
| MBX-WS-016 | `ConnectionClosedByPeer` | Connection closed by peer |
| MBX-WS-017 | `CancellationRequested` | Operation was cancelled |

`WsError` carries a `code` (this enum) and a `message`. Display format is
`MBX-WS-NNN: <message>`.

## Mapping from tungstenite

`WsError` implements `From<tokio_tungstenite::tungstenite::Error>`:

- `ConnectionClosed` / `AlreadyClosed` → `MBX-WS-016`
- I/O timeout → `MBX-WS-006`; other I/O → `MBX-WS-002`
- TLS errors → `MBX-WS-003`
- Protocol/UTF-8 errors → `MBX-WS-011`
- Capacity errors → `MBX-WS-010`
- everything else → `MBX-WS-002`

## Handling

Match on `WsErrorCode` by code string. Connection, TLS, heartbeat, and
resume-timeout codes indicate transient network state suitable for the
reconnect/resume path; `ProtocolVersionIncompatible`,
`AuthenticationRejected`, and `SequenceGapUnresolved` require a new session or
an SDK/backend version alignment.
