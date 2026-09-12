# Session Error Codes

All session errors use the `MBX-SESSION-NNN` prefix. The canonical source is
`SessionErrorCode` in `crates/musterbox-session/src/error.rs`.

| Code | Name | Description |
|------|------|-------------|
| MBX-SESSION-001 | `AuthenticationFailed` | Authentication failed |
| MBX-SESSION-002 | `TokenExpired` | Token has expired |
| MBX-SESSION-003 | `RefreshFailed` | Token refresh failed |
| MBX-SESSION-004 | `RefreshInProgress` | Refresh already in progress |
| MBX-SESSION-005 | `CredentialsNotFound` | No stored credentials found |
| MBX-SESSION-006 | `RefreshFailedTransient` | Transient refresh failure |
| MBX-SESSION-007 | `SessionRevoked` | Session has been revoked |
| MBX-SESSION-008 | `CredentialStoreFailed` | Credential store operation failed |
| MBX-SESSION-009 | `InvalidCredentialFormat` | Invalid credential format |
| MBX-SESSION-010 | `ConcurrentAuthentication` | Concurrent authentication attempt |
| MBX-SESSION-011 | `LogoutFailed` | Logout operation failed |
| MBX-SESSION-012 | `ScopeMismatch` | Credential scope mismatch |

`SessionError` carries a `code` (this enum), a `message`, and an optional
`source` string (attached via `SessionError::with_source`). Display format is
`MBX-SESSION-NNN: <message>`.

## Scope

These are the session-management namespace (`musterbox-session`
`SessionManager`, `RefreshCoordinator`). When a session error surfaces through
the SDK handle, it is wrapped in `SdkError::SessionError` and reaches the FFI
boundary with the session error code's numeric group (see the C ABI reference).

## Handling

Match on `SessionErrorCode` by code string. `RefreshInProgress` and
`RefreshFailedTransient` are expected during concurrent/token churn and can be
retried; `AuthenticationFailed`, `SessionRevoked`, and `ScopeMismatch` require
re-authentication.
