# ADR-089: C ABI Extension 1.2.0 — Session Refresh, Session Status, and Purchase Relays

**Status:** Accepted
**Date:** 2026-08-04
**Deciders:** SDK Architecture Team, Engine Integration Team, Security Team, Unreal Platform Team
**Tags:** ffi, c-abi, abi-version, session, purchases, unreal, adr-081, adr-088

## Context

The certified C ABI (`include/musterbox_ffi.h`, `crates/musterbox-ffi`) shipped
ABI **1.1.0** with 18 symbols covering lifecycle, authentication, events, tick,
status, and diagnostics. The Unreal adapter (ADR-088) is a pure C-ABI host and
therefore cannot reach SDK surfaces that have no FFI symbol. PROMPT 24B
identified three production requirements with no ABI path (F1):

- **Session refresh** — games must be able to request a refresh of the SDK's
  owned session token without touching tokens themselves.
- **Session status** — a non-token projection of "am I authenticated / is my
  token valid" for UI state and gate checks.
- **Secure purchases** — the `PurchaseClient` PIN flow (`mint_pin_session`,
  `verify_pin`, `report`) must be reachable so Unreal games can complete
  purchases.

ADR-081 guideline #2 sanctions this path: *"FFI changes are a translation of an
SDK call; if the FFI needs a value the SDK does not own, add it to the SDK
first."* The SDK already owns every value required; the additions are thin
relays. ADR-082 forbids token material crossing the ABI, and ADR-083 forbids
adapter-side networking — both constraints shape the design below.

## Decision

Extend the C ABI from 18 to **23 exported symbols** and bump the ABI version
from **1.1.0 (0x00010100u) to 1.2.0 (0x00010200u)**. The extension is strictly
additive: all 1.1.0 consumers (Unity, Godot bindings, CLI, C++ smoke) keep
working unchanged, and the ABI gate is the existing
`musterbox_abi_version()` == `MBX_ABI_VERSION` check.

Five new symbols, all `JSON-in / JSON-out` relays that call SDK-owned logic and
never parse or re-implement it:

1. `musterbox_refresh_session(handle, out_json)` → `{"refreshed": bool}`.
   Without a session the SDK short-circuits `Ok` + `{"refreshed":false}` —
   **never a fabricated success**, and never an error.
2. `musterbox_get_session_status(handle, out_json)` → `SessionStatus` JSON:
   `authenticated`, `has_valid_token`, `game_id`, `session_id`. **No token
   material** (ADR-082) — the response is a redacted projection.
3. `musterbox_purchase_request(handle, request_json, out_json)` → the SDK's
   `PurchasePreflight` outcome (`Ready` / `Blocked`).
4. `musterbox_purchase_verify(handle, verify_json, out_json)` → PIN-verification
   outcome against the minted one-time session.
5. `musterbox_purchase_report(handle, report_json, out_json)` → report outcome.

Behavior rules the relays inherit from the SDK (enforced by FFI tests and the
C++ smoke gate):

- **Honest failure.** Unauthenticated purchase relays fail with error code **8**
  (`SessionNotAuthenticated`, `MBX-SDK-008`) and produce no success JSON. The
  adapter surfaces the error verbatim; it never invents an outcome.
- **No orchestration.** The relays call the SDK-owned `PurchaseClient`
  (`crates/musterbox-sdk/src/purchase.rs`); pre-flight environment integrity,
  PIN-session minting, the endpoint contract, and the bearer token all stay in
  the SDK.
- **Parity.** The Unity adapter uses the same 18→23 symbol surface; the Unreal
  adapter mirrors it (`MusterBoxNative.h`, ABI `0x00010200u`).

## Consequences

**Positive**

- Unreal (the pure C-ABI host) gains refresh, session-status, and purchases
  without any adapter-side logic — ADR-081/083/088 boundaries hold.
- Tokens remain unreachable from every adapter (ADR-082).
- Additive ABI change: no existing consumer requires a breaking update; the
  gate simply now requires `0x00010200u`.

**Trade-offs / residuals**

- Every engine adapter mirrors the new ABI constant and symbol set (Unreal
  `MusterBoxNative.h`, Unity bindings, C++ smoke, `check-abi-symbols.sh`,
  compatibility matrix, certification scenarios) — a one-time ripple, gated by
  the existing scripts.
- Non-host release artifacts in `dist/native/` remain 18-symbol until the next
  release pipeline run rebuilds all seven targets.

**Related**

- Extends ADR-081 (FFI-as-translation), ADR-088 (Unreal thin boundary). Evidence:
  `reports/PROMPT_24B_DISCOVERY.md` (F1/F3),
  `reports/PROMPT_24B_UNREAL_PRODUCTION_REPORT.md`,
  `docs/unreal/ARCHITECTURE.md`, `docs/unreal/PURCHASES.md`.
