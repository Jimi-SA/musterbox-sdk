# Session Security Guide

## Overview

Authentication and session state live in the `musterbox-session` crate and are
surfaced through the SDK (`MusterBoxSdk::authenticate`, `logout`,
`refresh_session`, `session_status`). The design principles:

- The SDK never holds permanent secrets; tokens are short-lived and
  backend-issued (see ADR-043, ADR-007).
- Tokens are stored in a pluggable `CredentialStore`, never logged, and
  redacted in all diagnostics (ADR-045, ADR-046).
- The SDK is the sole owner of session state; consumers read
  `SessionStatus` rather than fabricating their own session identity.
- The **web facade** exposes a single deliberate escape hatch:
  `MusterBox.getAccessToken()` (and the `get_access_token` wasm export). It
  releases the page's own short-lived bearer token so host applications can
  call authenticated platform endpoints (e.g. the Game SDK Match surfaces).
  Like any bearer credential it must only be sent to trusted platform
  endpoints over TLS, never logged or served into third-party bundles, and it
  expires; callers should refresh through the SDK rather than caching it.
- The **web facade** also exposes two generic, game-agnostic platform calls paid
  for by that bearer token: `MusterBox.openSession()` (open a platform Game
  session, returns generic Match context) and `MusterBox.submitResult()`
  (submit a participant-validated result claim, generic
  `PLAYER_A_WIN | PLAYER_B_WIN | DRAW`). They authenticate with the
  browser-safe, **public** `gameKey` (`x-game-key` HTTP header) plus the SDK's
  short-lived bearer token. `gameKey` is public by design (like a public API
  key) and must never be treated as a secret; the session token must. See the
  Game SDK Integration Guide.

## High-Level SDK API

```rust
use musterbox_sdk::{MusterBoxSdk, ShutdownMode};

// Authenticate with backend-issued credentials.
let auth = sdk.authenticate(identifier, password)?;
// auth.credentials, auth.requires_otp, auth.user, auth.message

// Current session state.
let status: SessionStatus = sdk.session_status();
// status.authenticated, status.has_valid_token, status.game_id, status.session_id

// Refresh the access token before it expires.
let refreshed: bool = sdk.refresh_session()?;

// Log out and clear stored credentials.
sdk.logout()?;
```

Async equivalents `authenticate_async`, `logout_async`, and
`refresh_session_async` are available for non-blocking hosts.

## The `musterbox-session` Crate

```rust
use musterbox_session::{
    SessionManager, SessionCredentials, CredentialStore,
    InMemoryCredentialStore, EphemeralCredentialStore,
    TokenRefresher, RefreshCoordinator, RedactedToken,
    SessionError, SessionErrorCode,
};
```

### `SessionManager`

```rust
pub struct SessionManager { /* opaque */ }

impl SessionManager {
    pub fn new(store: Arc<dyn CredentialStore>, game_id: String, threshold_pct: u8) -> Self;
    pub fn authenticate(&self, identifier: &str, password: &str) -> Result<SessionCredentials, SessionError>;
    pub fn credentials(&self) -> Result<Option<SessionCredentials>, SessionError>;
    pub fn store_credentials(&self, credentials: &SessionCredentials) -> Result<(), SessionError>;
    pub fn access_token(&self) -> Result<Option<String>, SessionError>;
    pub fn has_valid_access_token(&self) -> bool;
    pub fn should_refresh(&self) -> Result<bool, SessionError>;
    pub fn refresh(&self, refresher: &dyn TokenRefresher) -> Result<RefreshResult, SessionError>;
    pub fn logout(&self) -> Result<(), SessionError>;
    pub fn handle_revocation(&self) -> Result<(), SessionError>;
    pub fn store_debug_info(&self) -> String;
}
```

- `threshold_pct` is the token-TTL percentage at which the access token is
  considered due for refresh (e.g. `80` refreshes when 80% of the TTL has
  elapsed).
- `SessionManager` implements `SessionProvider` from `musterbox-event-plane`,
  so a session-backed WebSocket plane always presents current tokens.

### Credentials and Storage

```rust
pub trait CredentialStore: Send + Sync {
    fn store(&self, credentials: &SessionCredentials) -> Result<(), SessionError>;
    fn load(&self) -> Result<Option<SessionCredentials>, SessionError>;
    fn clear(&self) -> Result<(), SessionError>;
}
```

Two in-memory implementations ship: `InMemoryCredentialStore` and
`EphemeralCredentialStore`. Platform secure storage hooks plug in behind this
trait.

`SessionCredentials` carries `access_token`, `refresh_token`, optional
`resume_token`, `game_id`, `session_id`, and both token expiries, with helpers
`access_token_expired()`, `refresh_token_expired()`, and
`access_token_ttl_ms()`.

### Token Refresh

```rust
pub trait TokenRefresher: Send + Sync {
    fn refresh_token(
        &self,
        refresh_token: &str,
        game_id: &str,
    ) -> Result<SessionCredentials, SessionError>;
}
```

`SessionManager::refresh` calls a `TokenRefresher` (the backend refresh
endpoint) and swaps in the new credentials. `RefreshCoordinator` prevents
concurrent refreshes and coordinates refresh-during-request backoff.

### Redaction

Tokens are never printed or serialized. `RedactedToken` and `redact_token`
produce safe previews (e.g. `mstok_••••abcd`) for logs and diagnostic bundles.

## Error Codes

See `SESSION_ERROR_CODES.md` for the full `SessionErrorCode` list. Notable
codes: `MBX-SESSION-001` authentication failed, `-002` token expired,
`-003` refresh failed, `-006` refresh failed (transient), `-007` session
revoked, `-008` credential store failure.

## Related Documents

- `docs/integration/SESSION_ERROR_CODES.md`
- `docs/integration/WEBSOCKET_API_GUIDE.md` — `SessionProvider` usage
- `docs/security/` — token, redaction, and credential-storage policies
- ADR-043 (short-lived credentials), ADR-044 (refresh coordination),
  ADR-045 (credential storage delegation), ADR-046 (redaction policy),
  ADR-082 (production authentication)
