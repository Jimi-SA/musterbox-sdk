# Session Error Codes

All session errors use the `MBX-SESSION-NNN` prefix.

| Code | Name | Description | Retryable |
|------|------|-------------|-----------|
| 001 | AuthenticationFailed | Authentication credentials rejected | No |
| 002 | SessionCreationFailed | Failed to create new session | No |
| 003 | SessionNotFound | Session ID does not exist on server | No |
| 004 | SessionExpired | Session has expired and cannot be used | No |
| 005 | TokenRefreshFailed | Failed to refresh session token | Yes |
| 006 | TokenRefreshExhausted | All token refresh attempts exhausted | No |
| 007 | TokenRevoked | Session token has been revoked | No |
| 008 | BindingFailed | Failed to bind session to connection | No |
| 009 | BindingVerificationFailed | Session binding verification failed | No |
| 010 | MaxSessionsExceeded | Maximum concurrent sessions reached | No |
| 011 | SessionLimitExceeded | Rate limit for session creation exceeded | Yes (with backoff) |
| 012 | ConfigurationError | Session configuration is invalid | No |

## Retryability

Each error has an associated `Retryability`:

- **SafeToRetry**: The operation can be retried with exponential backoff.
- **DoNotRetry**: The error is terminal; do not retry.

## Remediation

| Code | Recommended Action |
|------|-------------------|
| 001 | Verify authentication credentials and permissions |
| 002 | Check server availability and authentication status |
| 003 | Verify session ID and ensure session was not already destroyed |
| 004 | Re-authenticate to obtain a new session |
| 005 | Check network connectivity and authentication status |
| 006 | Increase refresh window or check server availability |
| 007 | Obtain a new session; previous credentials may be compromised |
| 008 | Check WebSocket connection state and retry binding |
| 009 | Re-authenticate; session may be compromised |
| 010 | Close unused sessions before creating new ones |
| 011 | Reduce session creation rate or increase limits |
| 012 | Review session configuration parameters |
