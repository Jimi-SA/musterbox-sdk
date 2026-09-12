# PROMPT 27D — Defold Advanced Runtime Features & Engine Services — Discovery & Gap Analysis

**Status:** Complete (gaps G1–G12 identified; implementation plan in this document)
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`
**Scope:** advanced engine services for the production-certified Defold adapter
(27A/27B/27C) — lifecycle resilience, application state management, runtime
observability, advanced event scheduling, diagnostics, platform integration.
No SDK business logic; ADR-094/095/083/086, ABI 1.2.0.

---

## 1. Audit method

Every capability was audited against the current adapter surface —
`lua/musterbox.lua`, `src/musterbox_defold.cpp`, `js/musterbox_web.js`, the
Lua harness (`tests/`, 49 native + 20 HTML5), the perf harness, and all
`docs/defold/` files. "Certified" means implemented + tested; "partial" means
implemented but not observable/tested; "gap" means missing.

## 2. Capability matrix (Phase 1 audit)

| # | Capability | Status | Where / notes |
|---|---|---|---|
| L1 | Application pause/resume (native) | ✅ certified | `OnEventMusterBox` DEACTIVATEAPP/ICONIFYAPP → pause, ACTIVATEAPP/DEICONIFYAPP → resume + immediate drain |
| L2 | Focus gained/lost (native) | ⚠️ partial | Conflated into pause/resume; no distinct focus event reachable by game code |
| L3 | Background execution | ⚠️ partial | Adapter pauses drain; SDK queue stays lossless; no observable transition event for the game |
| L4 | Mobile lifecycle (Android/iOS) | ⚠️ partial | Native engine maps onPause/resignActive to the same extension events; no per-platform validation |
| L5 | HTML5 visibility/focus | ⚠️ partial | `window.set_listener(WINDOW_EVENT_FOCUS_*)` documented as game-side; adapter installs no listener (single-listener API) and has no visibilitychange bridge |
| L6 | Collection reload | ❌ gap | No reset/recovery path; a reloaded init() calling create() again gets "already created" |
| L7 | Hot-reload behaviour | ⚠️ partial | Module cached in `package.loaded`; survives script hot reload; undocumented |
| L8 | Extension restart / engine shutdown | ✅ certified | `AppFinalizeMusterBox` shuts down + destroys the handle; fresh Lua VM on next launch |
| L9 | Runtime persistence | ✅ certified | SDK owns storage (ADR-089); adapter keeps no session state; queued events lossless across suspension |
| L10 | Diagnostics lifecycle | ⚠️ partial | `get_status`/`get_diagnostics` (SDK) relayed; no adapter-level snapshot/health/telemetry |
| S1 | Frame-budget polling | ✅ certified | `set_max_events_per_frame` (default 64), lossless |
| S2 | Poll interval | ✅ certified | `set_poll_interval_ms`, monotonic throttling |
| S3 | Idle polling | ⚠️ partial | Polls every frame at interval 0; no idle backoff to save CPU |
| S4 | Adaptive polling | ❌ gap | No cost-based interval adjustment |
| S5 | Deferred events | ❌ gap | No adapter-owned delayed dispatch |
| S6 | Scheduled callbacks | ❌ gap | No main-thread delayed callback/timer surface |
| S7 | Event prioritization | ❌ gap | Strict FIFO per tag only |
| S8 | Event coalescing | ❌ gap | No opt-in burst coalescing |
| D1 | Scheduler statistics | ✅ certified | polls/dispatched/failures/errors/last_poll_delta_ms |
| D2 | Runtime statistics / throughput | ❌ gap | No dispatched-rate, uptime, drain-cost accounting |
| D3 | Callback timing | ❌ gap | No per-callback/dispatch timing |
| D4 | Polling latency | ⚠️ partial | `last_poll_delta_ms` only; no avg/max |
| D5 | Runtime health | ❌ gap | No derived health state |
| D6 | Diagnostics snapshot | ❌ gap | No JSON-encodable adapter snapshot |
| D7 | Adapter version reporting | ❌ gap | No `adapter_version()` |
| P1 | Platform lifecycle wiring (native) | ✅ certified | One OnEvent switch for all native targets (compile-gated) |
| P2 | Platform-specific validation | ❌ gap | No per-platform doc/tests (desktop/mobile/HTML5) |
| R1 | Repeated init/shutdown | ✅ certified | 1000 create/start/shutdown/destroy cycles (27C) |
| R2 | Repeated suspend/resume | ❌ gap | No stress suite |
| R3 | Rapid collection reload / re-init | ❌ gap | No reset-cycle stress |
| R4 | Callback failure isolation | ✅ certified | Snapshot dispatch, throwing callbacks isolated + counted |
| R5 | Runtime interruptions | ⚠️ partial | Poll failures counted; no recovery assertion |
| R6 | HTML5 page-visibility cycles | ❌ gap | No visibility stress |
| R7 | Long-running sessions | ❌ gap | No soak test |
| M1 | Scheduler overhead (new features) | ❌ gap | Not measured |
| M2 | Callback latency | ❌ gap | Not measured |
| M3 | Diagnostics overhead | ❌ gap | Not measured |
| M4 | Runtime allocations | ❌ gap | Not measured |
| M5 | HTML5 / mobile overhead | ⚠️ partial | Stub-based only; real device not available (offline posture) |

## 3. Findings

- **G1 — no adapter-owned lifecycle observability (L2/L3).** Game code cannot
  observe suspend/resume/focus transitions; the pause flag is invisible.
- **G2 — no reset/recovery path (L6).** Collection reload / runtime restart
  leaves the adapter stuck in its current state machine state; no documented
  re-init pattern beyond manual destroy→create.
- **G3 — HTML5 lifecycle wiring is game-side only (L5).** The adapter cannot
  install `window.set_listener` without clobbering the game's single listener;
  it should expose the hook functions the game's listener calls and document
  the pattern.
- **G4 — no deferred/scheduled surface (S5/S6).** Games must hand-roll main-
  thread timers for delayed SDK actions.
- **G5 — no adaptive/idle polling (S3/S4).** Frame cost is fixed by budget,
  not tuned by actual cost; mobile/HTML5 burn CPU polling an empty queue.
- **G6 — no prioritization/coalescing (S7/S8).** No way to elevate
  latency-sensitive SDK events or bound burst fan-out (opt-in).
- **G7 — diagnostics gaps (D2–D7).** No throughput, uptime, drain cost,
  callback timing, derived health, snapshot, or adapter version.
- **G8 — resilience gaps (R2/R3/R6/R7).** Suspend/resume, reload, visibility,
  and soak cycles are untested.
- **G9 — perf gaps (M1–M4).** No measurements for the new scheduling
  features, callback latency, diagnostics cost, or allocations.
- **G10 — platform validation gap (P2).** Per-platform lifecycle behaviour is
  documented nowhere beyond the C++ switch.
- **G11 — diagnostics read-only guarantee.** Adapter diagnostics must expose no
  internal SDK details (redaction posture) — new surface must be guarded.
- **G12 — determinism guarantee.** Any scheduling change (priority, coalescing,
  deferred) must keep deterministic ordering and stay opt-in so the default
  path stays lossless FIFO.

## 4. Implementation plan (Phases 2–9)

| Phase | Deliverables |
|---|---|
| 2 — Lifecycle | Adapter-owned app-event surface (`on_app_event`/`off_app_event`/`_notify_lifecycle` + `_on_focus_lost`/`_on_focus_gained` for HTML5); native `OnEvent` extension to notify distinct `suspended`/`resumed`; `reset()` for collection reload / runtime restart; lifecycle counters; docs |
| 3 — Scheduling | `defer`/`cancel_deferred`/`get_pending_deferred` (frame-budget aware, FIFO); `set_adaptive_polling` (cost-based interval); `set_idle_backoff` (empty-queue backoff); `set_priority_tags` (stable partition); `set_event_coalescing` (opt-in, bounded) |
| 4 — Diagnostics | `adapter_version()`; `get_runtime_diagnostics()` (read-only snapshot: health, throughput, uptime, drain cost, callback timing, poll latency avg/max, scheduler stats, error count); extended `get_scheduler_stats()` |
| 5 — Platform | Per-platform matrix doc (desktop/mobile/HTML5 lifecycle mapping + engine constraints); simulated platform event tests |
| 6 — Resilience | Suspend/resume × N, reset/reload × N, visibility cycles, callback-failure storms, soak; all automated |
| 7 — Performance | Extended `perf.lua` + `perf_regression.lua` with generous thresholds |
| 8 — Samples | `defold-lifecycle`, `defold-diagnostics`, `defold-scheduler`, `defold-recovery` |
| 9 — Certification tests | Lifecycle/scheduler/diagnostics/recovery/HTML5/stress/perf suites integrated into the harness + CI `defold` job |
| 10 — Certification | Full gate + `PROMPT_27D_ADVANCED_RUNTIME_CERTIFICATION_REPORT.md` + ADR-096 + CHANGELOG |

## 5. Constraints (carried from the brief)

- No SDK business logic: everything new is adapter-owned wiring/scheduling/
  telemetry only. The SDK remains the single source of truth (ADR-094/095).
- Scheduling defaults must preserve the certified lossless FIFO path; new
  features are opt-in and deterministic.
- Diagnostics are read-only and must not leak SDK internals (redaction).
- C++ edits are contract-level verified only (no Defold toolchain on host —
  same posture as 27A/B/C).
- HTML5 real-browser behaviour is stub-verified only (no browser on host).
- No live backend (`localhost:4100`) — offline posture.
