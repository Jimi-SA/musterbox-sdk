# PROMPT 26A — Bevy Adapter Foundation — Certification Report

**Status:** PASS
**Date:** 2026-08-04
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd` (no commits made)

---

## Objective

Fill the genuine gaps left by PROMPT 25A/25B/25C: the Bevy adapter's
production module layout, purchase/auth/event surface, and full certification
gates — all while maintaining the certified thin-relay boundary (ADR-091/092).
No SDK business logic inside the adapter; everything delegates to the certified
`musterbox-sdk` core.

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| Architecture decision (boundary) | `docs/decisions/ADR-092-bevy-adapter-boundary.md` | New; updates ADR index |
| Module: `src/components.rs` | `adapters/bevy/src/components.rs` | `MusterBoxPinSession`, `MusterBoxSdkAware` |
| Module: `src/diagnostics.rs` | `adapters/bevy/src/diagnostics.rs` | `MusterBoxDiagnostics` + env probe cache |
| Module: `src/auth.rs` | `adapters/bevy/src/auth.rs` | `MusterBoxAuthResult` + mapping |
| Module: `src/purchase.rs` | `adapters/bevy/src/purchase.rs` | Relay: commands → client → typed events |
| Module: `src/runtime.rs` | `adapters/bevy/src/runtime.rs` | `MusterBoxRuntimeStatus` (options + status) |
| Wiring | `lib.rs`, `prelude`, `plugin.rs`, `systems.rs` | Resources, messages, systems, startup |
| Integration tests | `tests/foundation_integration.rs` | 10 tests: auth, purchase, diagnostics, runtime, components |
| Examples | `examples/authentication.rs`, `events.rs`, `purchases.rs` | Headless, offline-runnable |
| Docs | `docs/bevy/PURCHASES.md` + updated `API_REFERENCE.md`, `EVENTS.md`, `AUTHENTICATION.md`, `ARCHITECTURE.md`, `KNOWN_LIMITATIONS.md` | All new surface documented |
| CHANGELOG | `CHANGELOG.md` | 26A entry added |
| Compatibility matrix | `docs/compatibility/COMPATIBILITY_MATRIX.md` | Bevy row updated to `(25A/B, 26A foundation)` |
| Boundary scan | `scripts/check-sdk-boundaries.sh` | 0 errors (no new deps/endpoints) |
| Package | `dist/bevy/musterbox-bevy-1.0.0.tar.gz` | Byte-reproducible, verified needles |
| Docs bundle | `dist/docs/musterbox-docs-1.0.0.tar.gz` | Includes PURCHASES.md, ADR-092, updated bevy docs, CHANGELOG |

---

## Artifact Hashes (new)

| Artifact | SHA-256 |
|---|---|
| `dist/bevy/musterbox-bevy-1.0.0.tar.gz` | `da97f28988e75648150d6818826b9ce5d88d855ac3d3a0dae094f3ea4d841b85` |
| `dist/docs/musterbox-docs-1.0.0.tar.gz` | `ae74a5bc1db6633070790b4d4cbe2153b27b4b70bc748a498cf4458ca8aa2038` |
| `dist/manifests/compatibility-manifest.json` | `e7303e04550b15abc898bc9507ecb3cb329836020d9434a73255bdb785731a6e` |

All 26 entries in `dist/checksums/SHA256SUMS` verify.

---

## Test Summary

| Suite | Tests | Result |
|---|---|---|
| Lib (unit) | 24 | PASS |
| Foundation integration | 10 | PASS |
| Plugin integration (25C) | 7 | PASS |
| Doctests | 2 | PASS |
| **Total** | **43** | **PASS** |

Coverage of new surface:
- Auth: typed `MusterBoxAuthResult` (logout offline → `LoggedOut`, refresh → `Refresh{refreshed:false}`, authenticate offline → `Failed` with canonical `MBX-SESSION-###`).
- Purchase: blocked pre-flight via forced_risks (`PreflightBlocked`), unauthenticated mint (`Failed` with `MBX-SDK-008`), verify_pin relay, security-event report.
- Diagnostics: environment probe cached at startup; `refresh_environment()` re-probes.
- Runtime: plugin options + core status projected per frame.
- Components: `MusterBoxPinSession` attaches core session to entity; `MusterBoxSdkAware` marker.

---

## Boundary Compliance (ADR-092)

- **No HTTP/WS crate** in adapter dependencies (boundary scan section 1: OK).
- **No endpoint URL literals** in source (boundary scan section 2: OK).
- **No credential retention** — passwords moved into core call, never logged.
- **Purchase client always from core** — `MusterBoxSdk::purchase_client()` (session-backed). No `PurchaseClient::new` in adapter.
- **No purchase-history API invented** — core exposes none; documented as known limitation.
- **Blocking purchase calls** — `mint_pin_session` / `verify_pin` / `report_security_event` run on Update; core's `PurchaseClient` is safe for engine worker threads (documented).
- **Environment integrity** — adapter calls `check_environment_integrity()` only; no probe logic reimplemented.

`scripts/check-sdk-boundaries.sh` → **0 errors**.

---

## Lint / Format / Build

| Gate | Result |
|---|---|
| `cargo fmt -p musterbox-bevy --check` | PASS |
| `cargo clippy -p musterbox-bevy --all-targets` | PASS (9 pre-existing MSRV notices only) |
| `cargo test -p musterbox-bevy` | 43 PASS |
| `cargo build -p musterbox-bevy --examples` | PASS |
| Boundary scan | 0 errors |

---

## Packaging Integrity

- Byte-reproducible: `SOURCE_DATE_EPOCH` pinned, `--no-xattrs --no-acls`, `gzip -n` → repeated packs identical.
- Needle verification: all new modules, tests, examples, docs present in tarball.
- Checksums: 26/26 files in `dist/checksums/SHA256SUMS` verify from `dist/`.
- SBOM (`dist/manifests/sbom.spdx.json`) 334 packages / 333 relationships valid, bevy crate (`SPDXRef-Package-331`) + artifact (`SPDXRef-Package-332`) entries present.

---

## Known Limitations (updated)

1. Live-backend verification deferred (offline certification).
2. In-game validation required.
3. Bevy 0.19 only (rustc 1.95.0+).
4. WebAssembly/web targets out of scope.
5. Platform verification: built/tested on `aarch64-apple-darwin` only.
6. Message double-buffer semantics.
7. **Purchase history out of scope** — core has no API; track in your backend.
8. **Purchase calls synchronous** — may block on Update; offload to worker if needed (core client is worker-thread safe).

---

## Verdict

**PASS** — The Bevy adapter now bridges the full certified native surface
(lifecycle, events, session, wallet, **purchases**, diagnostics) with a typed,
statically checkable ECS edge. Zero new business logic; the boundary scan is
green; all gates (fmt/clippy/test/boundary/packaging/checksums) pass.

---

## Reports Index

| Report | File |
|---|---|
| Discovery | `reports/PROMPT_26A_DISCOVERY.md` |
| Foundation certification (this) | `reports/PROMPT_26A_BEVY_FOUNDATION_REPORT.md` |