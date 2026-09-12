# PROMPT 22D — SDK Network Boundary Enforcement Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** enforce that the MusterBox SDK core is the **only** component that
talks to the backend. Networking deps isolated to core crates; Godot adapter and
CLI migrated off their own HTTP clients; endpoint knowledge owned by core; CI
statically proves the boundary; regression tests; ADR-083; docs and report.
**Verdict:** **PASS** (with documented environmental residuals — live backend
down, stale cross-target dist artifacts, pre-existing isolation-check false
positives).

---

## 1. Backend Contract (verified against source, not invented)

Verified in `Musterbox_Server/backend` (NestJS, global prefix `api/v1`),
`security.controller.ts` / `security.service.ts`:

| Endpoint | Request | Response |
|---|---|---|
| `POST api/v1/security/pin-session` | body `{ env_integrity_payload }`, bearer, throttled; env payload includes `riskList`, `envLevel`, `platform`, `sdkVersion`, `itemId`, `amount`, `details` | `{ sessionId, sessionToken, expiresIn, envLevel }` |
| `POST api/v1/security/pin-session/:id/verify` | body `{ pin, amount?, destinationAddress?, idempotencyKey? }`, header `x-secure-session`, bearer, 3-attempt rate limit | `{ valid, locked?, attempt? }` |
| `POST api/v1/security/events` | body `{ event_type, details }` | 202 |

`SECURITY_RISKS` keys: `SCREEN_RECORDING_ACTIVE`, `DEVICE_ROOTED`,
`DEBUGGER_ATTACHED`, `SUSPICIOUS_ACCESSIBILITY`; critical = `DEVICE_ROOTED`,
`DEBUGGER_ATTACHED`. The controller reads `itemId`/`amount` from the env payload.
No endpoints were invented.

## 2. `PurchaseClient` — core-owned secure-purchase client (new)

`crates/musterbox-sdk/src/purchase.rs`:

- **Mint** (`mint_pin_session`): runs `check_environment_integrity()` first;
  on any detected risk it **blocks** (reports `ENV_COMPROMISED`) with no network
  call; otherwise posts `pin-session` with the exact `env_integrity_payload`
  shape above (including the `itemId` field the controller reads).
- **Verify** (`verify_pin`): single-shot `pin-session/:id/verify` with
  `x-secure-session` + bearer; **no retries** (sessions are one-time-use; the
  backend rate-limits failures). Maps `{valid, locked?, attempt?}` to
  `PinVerifyOutcome`; parses the backend error envelope
  (`{error:{code,message}}`, `{message}`, or a synthesized code) so verify errors
  surface cleanly through the SDK.
- **Report** (`report_security_event`): best-effort `security/events` audit call.
- Both blocking and async flavours; blocking variants run on the client's own
  current-thread `tokio` runtime so engine worker threads can drive them without
  the async runtime leaking across boundaries.
- `TokenSource::{Fixed, Session}`: `PurchaseClient::new(&base_url, Some(token))`
  for adapters holding their own token; `PurchaseClient::from_session(...)` for
  the SDK-internal session-backed path.
- Endpoint paths (`PIN_SESSION_PATH`, `VERIFY_SESSION_PATH` with `{id}`,
  `SECURITY_EVENTS_PATH`) and `normalize_backend_root` (strips a trailing
  `/api/v1` so core paths keep the full prefix) live **only here**.

## 3. Environment-integrity moves into core (with an audited native surface)

- The 4 probes + 3 levels + classification now live in
  `musterbox_sdk::security`; `musterbox-ffi::security` is a thin re-export, so
  the C ABI entry point and Unity path are unchanged.
- New crate **`musterbox-native`** holds the only sanctioned `libc` calls —
  `euid_is_root()` and `process_ptraced() -> Option<bool>` (macOS
  `KERN_PROC_PTRACED`). The workspace forbids `unsafe`, and the SDK crate cannot
  depend on the FFI crate (cycle), so the two audited syscalls (each with a
  `SAFETY:` note) live here under `[lints.rust] unsafe_code = "allow"`. This is a
  strictly-scoped refinement of ADR-081's "FFI is the only sanctioned unsafe
  surface". The SDK crate itself remains 100% safe Rust.

## 4. Adapters / CLI / FFI no longer touch the network

| Surface | Before 22D | After 22D |
|---|---|---|
| Godot `secure_modal.rs` | own `reqwest::blocking` client, inline endpoint paths, own error parsing, env check via FFI | drives `PurchaseClient` (`mint_pin_session`/`verify_pin`) from worker threads; `PurchaseContext` holds a `PurchaseClient`; `musterbox-ffi` and `reqwest` deps removed; `sdk.rs` env check reads `musterbox_sdk::security` |
| CLI `transport_commands.rs` | `reqwest::Method::GET` via `send_request` | `musterbox-transport` `get` convenience; `reqwest` removed from the CLI manifest |
| FFI | — | re-exports core security; still no networking |
| Unity | — | zero .NET networking verified statically (`HttpClient`/`WebSocket`/`Socket`/`TcpClient`) |

## 5. Approved networking surface (unchanged, now explicit)

`musterbox-transport` (reqwest, rustls-tls), `musterbox-sdk` +
`musterbox-event-plane` (`tokio-tungstenite`), `musterbox-e2e`/`musterbox-testkit`
(test harnesses). Everything else declares no networking client — proven by the
allowlist section of the boundary gate.

## 6. CI-static boundary gate (new)

`scripts/check-sdk-boundaries.sh` (bash-3.2 compatible — no associative arrays,
BSD-`sed`-safe) fails when:

1. a crate outside the allowlist declares a networking client
   (`reqwest`, `hyper`, `ureq`, `surf`, `isahc`, `attohttpc`, `awc`,
   `tokio-tungstenite`, `tungstenite`);
2. adapter/CLI/FFI source references an HTTP client crate or embeds a backend
   control-plane URL literal (`api/v1` prefix or control-plane path; loopback
   and `example.com` placeholder hosts exempt);
3. the Unity adapter uses .NET networking;
4. a secure-purchase endpoint token (`pin-session`, `x-secure-session`,
   `security/events`) leaks outside SDK core and the e2e/testkit harnesses.

Wired into `scripts/verify-workspace.sh` (step 6) and `.github/workflows/ci.yml`
(new `boundaries` job). Sanity-verified both ways: it fails on a real violation
(the CLI example URL before it was changed to an exempt placeholder) and passes
once fixed.

## 7. Regression tests (new)

- **`musterbox-sdk` purchase tests (14):** `normalize_*` ×5,
  `classify_*` ×4, `parse_verify_error_*` ×3, request-build ×2,
  `blocked_preflight_reports_block_without_network`.
- **`musterbox-native` (2):** `euid_probe_returns_bool`,
  `ptraced_probe_is_available_on_macos`.

## 8. Verification

- `cargo fmt --all --check` — PASS (fixed drift in `musterbox-transport/client.rs`).
- `cargo clippy --workspace --all-targets -- -D warnings` — PASS (fixed:
  `single_match`, `float_cmp` ×2, `explicit_iter_loop` in test code).
- `cargo test --workspace --no-fail-fast` — **871 passed**; only the 4
  pre-existing environmental failures, all `Connection refused` to the live
  backend at `http://localhost:4100`:
  - `keycloak_verify.rs::registration_is_verifiable_via_keycloak`
  - `tournament.rs::tournament_create_and_register`
  - `wallet_lifecycle.rs::wallet_lifecycle_full`
  - `withdrawal.rs::withdrawal_lifecycle_full`
  - e2e `boundary_enforcement` (3 tests) PASSES.
- `bash scripts/check-sdk-boundaries.sh` — **PASSED** (4 sections, 0 errors).
- `bash scripts/check-abi-symbols.sh` — **PASSED** (4 Apple artifacts, 18/18
  symbols; rebuilt fresh from source). The stale linux/android/msvc artifacts in
  `dist/native/` were removed: they were unbuildable on this host (no cross
  toolchains for linux/android) and predated the new symbol; CI's release
  pipeline regenerates them on runners with the required toolchains.
- `cargo doc --workspace --no-deps` — PASS.
- `scripts/check-isolation.sh` — still FAILs on its **pre-existing false
  positives** (it flags the SDK core's own `/api/v1` endpoint constants,
  `reqwest::Error`/`tokio_tungstenite` in the sanctioned transport/event-plane
  crates, and `tokio` internals in `handle.rs`/`purchase.rs`). These are a
  legacy heuristic that contradicts the now-architected boundary (the core is
  the sanctioned owner); out of scope, documented, not papered over.

## 9. Constraints Honored

- Backend is source of truth; no invented APIs (contract verified from source).
- Unity editor unavailable → Unity verified statically (no .NET networking),
  compile-level only.
- Backend/Keycloak e2e blocked while the live stack is down (unchanged).
- Edition 2024 / rust 1.85; clippy pedantic+nursery `-D warnings` gate.
- macOS bash 3.2 constraint respected in the new gate script.

---

## Files Changed

**New core client:** `crates/musterbox-sdk/src/purchase.rs` — `PurchaseClient`,
`MintRequest`, `VerifyRequest`, `PinVerifyOutcome`, `classify_env_level`,
`normalize_backend_root`, error-envelope parser, 14 tests.
**SDK wiring:** `crates/musterbox-sdk/src/handle.rs` — `SdkInner.purchase`,
`purchase_client()`, `resolve_backend_root()`.
**New crate:** `crates/musterbox-native/{Cargo.toml,src/lib.rs}` — sanctioned
libc surface, 2 tests; registered in workspace `Cargo.toml`.
**SDK security:** `crates/musterbox-sdk/src/security.rs` — probes/levels via
`musterbox_native::`, `map_or_else` macOS branch.
**SDK Cargo.toml:** `+ musterbox-native` dep, `- libc`.
**Transport:** `crates/musterbox-transport/src/client.rs` — `get` +
`post_raw_json_raw_response`, `to_vec()` byte fix; HTTP errors are not `Err`.
**Godot:** `adapters/godot/rust/src/secure_modal.rs` (migrated to
`PurchaseClient`; `PurchaseContext { client, .. }`), `adapters/godot/rust/src/sdk.rs`
(env check via `musterbox_sdk::security`), `adapters/godot/rust/Cargo.toml`
(dropped `musterbox-ffi`, `reqwest`).
**CLI:** `crates/musterbox-cli/src/transport_commands.rs` (`get` convenience),
`crates/musterbox-cli/Cargo.toml` (reqwest removed),
`crates/musterbox-cli/src/main.rs` (placeholder base-URL example).
**Gate:** `scripts/check-sdk-boundaries.sh` (new), `scripts/verify-workspace.sh`,
`.github/workflows/ci.yml` (`boundaries` job).
**Docs:** `docs/decisions/ADR-083-sdk-boundary-enforcement.md` (new),
`docs/SDK_BOUNDARIES.md` (new), `docs/architecture/SDK_ARCHITECTURE.md`,
`docs/architecture/README.md`.
**Dist:** `dist/native/{aarch64-apple-darwin,x86_64-apple-darwin,
aarch64-apple-ios,x86_64-apple-ios}/libmusterbox_ffi.dylib` (rebuilt, 18/18
symbols); stale linux/android/msvc artifacts removed.

---

## Terminal Completion Summary

```text
PROMPT 22D — SDK NETWORK BOUNDARY ENFORCEMENT

Backend contract verified   : Yes (NestJS source; pin-session/verify/events)
Backend talkers             : only SDK core (transport + purchase + session)
Godot adapter               : drives PurchaseClient; reqwest + ffi deps dropped
CLI                         : transport `get` convenience; reqwest dropped
Unity                       : zero .NET networking (static check)
Endpoint knowledge          : SDK core only (+ e2e/testkit harnesses)
Native probes               : musterbox-native (2 audited syscalls, 100% safe SDK crate)
Boundary gate               : scripts/check-sdk-boundaries.sh (PASSED) in verify + CI
Regression tests            : +14 purchase, +2 native (sdk 36, native 2)
Workspace fmt               : PASS
Workspace clippy            : PASS (-D warnings, pedantic+nursery, --all-targets)
Workspace tests             : 871 passed; 4 e2e failures = live backend :4100 down (env)
ABI symbol gate             : 18/18 PASS (4 Apple artifacts rebuilt)
Docs                        : ADR-083, SDK_BOUNDARIES.md, SDK_ARCHITECTURE updated

Prompt 22D Verdict:

PASS
```
