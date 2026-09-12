# ADR-083: SDK Core Is the Only Backend Talker (Network Boundary Enforcement)

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Backend Security Team, FFI Engineering, Cross-Engine Runtime Engineering
**Tags:** boundary, network, transport, purchase, security, cli, adapters, ci

## Context

Prompt 22D enforces the rule that the MusterBox SDK core is the **only**
component that talks to the backend. Before this ADR the rule was aspirational:

- The **Godot adapter** (`adapters/godot/rust/src/secure_modal.rs`) owned its own
  `reqwest::blocking` HTTP client, named backend endpoint paths inline, parsed
  backend error envelopes, and called the environment-integrity check through
  `musterbox-ffi`.
- The **CLI** (`crates/musterbox-cli/src/transport_commands.rs`) depended on
  `reqwest` directly to ping and diagnose control-plane endpoints.
- The **FFI** crate was the home of the native environment-integrity check,
  which the SDK core now needs to own as part of the secure-purchase pre-flight.
- There was **no CI gate** proving that adapters, the CLI and the FFI stay off
  the network.

The backend (NestJS, global prefix `api/v1`) owns the secure-purchase surface:

- `POST /api/v1/security/pin-session` — body `{ env_integrity_payload }`,
  bearer, throttled → `{ sessionId, sessionToken, expiresIn, envLevel }`.
- `POST /api/v1/security/pin-session/:id/verify` — body
  `{ pin, amount?, destinationAddress?, idempotencyKey? }`, header
  `x-secure-session`, bearer, 3-attempt rate limit →
  `{ valid, locked?, attempt? }`.
- `POST /api/v1/security/events` — body `{ event_type, details }`, 202.

`SECURITY_RISKS` keys are `SCREEN_RECORDING_ACTIVE`, `DEVICE_ROOTED`,
`DEBUGGER_ATTACHED`, `SUSPICIOUS_ACCESSIBILITY`; critical risks are
`DEVICE_ROOTED` and `DEBUGGER_ATTACHED`. The controller reads `itemId`/`amount`
from the env-integrity payload.

## Decision

**All backend networking for the SDK lives in the SDK core.** Engine adapters,
the CLI and the FFI relay business data through the core's public clients and
never open an HTTP connection, never name a backend endpoint path, and never
declare an HTTP client crate. This is enforced statically in CI.

### `PurchaseClient` (new, in `musterbox-sdk::purchase`)

A core-owned client that owns the complete secure-purchase lifecycle:

- **Mint** (`mint_pin_session`): runs `check_environment_integrity()`, blocks
  (and reports `ENV_COMPROMISED`) on any detected risk, otherwise calls
  `pin-session` with the `env_integrity_payload` the backend expects (risk list,
  level, platform, `sdkVersion`, `itemId`, `amount`, details). Reaches the
  backend only through `musterbox-transport`.
- **Verify** (`verify_pin`): single-shot `pin-session/:id/verify` with
  `x-secure-session` + bearer; never retried (sessions are one-time-use and the
  backend rate-limits failures).
- **Report** (`report_security_event`): best-effort `security/events` audit.
- Both **blocking** and **async** flavours; the blocking variants run on the
  client's own current-thread runtime so engine worker threads can drive them.
- The client reads its bearer token from the SDK session store
  (`from_session`) or from a caller-supplied token (`new`); the Godot adapter
  uses `new`, the SDK-internal wiring uses `from_session`.
- `MusterBoxSdk::purchase_client()` exposes the session-backed client; adapters
  that hold their own token construct a `PurchaseClient` directly.

### Environment integrity moves into core

- The 4 checks + 3 levels now live in `musterbox_sdk::security`;
  `musterbox-ffi::security` is a thin re-export, so the FFI public path and the
  C ABI entry point are unchanged.
- The two host syscalls (effective UID, macOS `KERN_PROC_PTRACED`) live behind
  safe wrappers in a new **`musterbox-native`** crate — the workspace forbids
  `unsafe` in the SDK crate, and the SDK cannot depend on the FFI crate (a cycle,
  since FFI re-exports SDK security). This is a deliberate, strictly-scoped
  refinement of ADR-081's "FFI is the only sanctioned unsafe surface": the two
  probes are the only `unsafe` in the core, each with a `SAFETY:` note, and the
  SDK crate itself remains 100% safe Rust.

### Boundary rules

- **Godot adapter:** `secure_modal.rs` now drives `PurchaseClient`
  (`mint_pin_session` / `verify_pin`) from its worker threads. It declares no
  `reqwest` and no `musterbox-ffi`; endpoint paths, payload shapes, error parsing
  and the env pre-flight are gone from the adapter. `check_environment_integrity`
  exposed to GDScript reads `musterbox_sdk::security`.
- **Unity adapter:** no .NET networking (verified zero `HttpClient`/`WebSocket`/
  `Socket`/`TcpClient` hits); unchanged in 22D beyond compile-level checks.
- **CLI:** `transport_commands.rs` uses the `musterbox-transport` `get`
  convenience instead of `reqwest::Method::GET`; `reqwest` is dropped from the
  CLI manifest.
- **FFI:** re-exports core security; no networking.
- **Endpoints:** the backend paths (`pin-session`, `x-secure-session`,
  `security/events`) are declared only in `musterbox-sdk` (plus the e2e/testkit
  harnesses that mirror the backend).

### Approved exceptions

- `musterbox-transport` — the SDK core's HTTP client (reqwest, rustls-tls).
- `musterbox-sdk` — `tokio-tungstenite` for the wallet websocket.
- `musterbox-event-plane` — `tokio-tungstenite` for the event plane.
- `musterbox-e2e` / `musterbox-testkit` — test harnesses that exercise or mock
  the live backend.

### CI-static enforcement

`scripts/check-sdk-boundaries.sh` fails the build when:

1. any crate outside the approved list declares a direct networking client
   (`reqwest`, `hyper`, `ureq`, `surf`, `isahc`, `attohttpc`, `awc`,
   `tokio-tungstenite`, `tungstenite`);
2. an adapter/CLI/FFI source file references an HTTP client crate or embeds a
   backend control-plane URL literal (loopback and `example.com` fixtures
   exempt);
3. the Unity adapter uses .NET networking;
4. a secure-purchase endpoint token leaks outside SDK core/harness.

It is wired into `verify-workspace.sh` and CI (`boundaries` job).

## Consequences

- One owner for all backend I/O: HTTP client, bearer auth, endpoint paths,
  payload shapes, env pre-flight and error parsing live in core and are testable
  in isolation (14 new purchase unit tests; 2 native-probe tests).
- Engine integrations can no longer drift from the backend contract or bypass
  the environment pre-flight — the PIN surface is only reachable through
  `PurchaseClient`.
- The CLI is smaller and cannot accidentally open its own connections.
- Regression: pre-existing env payloads from the Godot adapter used `item_id`;
  core now sends `itemId` to match `security.controller.ts`. Any downstream that
  depended on the old adapter shape is updated.
- Live-backend e2e remains blocked while the backend at `http://localhost:4100`
  is down (pre-existing environmental constraint); the boundary gate is
  static and backend-independent.

## Related

- ADR-081: SDK Architecture Boundaries (Layer 1 owns auth/session and, now, all backend I/O)
- ADR-082: Production Authentication (SDK as sole auth client)
- ADR-003: Backend Authoritative
- `docs/SDK_BOUNDARIES.md`
- `scripts/check-sdk-boundaries.sh`
- `reports/PROMPT_22D_BOUNDARY_ENFORCEMENT_REPORT.md`
