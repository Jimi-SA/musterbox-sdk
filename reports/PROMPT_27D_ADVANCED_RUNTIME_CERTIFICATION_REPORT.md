# PROMPT 27D — Defold Advanced Runtime Features & Engine Services — Certification Report

**Status:** PASS
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`

---

## Objective

Add advanced engine services to the production-certified Defold adapter —
application-lifecycle resilience, observability, advanced scheduling,
diagnostics, and platform validation — while preserving the thin-relay
architecture (ADR-094/095/083/086, ABI 1.2.0) and explicitly **not** revisiting
the 27B/27C-certified runtime, packaging, or docs. Phase 1 discovery +
Phases 2–10 implementation, ending in this report. All new capabilities are
adapter-owned wiring/scheduling/telemetry (no SDK business logic), opt-in +
deterministic, with defaults that preserve the certified lossless FIFO drain
path.

---

## Deliverables

| Item | Location | Notes |
|---|---|---|
| Lifecycle observability | `adapters/defold/lua/musterbox.lua`, `src/musterbox_defold.cpp` | `on_app_event`/`off_app_event`/`get_app_event_count`; `_notify_lifecycle`; native `OnEvent` emits distinct `suspended`/`resumed`; HTML5 `_on_focus_lost`/`_on_focus_gained` (pause + emit / resume + emit + drain-once) |
| Reset / recovery | `adapters/defold/lua/musterbox.lua` | `reset()` — existing-ABI teardown, clears registries/scheduler/deferred/counters, keeps `on_error` handlers |
| Advanced scheduling | `adapters/defold/lua/musterbox.lua` | `defer`/`cancel_deferred`/`get_pending_deferred` (budget-shared main-thread callbacks); `set_priority_tags`; `set_event_coalescing`; `set_adaptive_polling`; `set_idle_backoff`; `set_callback_timing`; `_set_timebase` test seam |
| Diagnostics | `adapters/defold/lua/musterbox.lua` | `adapter_version()` (`1.0.0`); `get_snapshot()` (read-only redacted telemetry); `get_scheduler_stats()` extended (`effective_interval_ms`, `drain_cost_ms`, `idle_empty_polls`, deferred/coalescing/timing counters) |
| Tests | `adapters/defold/tests/run_tests.lua` | **70 native + 22 HTML5** (exit 0); lifecycle/reset/scheduling/diagnostics/resilience suites + API-surface coverage of all new functions |
| Perf gate | `adapters/defold/tests/perf_regression.lua` | Self-verifying: lossless counts + ≤2x priority overhead vs baseline; default path unchanged |
| Perf harness | `adapters/defold/tests/perf.lua` | Baselines re-captured (unchanged within noise) |
| Samples | `examples/defold-{lifecycle,deferred,battery,diagnostics}/` | 4 advanced samples (5th — dashboard — deferred per deviation note) |
| Docs | `docs/defold/API_REFERENCE.md`, `KNOWN_LIMITATIONS.md`, `PLATFORM_MATRIX.md` (new), `RELEASE_NOTES.md`, `docs/README.md`, `docs/defold/README.md`, `CHANGELOG.md` | New surface documented; platform matrix with per-platform verification levels |
| ADR | `docs/adrs/ADR-096-defold-advanced-runtime-services.md` | Accepted |

---

## Gap coverage (from `reports/PROMPT_27D_DISCOVERY.md`)

| Gap | Resolution | Verified by |
|---|---|---|
| G1 no lifecycle observability | `on_app_event`/`off_app_event` + counters + native/HTML5 wiring | `lifecycle:` suite (native + web) |
| G2 no reset/recovery for collection reload | `reset()` with guarded teardown + recreate | `reset:` suite |
| G3 HTML5 focus wiring game-side only | `_on_focus_lost`/`_on_focus_gained` helpers + sample | `lifecycle: focus helpers`, `web: focus helpers` |
| G4 no deferred/scheduled surface | `defer`/`cancel_deferred`/`get_pending_deferred` | `scheduling:` + `resilience: defer flood` |
| G5 no adaptive/idle polling | `set_adaptive_polling`, `set_idle_backoff` | `scheduling:` + `perf_regression.lua` |
| G6 no prioritization/coalescing | `set_priority_tags`, `set_event_coalescing` | `scheduling:` + `resilience: all advanced features` |
| G7 diagnostics gaps | `adapter_version`, `get_snapshot`, extended stats | `diagnostics:` suite |
| G8 untested resilience | reset storms, defer floods, focus storms, all-features determinism | `resilience:` suite |
| G9 perf gaps | `perf_regression.lua` gate + baseline re-capture | perf gate |
| G10 no platform validation | `PLATFORM_MATRIX.md` (desktop/mobile/HTML5 verification levels) | doc + stub suites |
| G11 read-only/redaction guarantee | snapshot never leaks SDK internals/secrets | `diagnostics: snapshot never leaks` |
| G12 determinism guarantee | registration order, stable per-group order, batch-by-batch expected-order assertion | `resilience: all advanced features` |

---

## Test summary

| Suite | Tests | Result |
|---|---|---|
| Native (LuaJIT 2.1, Lua 5.1) | 70 | PASS |
| HTML5 (web stubs) | 22 | PASS |
| **Lua total** | **92** | **PASS** |
| Perf harness (`perf.lua`) | 80k events | 16.5k evt/s total (dispatch 18.6k, frame-budget 13.4k, fanout 4.2M evt/s) |
| Perf regression (`perf_regression.lua`) | — | PASS — baseline-lossless 19.3k evt/s; priority overhead ≤2x; coalescing model 2504 kept; 10k deferred at 84k run/s; idle 213k poll/s |
| Boundary scan | `check-sdk-boundaries.sh` | PASS (0 errors) |

Coverage highlights:
- **Lifecycle:** distinct `suspended`/`resumed`/`focus-lost`/`focus-gained`
  transitions, listener add/remove, unknown-kind rejection, counter accuracy,
  pause/resume + drain-once on focus, telemetry across poll cycles (web).
- **Reset:** teardown of a started runtime, cleared registries/deferred/scheduler
  settings/counters, kept `on_error` handlers, safe before-create and idempotent,
  recreate-after-reset works (500-cycle reset storm).
- **Scheduling:** FIFO deferred with exact delay via the `_set_timebase` seam,
  per-frame budget sharing, cancel semantics, per-batch priority reordering,
  coalescing keep-last-N model, adaptive/idle effective-interval behavior,
  input validation for every new setter.
- **Diagnostics:** snapshot shape, redaction scan (no token/secret/password/
  credential/auth keys recursively), adapter version constant across backends.
- **Resilience:** 5000-deferred flood drains losslessly in exactly
  `ceil(5000/64)` frames; 200 focus-loss/gain cycles; all-features-on run is
  lossless and byte-for-byte deterministic against a batch-by-batch expected
  order.

---

## Certification statements

1. **Lifecycle resilience certified (G1–G3).** Games can observe distinct
   app-state transitions through `on_app_event` on both backends; the native
   `OnEvent` hook emits distinct `suspended`/`resumed` notifications (the
   existing `_set_scheduler_paused(bool)` contract is unchanged), and HTML5
   focus wiring is provided via helpers. The SDK runtime is never paused —
   only the adapter drain (ADR-094/095).
2. **Recovery certified (G2).** `reset()` provides a clean collection-reload /
   runtime-restart path using existing ABI calls only, with `on_error` handlers
   preserved as configuration.
3. **Advanced scheduling certified (G4–G6).** Deferred, priority, coalescing,
   adaptive, and idle-backoff surfaces are opt-in, deterministic, and never
   break the lossless guarantee — proven by the perf-regression gate and the
   all-features-on determinism test.
4. **Diagnostics certified (G7, G11).** `get_snapshot()` is adapter-owned
   telemetry that is read-only and redacted (recursive secret-key scan clean);
   `adapter_version()` decouples adapter versioning from the SDK version.
5. **Platform validation certified (G10).** `PLATFORM_MATRIX.md` documents
   per-platform verification levels (verified / contract-level / stub-verified)
   for every 27D feature.
6. **Determinism + no-regression certified (G9, G12).** Defaults preserve the
   certified lossless FIFO path; the perf-regression gate fails on any hot-path
   slowdown (≤2x priority overhead) or lost delivery.
7. **Boundaries held.** No endpoint literals, networking, SDK business logic, or
   secrets were added (boundary scan 0 errors); all additions are Lua-side
   adapter bookkeeping over the verbatim ABI/facade (ADR-096).
8. **Scope respected.** 27C-certified runtime/packaging/docs were not modified
   for 27D scope; the 5th (dashboard) sample is deferred by decision.

---

## Constraints & posture

- C++ `OnEventMusterBox` changes are **contract-level verified** against the
  Lua `_notify_lifecycle` hook (no Defold toolchain on the certification host —
  same posture as 27A/B/C); a Defold build-server compile pass is still
  required.
- HTML5 focus behavior is **stub-verified** (no browser on the certification
  host).
- No live backend exercised (`localhost:4100` offline posture); no commits made.
