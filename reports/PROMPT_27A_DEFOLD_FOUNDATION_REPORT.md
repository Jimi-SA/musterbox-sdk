# PROMPT 27A — Defold Adapter Foundation — Certification Report

**Status:** PASS
**Date:** 2026-08-04
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd` (no commits made)

---

## Objective

Build the Defold adapter foundation: a thin **Lua 5.1 + native-extension**
relay (`adapters/defold/`) over the certified C ABI (23 symbols, ABI 1.2.0),
behind one idiomatic `musterbox.*` Lua API, with an HTML5 path through the
certified `window.MusterBoxWeb` facade (ADR-085/086). Adapter-only relay: no
business logic, no networking, no endpoint literals, no secrets
(ADR-094).

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| Architecture decision (boundary) | `docs/decisions/ADR-094-defold-adapter-boundary.md` | Thin-boundary ADR |
| Native bridge | `adapters/defold/src/musterbox_defold.cpp` (+`.h`) | `musterbox_native` module, 20 Lua fns, `dmExtension` lifecycle, per-frame drain |
| Lua API | `adapters/defold/lua/musterbox.lua` | Full idiomatic `musterbox.*` surface |
| HTML5 facade | `adapters/defold/js/musterbox_web.js` | `window.MusterBoxWeb` integration via `html5.run` |
| Extension descriptor | `adapters/defold/ext.manifest` | `name`-only (verified against ExtenderUtil schema) |
| Tests | `adapters/defold/tests/` | 25 native + 11 HTML5 under LuaJIT 2.1 |
| Samples | `examples/defold-{basic,auth,events,purchases}/` | Offline, log-and-continue |
| Docs | `docs/defold/` (11 files) | README, ARCHITECTURE, INSTALL, QUICKSTART, AUTHENTICATION, EVENTS, CONFIGURATION, PURCHASES, API_REFERENCE, RELEASE_NOTES, KNOWN_LIMITATIONS |
| Packaging | `scripts/package-defold.sh` | 7 arc platforms, Windows import lib auto-generated |
| CHANGELOG | `CHANGELOG.md` | 27A entry added |
| Compatibility matrix | `docs/compatibility/COMPATIBILITY_MATRIX.md` | Defold row + limitation |
| Manifest | `dist/manifests/compatibility-manifest.json` | `supported_engines.defold`, `ffi_abi_version 1.2.0`, artifact hash |
| SBOM | `dist/manifests/sbom.spdx.json` | Packages 335/336 added |
| Boundary scan | `scripts/check-sdk-boundaries.sh` | Section 3c (Defold) added; 0 errors |

---

## Artifact Hashes

| Artifact | SHA-256 |
|---|---|
| `dist/defold/musterbox-defold-1.0.0.zip` | `092cf87603caf2d7948e2181585ce26c1d9bcdc351812001a838c7575c7f1be3` |
| `dist/docs/musterbox-docs-1.0.0.tar.gz` (regenerated w/ defold docs) | `7fe8eda4b952ab6e216f8504de51a1f2394ce9daf9b16fc9fc3a5474397dfce6` |
| `dist/manifests/compatibility-manifest.json` | `032b57d40c1fd568c2e8929daa4f0d2f4f34e4f7459c2b241959b3052aee902e` |

All 27 files in `dist/checksums/SHA256SUMS` verify from `dist/`.

---

## Test Summary

| Suite | Tests | Result |
|---|---|---|
| Native (LuaJIT 2.1, Lua 5.1) | 25 | PASS |
| HTML5 (web stubs) | 11 | PASS |
| **Total** | **36** | **PASS** |

Coverage highlights:
- Lifecycle: `create` (table + JSON string), `start`, `shutdown` (graceful/immediate), `destroy` idempotency, error normalization `(ok|nil, err)`.
- Auth: authenticate/logout/refresh/get_session_status round-trips; `*_or_throw` raising.
- Events: `submit_event` table+string payloads → `(event_id|nil, err)`; `on`/`off` registry; `poll_and_dispatch` decode + callback dispatch; callback-error isolation.
- Web: `_poll_web_outbox` decodes JSON-string outbox entries into `authenticated`/`auth-failed`/`logged-out` events; `create` async path; `tick` parity no-op.
- Versions: `abi_version` → `0x00010200` (1.2.0), `sdk_version`/`protocol_version` strings.
- Purchases: native relay; web returns the ADR-089 "not available on HTML5" error.

---

## ABI Relay (23 symbols, ABI 1.2.0)

- 20 operational ABI calls exposed as one Lua fn each in `musterbox_native`
  (`create`, `start`, `shutdown`, `destroy`, `authenticate`, `logout`,
  `refresh_session`, `get_session_status`, `submit_event`, `poll_events`,
  `tick`, `purchase_request`, `purchase_verify`, `purchase_report`,
  `get_status`, `get_diagnostics`, `check_environment_integrity`,
  `abi_version`, `sdk_version`, `protocol_version`).
- `musterbox_string_free` / `musterbox_buffer_free` are invoked internally by
  the bridge after copying results into Lua (C memory ownership — not a Lua API).
- `musterbox_poll_event` (singular convenience) is intentionally not relayed;
  the adapter uses the batch `poll_events` surface (KNOWN_LIMITATIONS #5).
- `check-abi-symbols.sh` → 13/13 native artifacts expose the full 23-symbol
  ABI contract, missing symbols 0.

---

## Boundary Compliance (ADR-094)

- **No networking** — no HTTP/WS client, `fetch`, XHR, `WebSocket`, or
  `sendBeacon` in the adapter (boundary scan 3c: OK).
- **No endpoint literals** — no `https?://`, `api/v1`, `/session`, `/security`,
  `/wallet`, `/health`, `pin-session`, `x-secure-session` in adapter source
  (boundary scan 3c: OK; section 4 core-only: OK).
- **No credential storage** — no `localStorage`/`sessionStorage`/`document.cookie`.
- **No business logic** — adapter relays verbatim; session/purchase decisioning
  stays in the SDK core.
- **Web posture** — purchases native-only on HTML5 (ADR-089); the web path uses
  only the certified facade (ADR-085/086) via `html5.run`.

`scripts/check-sdk-boundaries.sh` → **0 errors**.

---

## Gate Summary

| Gate | Result |
|---|---|
| `luajit tests/run_tests.lua` | 25 PASS |
| `luajit tests/run_tests.lua --web` | 11 PASS |
| `scripts/check-sdk-boundaries.sh` | 0 errors (3c Defold section) |
| `scripts/check-abi-symbols.sh` | 13/13 artifacts, 0 missing |
| `scripts/check-secrets.sh` | PASS (0 secrets) |
| `scripts/package-defold.sh 1.0.0` | PASS (real binaries, 7 platforms, export-table check) |
| `scripts/generate-checksums.sh` | 27 files verify from `dist/` |
| SBOM + manifest JSON validity | PASS |

---

## Packaging Integrity

- `dist/defold/musterbox-defold-1.0.0.zip` (≈ 50 MB) staged with `ext.manifest`,
  `include/`, `src/`, `lua/`, `js/`, `examples/`, and `lib/<arc-platform>/`
  prebuilt libraries for x86_64-win32, x86_64-osx, arm64-osx, x86_64-linux,
  arm64-android, arm64-ios, x86_64-ios.
- Windows `lib/x86_64-win32/musterbox_ffi.lib` auto-generated from the DLL
  export table (`llvm-readobj` → `.def` → `llvm-dlltool -m i386:x86-64`).
- SBOM: 338 packages / 337 relationships valid; `musterbox-defold`
  (`SPDXRef-Package-335`) + artifact (`SPDXRef-Package-336`) entries present.

---

## Known Limitations (Defold)

1. C++ bridge is **Defold-SDK-gated** — compiles only under the Defold
   toolchain (`<dmsdk/sdk.h>`); validation here is structural/contract-level +
   the Lua harness. A Defold build-server pass is required for full compile
   verification (same posture as Unreal/UE gate builds).
2. HTML5 requires the certified `window.MusterBoxWeb` facade installed in the
   game's `index.html`; no fallback if absent.
3. Purchases native-only on HTML5 (ADR-089).
4. `musterbox_poll_event` (singular) not relayed.
5. Web authenticate is async — resolves via the outbox into events; on web do
   not use `authenticate_or_throw` for result capture.
6. Native per-frame drain is automatic; HTML5 games must call
   `poll_and_dispatch()`/`_poll_web_outbox()` in their own `update()`.
7. Live-backend flows deferred (offline certification posture, pre-existing).

---

## Verdict

**PASS** — The Defold adapter foundation relays the full certified C ABI
(23 symbols, ABI 1.2.0) behind an idiomatic `musterbox.*` Lua API with a
certified HTML5 path, zero business logic, and a clean boundary scan. All
gates (36 tests, ABI symbols, boundary, secrets, packaging, checksums) pass.

---

## Reports Index

| Report | File |
|---|---|
| Discovery / audit | `reports/PROMPT_27A_DISCOVERY.md` |
| Foundation certification (this) | `reports/PROMPT_27A_DEFOLD_FOUNDATION_REPORT.md` |
