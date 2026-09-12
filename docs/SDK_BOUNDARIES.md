# SDK Boundaries

**Owner:** SDK Architecture Team
**Last updated:** 2026-08-03 (Prompt 22D)

This document defines the **network boundary** of the MusterBox SDK: who may
talk to the backend, who may not, and how that is enforced. See
ADR-083 for the decision record and
`scripts/check-sdk-boundaries.sh` for the enforcing gate.

## The rule

> **The SDK core is the only component that talks to the backend.**

- Engine adapters (Unity, Godot), the CLI, the FFI crate, examples and test
  harnesses **never** open an HTTP connection, name a backend endpoint path, or
  declare an HTTP client crate.
- All backend I/O flows through `musterbox-transport` (the core HTTP client),
  driven by core-owned clients such as `musterbox_sdk::purchase::PurchaseClient`.
- The backend (NestJS, global prefix `api/v1`) is the authority for every
  network-backed capability (auth, secure purchase, wallet).

## Who may talk to the backend

| Crate / surface | Networking | Owner of endpoint knowledge |
|---|---|---|
| `musterbox-transport` | `reqwest` (rustls-tls) | core HTTP client |
| `musterbox-sdk` | `tokio-tungstenite` (wallet websocket) | `PurchaseClient`, session/auth |
| `musterbox-event-plane` | `tokio-tungstenite` | event plane handshake |
| `musterbox-e2e` | `reqwest`, `tokio-tungstenite` | mirrors the backend (harness) |
| `musterbox-testkit` | none (mock) | none — mocks, never reaches a backend |
| everything else | **none** | **none** |

## What each surface is allowed to do

### SDK core (`musterbox-sdk`)

Owns the complete network-facing behaviour:

- `musterbox_sdk::security::check_environment_integrity()` — the 4 host probes
  and 3 risk levels (the only `unsafe` lives in `musterbox-native`).
- `musterbox_sdk::purchase::PurchaseClient` — mint, verify and report the
  secure-PIN lifecycle; the environment pre-flight runs **before** any network
  call, and a compromised environment blocks the purchase.
- Sessions, tokens and refresh — see ADR-082.

Other components receive data through these APIs and never re-derive the
backend contract on their own.

### Adapters (Unity, Godot)

Presentation only:

- Construct/use a `PurchaseClient` with their own bearer token, or read the
  SDK-session-backed client via `MusterBoxSdk::purchase_client()`.
- Hold no endpoint paths, payload shapes, or error-parsing logic.
- **Unity:** zero .NET networking (`HttpClient`, `WebSocket`, `Socket`,
  `TcpClient`, `System.Net.Sockets`) — enforced.
- **Godot:** no `reqwest`, no `musterbox-ffi` dependency — enforced.
- **Unreal:** no HTTP/WS client usage, no backend endpoint literals, no
  credential storage — enforced (ADR-088). The adapter is a C-ABI relay:
  lifecycle wiring, type conversion, delegate forwarding only. See
  `docs/unreal/ARCHITECTURE.md` and `docs/unreal/AUTHENTICATION.md`.
- **Cocos:** no networking (`fetch`/`XMLHttpRequest`/`WebSocket`/`sendBeacon`),
  no backend endpoint literals, no `localStorage`/`sessionStorage`/cookie
  access, no purchase tokens — enforced (ADR-090). The adapter is a pure
  TypeScript relay over the certified wasm runtime.

### CLI

- Health ping and control-plane diagnosis go through `musterbox-transport`
  (`get` convenience) — no direct `reqwest` — enforced.
- Auth and purchase commands drive the SDK core.

### FFI

- Re-exports core security; pure C-ABI relay. No networking — enforced.

## Enforcement

`scripts/check-sdk-boundaries.sh` (wired into `verify-workspace.sh` and CI as
the `boundaries` job) fails when:

1. a crate outside the approved list declares a networking client
   (`reqwest`, `hyper`, `ureq`, `surf`, `isahc`, `attohttpc`, `awc`,
   `tokio-tungstenite`, `tungstenite`);
2. adapter/CLI/FFI source references an HTTP client crate or embeds a backend
   control-plane URL literal (loopback and `example.com` fixtures are exempt);
3. the Unity adapter uses .NET networking;
4. the Cocos adapter references networking, credential storage, backend
   endpoint literals, or purchase tokens;
5. a secure-purchase endpoint token (`pin-session`, `x-secure-session`,
   `security/events`) leaks outside SDK core and the e2e/testkit harnesses.

## Approved exceptions

Only the crate owners in the table above may declare networking. Any new
dependency that speaks HTTP/WebSocket requires an ADR and must be added to the
allowlist in the check script.

## Related

- ADR-083: SDK Core Is the Only Backend Talker
- ADR-081: SDK Architecture Boundaries
- ADR-082: Production Authentication
- `docs/security/TRANSPORT_SECURITY.md`
