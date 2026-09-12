# PROMPT 22C — Production Authentication Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** replace all placeholder/simulated authentication with the real
MusterBox backend flow. The SDK is the sole auth client (owns session/token
lifecycle, refresh, logout, events); the FFI boundary marshals credentials only;
Unity/Godot are presentation-only; the backend remains identity owner.
**Verdict:** **PASS** (with 4 documented environmental e2e residuals — live
stack down).

---

## 1. Backend Contract (verified against source, not invented)

Verified in `Musterbox_Server/backend` (NestJS, global prefix `api/v1`):

| Endpoint | Request | Response (camelCase) |
|---|---|---|
| `POST user/login` | LoginDto `{identifier, password, account_type?, oneClick?, device_id?, device_name?, device_os?, location?}` + `user-agent`/`x-device-id` headers | `{accessToken, refreshToken, expiresIn, user, requiresOTP}` |
| `POST auth/validate` | refresh token in `x-refresh-token` header | `{accessToken, refreshToken, expiresIn}` |
| `POST user/s/logout` | `@UseGuards(AuthGuard)`; body `{device_id}`; `Authorization: Bearer <access>` | revokes session |

`expiresIn` derives from Keycloak. No endpoints were invented.

## 2. SDK Session/Token Lifecycle (owns everything)

- `MusterBoxSdk::initialize(ValidatedConfig)` → `build_authenticator(cfg)`:
  auth base = `cfg.auth.base_url_override` else `control_plane_base_url/api/v1`
  (`AUTH_API_PREFIX`); `DefaultEndpointResolver::with_base_url`;
  `ControlPlaneClient`; `BackendAuthClient::new(...).with_defaults(AuthDefaults
  {device_id, device_name, device_os, location, one_click})`.
- `authenticate(identifier, password)`: real login, backend credentials stored
  via `store_credentials`, session_id from backend; emits `session-authenticated`.
- `refresh_session`: skips when fresh, else `auth/validate` (rotates pair);
  `session-refreshed` / `session-expired`.
- `logout`: best-effort backend revoke then local clear; `session-logged-out`.
- `session_status()` reads the real session store. `session.rs:53`
  `store_credentials(&SessionCredentials)` revalidates game_id scope.
- `musterbox-session` `jwt.rs` decodes claims **unverified** (backend is identity
  owner); only `exp`/`iat`/`nbf` drive refresh decisions.
- Config: `AuthConfig` (auth base URL override, device metadata, `one_click`,
  `clock_skew_grace_ms`); `MBX-CONFIG-019` (`InvalidAuthBaseUrl`) requires
  `http(s)://`.

## 3. Boundary Ownership (ADR-081 reinforced)

| Layer | Auth responsibilities |
|---|---|
| SDK core | all auth/session/token logic — refresh, expiry, logout, events |
| FFI (`musterbox_authenticate`) | `(handle, auth_json, auth_json_len, out_session_id)` — credentials JSON `{"identifier","password"}` in, session id out. Tokens never cross the ABI |
| Adapters | `authenticate(identifier, password)` (Godot `sdk.rs`; Unity `AuthPayload`); no auth state, no backend calls |
| CLI | `musterbox session authenticate` and `musterbox login` exchange credentials through the SDK; `mock_token_<hash>` removed |
| Backend | identity owner |

## 4. Honest EventPlane

`EventPlane::build_auth_message()` returns `AuthenticationRejected` when no
token, `MalformedMessage` on serialization failure; `authenticate()` returns the
handshake message and does **not** fabricate a CONNECTED transition — the caller
transmits and calls `mark_connected()` on backend ack. Tests assert state stays
`Authenticating`.

## 5. Offline Test Path

`musterbox-testkit` gained `MockAuthenticator` (`require_otp`, `fail_login`,
`fail_refresh`, `fail_logout`, token lifetimes, `revoked` log) and
`fixed_session_credentials`. `initialize_with_authenticator` (SDK, `#[doc(hidden)]`)
lets contract tests (`contract_tests.rs`) and `examples/reference-game` run the
full SDK flow without a live stack.

## 6. FFI / ABI

- `musterbox_authenticate` rewritten: parses `{"identifier","password"}`,
  `MBX_FFI_INVALID_ARGUMENT` on bad/missing fields, session id out.
- ABI bumped to **1.1.0** (`0x00010100`): `ABI_VERSION_*` in both
  `musterbox-ffi` and `musterbox-sdk` (single source parity restored), Unity
  `MusterBoxAbi.Version`, `compatibility-manifest.json` `ffi_abi_version`.
- Certification scenarios `PLAT-003`/`INST-005` updated to expect 1.1.0.

## 7. CLI

- `musterbox session authenticate --identifier --password`: real backend login
  through the SDK (prints session id, OTP flag, access lifetime).
- `musterbox session logout`: real revoke + local clear through the SDK.
- `musterbox login`: real backend login; stores session id (not a mock hash).

## 8. Verification

- `cargo fmt --all --check` — PASS
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — PASS
  (fixed: `manual_string_new`, `assigning_clones`, `option_if_let_else`,
  `needless_pass_by_value`, `useless_format`, `unused_async`,
  `struct_excessive_bools`, `manual_let_else`; hardened macOS non-blocking-accept
  race in testkit servers by restoring blocking on accepted sockets)
- `cargo test --workspace --all-features --no-fail-fast` — **855 passed**;
  only 4 environmental failures, all `Connection refused` to the live backend at
  `http://localhost:4100` (documented, pre-existing):
  - `keycloak_verify.rs::registration_is_verifiable_via_keycloak`
  - `tournament.rs::tournament_create_and_register`
  - `wallet_lifecycle.rs::wallet_lifecycle_full`
  - `withdrawal.rs::withdrawal_lifecycle_full`
- Per-crate (all-features): ffi 40 (30 unit + 10 abi_contract), sdk 16,
  session 31, transport 42 (34 unit + 8 integration), config 53 (43 unit + 10
  integration), event-plane 37, testkit 118, runtime 81.
- `scripts/check-abi-symbols.sh target/debug/libmusterbox_ffi.dylib` — 18/18 PASS.

## 9. Constraints Honored

- Backend is source of truth; no invented APIs (contract verified from source).
- Unity editor unavailable → compile-level deliverables only.
- Backend/Keycloak e2e blocked while live stack is down (unchanged).
- Edition 2024 / rust 1.85; clippy pedantic+nursery `-D warnings` gate.

---

## Files Changed

**Config:** `crates/musterbox-config` — `AuthConfig`, `MBX-CONFIG-019`.
**Transport:** `crates/musterbox-transport` — `EndpointResolver::control_plane_base_url`,
`DefaultEndpointResolver::with_base_url`, `ControlPlaneClient::post_raw_json` +
`run_with_retry`.
**Session:** `crates/musterbox-session` — `jwt.rs` (new), `auth.rs`
(`LoginRequest`/`LoginResponse`/`RefreshResponse`/`AuthSuccess`/`Authenticator`/
`BackendAuthClient`/`BackendTokenRefresher`, `DEFAULT_REFRESH_TOKEN_LIFETIME_MS`),
`credentials.rs` refactor, `session.rs` `store_credentials` + `threshold_pct`.
**Runtime:** `crates/musterbox-runtime` — `emit_sdk_event` on `RuntimeHandle`,
private emit helpers on `RuntimeInner`.
**SDK:** `crates/musterbox-sdk/src/handle.rs` — full auth flow, `build_authenticator`,
`initialize_with_authenticator`; `lib.rs` ABI 1.1.0.
**FFI:** `crates/musterbox-ffi/src/lib.rs` — 4-arg `musterbox_authenticate`, ABI
1.1.0; `tests/abi_contract.rs` updated.
**EventPlane:** `crates/musterbox-event-plane/src/websocket.rs` — honest
`build_auth_message`/`authenticate`.
**Testkit:** `mock_authenticator.rs` (new), `contract_tests.rs`
(`initialize_offline`), `fake_server.rs`/`headless_server.rs` (non-blocking-accept
hardening).
**CLI:** `session_commands.rs` (real auth/logout), `init_commands.rs` (real
`login`, mock removed).
**Adapters:** Godot `rust/sdk.rs` + `musterbox.gd` + demo `main.gd`;
Unity `NativeBindings.cs`, `MusterBoxClient.cs`, `MusterBoxSdk.cs`,
`NativeTypes.cs` (`0x00010100`), `AbiContractTests.cs`, `DiagnosticsWindow.cs`.
**Examples:** `reference-game/src/main.rs` (`m2_auth` uses `MockAuthenticator`).
**Verification:** `verification/tests/edge_ffi.rs` (loopback auth config,
real-failure asserts).
**Certification:** `scenarios/platform.rs`, `scenarios/installation.rs`,
`lib.rs` (ABI 1.1.0 expectations).
**Docs:** `docs/decisions/ADR-082-production-authentication.md` (new),
`docs/integration/C_API_REFERENCE.md`, `docs/unity/ABI_GUIDE.md`,
`docs/adrs/ADR-048-C-ABI-BOUNDARY.md`, `dist/compatibility-manifest.json`,
`reports/PROMPT_22A_*` + `PROMPT_22B_*` addenda.

---

## Terminal Completion Summary

```text
PROMPT 22C — PRODUCTION AUTHENTICATION

Backend contract verified : Yes (NestJS source; login/validate/logout)
SDK auth client           : BackendAuthClient (login, refresh, logout, expiry)
Session id source         : backend response (no fabrication anywhere)
FFI boundary              : credentials JSON in, session id out; ABI 1.1.0
EventPlane authenticate   : honest handshake; no fake CONNECTED
CLI login/authenticate    : real backend exchange; mock_token_ removed
Offline test path         : MockAuthenticator + initialize_with_authenticator
Adapters                  : authenticate(identifier, password) only
Config                    : AuthConfig + MBX-CONFIG-019
Docs/ADRs                 : ADR-082 written; ABI_GUIDE, C_API_REFERENCE, ADR-048 updated
Workspace fmt             : PASS
Workspace clippy          : PASS (-D warnings, pedantic+nursery)
Workspace tests           : 855 passed; 4 e2e failures = live backend :4100 down (env)
ABI symbol gate           : 18/18 PASS

Prompt 22C Verdict:

PASS
```
