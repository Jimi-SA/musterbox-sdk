# PROMPT 27B — Defold Runtime Integration, Event Pipeline & Production Validation — Certification Report

**Status:** PASS
**Date:** 2026-08-04
**Repo:** `/Users/mac/App_Projects/musterbox-sdk`

---

## Objective

Extend the 27A-certified thin Defold adapter into a production runtime:
lifecycle synchronization (state machine + app-focus wiring), event pipeline
certification (deterministic lossless scheduler), Lua API completion
(`*_or_throw`, scheduler, lifecycle observers), gameplay samples, and expanded
automated + performance validation. Hard constraint carried over: the adapter
stays a thin relay (ADR-094/095, ABI 1.2.0) with zero business logic —
matchmaking/tournament/achievements appear only as game-side `submit_event`
kinds (no such SDK APIs exist).

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| ADR-095 | `docs/adrs/ADR-095-defold-runtime-integration.md` | Runtime integration & event pipeline decision |
| Lua runtime | `adapters/defold/lua/musterbox.lua` | Lifecycle state machine, scheduler, ordered dispatch, web guards, 14 `*_or_throw` variants |
| C++ bridge (fixed) | `adapters/defold/src/musterbox_defold.cpp` | 2-arg `dmExtension::OnEvent` (UB fix), `DrainEvents(L, now_ms)` monotonic, `SetSchedulerPaused` |
| HTML5 plugin (fixed) | `adapters/defold/js/musterbox_web.js` | `_sync` pcall guard, dead `checkEnvironmentIntegrity` call removed |
| Tests | `adapters/defold/tests/` | 40 native + 16 HTML5 (exit 0); stubs aligned to real contracts |
| Perf harness | `adapters/defold/tests/perf.lua` | Scheduler / dispatch throughput |
| Samples | `examples/defold-runtime/`, `examples/defold-gameplay/` | Scheduler + app-lifecycle; gameplay event kinds |
| Docs | `docs/defold/` (13 files) | `DEPLOYMENT.md` + `BEST_PRACTICES.md` new; API_REFERENCE/ARCHITECTURE/EVENTS/KNOWN_LIMITATIONS/RELEASE_NOTES/README updated |
| Matrix | `compatibility-matrix.json` | `engines.defold` production row, generator-driven (`matrix.rs` + platform constants) |
| Packaging | `scripts/package-defold.sh` | Now stages repo-level docs + samples into the zip |
| CHANGELOG | `CHANGELOG.md` | 27B entry added |
| Manifest / SBOM / checksums | `dist/manifests/`, `dist/checksums/` | Hashes updated; 27 files verify |

---

## Artifact Hashes

| Artifact | SHA-256 |
|---|---|
| `dist/defold/musterbox-defold-1.0.0.zip` (docs + samples staged) | `e11ea16d9afa74f5cbb129f1596ca3f24c6b085aab6238761a9aaf778461d871` |
| `dist/docs/musterbox-docs-1.0.0.tar.gz` | `d6f14d07ca8df9d0cf4a3fe2d4499a64b60498c245f7df9f883a598fb62a5898` |
| `dist/manifests/compatibility-manifest.json` | `75bd71fe98f99ed3b4aeef13553e920ae01a14cd9637e6e160e023d065dd0a7f` |
| `dist/manifests/sbom.spdx.json` (unchanged — Cargo.lock stable) | `ed7abc2b5b8a55f1c7125bfa242ad167b03a116407ff7be4c80f94dcdc2cb932` |

All 27 files in `dist/checksums/SHA256SUMS` verify from `dist/`. (Note: the
docs tar is hash `d6f14d07…` — regenerated after `COMPATIBILITY_MATRIX.md`
was updated for the 27B production row.)

---

## Genuine Bugs Fixed (G1/G2)

- **G1 — dead facade call.** `js/musterbox_web.js` invoked non-existent
  `window.MusterBoxWeb.checkEnvironmentIntegrity`. Real facade has no such
  method. Now: Lua `check_environment_integrity()` on web returns
  `nil, "check_environment_integrity is not available on the HTML5 runtime"`;
  the JS op was dropped; web test stub aligned.
- **G2 — extension `OnEvent` UB.** Modern Defold `OnEvent` is
  `void(*)(dmExtension::Params*, const dmExtension::Event*)` via
  `DM_DECLARE_EXTENSION`; the old 1-arg signature compiled but the engine
  called it with two arguments. Verified against fetched Defold engine headers
  (`extension.h`/`extension_gen.hpp`/`extension.hpp`); the new code matches
  the macro order and event semantics. Focus events now drive
  `SetSchedulerPaused` (+ immediate drain on resume).

---

## Test Summary

| Suite | Tests | Result |
|---|---|---|
| Native (LuaJIT 2.1, Lua 5.1) | 40 | PASS |
| HTML5 (web stubs) | 16 | PASS |
| **Total** | **56** | **PASS** |

Coverage highlights:
- **Lifecycle:** `none → created → started → stopped → destroyed`; duplicate
  create, destroy-before-create, double destroy, double start, start-after-
  destroy rejected with exact strings; `get_lifecycle()` observer; web async
  create failure reverts to `none`.
- **Dispatch:** registration-order callbacks per tag, dedupe, safe mid-list
  `off`, throwing-callback isolation (counted), poll-failure swallow.
- **Scheduler:** frame-budget losslessness (64/frame), poll-interval throttling
  via `_drain(now_ms)`, pause/resume, `get_scheduler_stats()`.
- **Web:** full-outbox drain per call, combined queue+outbox drain, missing-
  facade pcall guard, purchases/tick/integrity HTML5-unavailable errors.
- **Surface:** API-presence test, `*_or_throw` success + raise, auth session
  passthrough, purchase relays, status/diagnostics/integrity, tick passthrough.

## Performance (`tests/perf.lua`)

| Scenario | Events | Time | Throughput |
|---|---|---|---|
| idle-poll-empty | 0 | 0.009 s | — |
| fanout-1-to-100 | 10,000 | 0.001 s | 12,787,724 evt/s |
| frame-budget-64-50k (50k-queue drain @ 64/frame) | 50,000 | 1.438 s | 34,772 evt/s |
| dispatch-throughput | 20,000 | 0.361 s | 55,350 evt/s |
| **TOTAL** | **80,000** | **1.809 s** | **44,231 evt/s** |

The scheduler is Lua-side and never blocks the frame loop; the idle poll cost
is sub-microsecond per frame.

---

## Boundary Compliance (ADR-094)

- Adapter contains no endpoint literals, networking, business logic, session
  decision-making, or secrets (boundary scan 3c: OK).
- Matchmaking/tournament/achievements/presence/wallet/notification have **no
  SDK APIs** (23-symbol ABI verified) — documented out-of-scope (G15) and
  expressed only as game-side `submit_event` kinds.
- `check-abi-symbols.sh` → 13/13 native artifacts expose the full 23-symbol
  ABI, 0 missing.

`scripts/check-sdk-boundaries.sh` → **0 errors**.

---

## Gate Summary

| Gate | Result |
|---|---|
| `luajit tests/run_tests.lua` | 40 PASS |
| `luajit tests/run_tests.lua --web` | 16 PASS |
| `luajit tests/perf.lua` | PASS (44.2k evt/s total) |
| `node --check js/musterbox_web.js` | PASS |
| `scripts/check-sdk-boundaries.sh` | 0 errors |
| `scripts/check-abi-symbols.sh` | 13/13 artifacts, 0 missing |
| `scripts/check-secrets.sh` | PASS (0 secrets) |
| `scripts/package-defold.sh 1.0.0` | PASS (docs + 6 samples staged, 7 platforms, real binaries) |
| `scripts/generate-checksums.sh` | 27 files verify from `dist/` |
| `cargo build/clippy/test -p musterbox-certification` | PASS (`-D warnings`, 11 tests) |
| Manifest + matrix JSON validity | PASS (`engines.defold`, PRODUCTION READY) |

---

## Packaging Integrity

- `dist/defold/musterbox-defold-1.0.0.zip` now ships the adapter runtime
  (extension + Lua + JS + native libs for 7 arc platforms) **plus** the
  repo-level `docs/defold/` (13 files) and all six samples
  (`defold-{basic,auth,events,purchases,runtime,gameplay}/`) — the previously
  empty `examples/` placeholder is gone.
- Compatibility matrix is generator-driven: `engines.defold` added to
  `crates/musterbox-certification/src/{matrix.rs,scenarios/platform.rs}` and
  asserted by the crate tests (`matrix.engines.len() == 6`).
- SBOM stable at 338 packages / 337 relationships (Cargo.lock untouched).

---

## Known Limitations (carried, Defold)

1. C++ bridge is **Defold-SDK-gated** — contract-level verified here (G2 fix
   validated against fetched engine headers); a Defold build-server pass is
   required for full compile verification (same posture as 27A).
2. HTML5 requires the certified `window.MusterBoxWeb` facade in `index.html`;
   real-facade web behavior is stub-test verified only (no browser/HTML5 build
   on this host).
3. Purchases, `check_environment_integrity`, and `tick` manual mode are
   native-only / parity-only on HTML5 (ADR-089 posture).
4. `musterbox_poll_event` (singular) not relayed.
5. Web authenticate is async — resolve via `authenticated`/`auth-failed`
   events; avoid `authenticate_or_throw` on the web backend.
6. No matchmaking/tournament/achievements/presence/wallet/notification APIs —
   game-side `submit_event` kinds only (G15 out-of-scope).
7. Live-backend flows (`localhost:4100`) not exercised — offline posture,
   pre-existing.

---

## Verdict

**PASS** — The 27B runtime layer is certified: lifecycle state machine with
exact transition guards, lossless deterministic scheduler (44k evt/s,
sub-µs idle poll), corrected native focus wiring (G2) and facade contract (G1),
complete `*_or_throw` surface, gameplay samples, 56/56 harness tests, and clean
boundary/ABI/secrets/packaging gates. All additions are Lua-side adapter
bookkeeping or verbatim relays — the certified SDK surface is untouched.

---

## Reports Index

| Report | File |
|---|---|
| Discovery / gap audit (G1–G15) | `reports/PROMPT_27B_DISCOVERY.md` |
| Runtime certification (this) | `reports/PROMPT_27B_RUNTIME_CERTIFICATION_REPORT.md` |
| Foundation certification (27A) | `reports/PROMPT_27A_DEFOLD_FOUNDATION_REPORT.md` |
| Boundary ADR | `docs/decisions/ADR-094-defold-adapter-boundary.md` |
| Runtime ADR | `docs/adrs/ADR-095-defold-runtime-integration.md` |
