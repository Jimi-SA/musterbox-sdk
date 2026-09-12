# ADR-082: Production Authentication

**Status:** Accepted
**Date:** 2026-08-02
**Deciders:** SDK Architecture Team, Backend Auth Team, FFI Engineering, Cross-Engine Runtime Engineering
**Tags:** auth, session, backend, ffi, boundary, refresh, logout

## Context

Prompt 22C completes the replacement of all placeholder and simulated
authentication with the real MusterBox backend flow. Before 22C the SDK could
fabricate a session (`"session-1"`), the CLI could mint `mock_token_<hash>`, and
the FFI accepted a bare token string. None of these touched the backend, so no
real identity existed in any integration.

The backend (NestJS, global prefix `api/v1`) is the authority for identity:
`POST /api/v1/user/login` (LoginDto + `user-agent`/`x-device-id` headers) returns
`{accessToken, refreshToken, expiresIn, user, requiresOTP}` in camelCase;
`POST /api/v1/auth/validate` (refresh token, `x-refresh-token` header) rotates
the token pair; `POST /api/v1/user/s/logout` (guarded, body `{device_id}`,
`Authorization: Bearer <access>`) revokes the session.

## Decision

The SDK is the **sole authentication client** and owns the complete
session/token lifecycle: login, token storage, refresh, expiry detection,
logout, and the events that announce state changes. The FFI boundary only
marshals credentials in and a session id out; engine adapters are
presentation-only; the backend remains the identity owner.

### Session/token lifecycle (owned by the SDK)

1. `MusterBoxSdk::authenticate(identifier, password)` calls the backend login
   endpoint with the exact `LoginDto` wire names (`oneClick`, `device_id`,
   `device_name`, `device_os`, `location`), plus the `user-agent` and
   `x-device-id` headers the backend requires.
2. On success the SDK stores the returned credentials in the session store and
   derives the session id from the backend response; it emits
   `session-authenticated`.
3. `refresh_session` skips the network when the access token is still fresh,
   otherwise calls `auth/validate` and rotates the pair; success emits
   `session-refreshed`, expiry of the refresh token emits `session-expired`.
4. `logout` revokes on the backend (best-effort) then clears local state; it
   emits `session-logged-out`.

### Backend as identity owner, SDK as client

- The SDK never fabricates tokens or session ids. Every id returned across any
  boundary is read from SDK-owned state that was populated by the backend.
- JWT claims (`jwt.rs`) are decoded **unverified** — the backend is the identity
  owner; the SDK only reads expiry metadata (`exp`, `iat`, `nbf`) to drive
  refresh decisions.
- `AuthConfig` (new in `musterbox-config`) carries the auth base URL override,
  device identity, `one_click`, and a clock-skew grace; `MBX-CONFIG-019` rejects
  non-`http(s)://` auth URLs at validation time.

### Boundary rules

- **FFI:** `musterbox_authenticate(handle, auth_json, auth_json_len,
  out_session_id)` takes `{"identifier","password"}` and returns the SDK session
  id. Tokens never cross the ABI. ABI version is **1.1.0** (`0x00010100`).
- **Adapters (Unity/Godot):** expose `authenticate(identifier, password)`; they
  hold no auth state and never call backend endpoints directly.
- **CLI:** `musterbox session authenticate` and `musterbox login` now exchange
  credentials with the real backend through the SDK; the `mock_token_<hash>`
  fabrication is removed.
- **Tests:** `musterbox-testkit` provides `MockAuthenticator`
  (offline, via `initialize_with_authenticator`) so contract and verification
  tests exercise the real SDK flow without a live backend. The EventPlane
  `authenticate()` is honest: it builds the handshake message and never
  fabricates a CONNECTED transition.

## Consequences

- Real identity flows end-to-end: host → FFI/CLI → SDK → backend → session.
- No token can leak at a boundary by construction — the FFI/adapters cannot see
  them.
- Refresh and expiry are deterministic and centrally owned, so every integration
  (Unity, Godot, CLI, reference-game) gets identical behavior.
- Backend endpoints become a required dependency for auth; offline testing uses
  `MockAuthenticator`, and live-stack e2e remains blocked while the backend is
  down (documented constraint).
- The EventPlane can no longer pretend a handshake succeeded; callers must drive
  the state transition on a backend ack.

## Related

- ADR-081: SDK Architecture Boundaries (Layer 1 owns authentication/session state)
- ADR-048: C ABI Boundary (auth FFI contract, ABI 1.1.0)
- ADR-003: Backend Authoritative
- `reports/PROMPT_22C_AUTHENTICATION_REPORT.md`
