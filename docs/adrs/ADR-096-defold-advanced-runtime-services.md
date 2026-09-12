# ADR-096: Defold Advanced Runtime Services & Engine Services

## Status

Accepted

## Context

PROMPT 27B/27C certified the Defold adapter's runtime (lifecycle state machine,
lossless event scheduler, error observability, HTML5 parity, reproducible
packaging). PROMPT 27D must add advanced engine services — application-lifecycle
resilience, observability, advanced scheduling, diagnostics, and platform
validation — without changing the thin-relay architecture (ADR-094/095) and
without revisiting the 27C-certified runtime/packaging/docs.

Discovery (PROMPT_27D_DISCOVERY.md) found twelve gaps (G1–G12): no lifecycle
observability, no reset/recovery for collection reload, HTML5 focus wiring
game-side only, no deferred/scheduled surface, no adaptive/idle polling, no
prioritization/coalescing, diagnostics gaps, untested resilience, perf gaps, no
platform validation, and missing guarantees for read-only/redaction and
determinism.

Two design tensions needed resolution:

1. **Where does new capability live?** Every added capability must be
   adapter-owned wiring/scheduling/telemetry. No SDK business logic may be
   invented; the certified C ABI (23 symbols) and HTML5 facade are called
   verbatim or not at all.
2. **How is the game-facing lifecycle surface shaped?** The existing
   `_set_scheduler_paused(bool)` must keep its exact semantics (27B-certified
   contract with the native `OnEvent` hook). The new observability surface must
   be additive and distinct from the SDK event registry.

## Decision

Add adapter-owned engine services that are **opt-in** and **deterministic**;
defaults preserve the certified lossless FIFO drain path exactly (guarded by a
new perf-regression gate).

1. **Lifecycle observability (distinct from the SDK registry).**
   `on_app_event(cb)` / `off_app_event(cb)` observe `suspended` / `resumed` /
   `focus-lost` / `focus-gained`. The native `OnEventMusterBox` hook emits
   distinct `suspended` / `resumed` notifications to a new Lua
   `_notify_lifecycle` hook (pausing/resuming only the adapter drain — the SDK
   runtime stays SDK-owned, ADR-095). HTML5 games forward
   `window.set_listener(WINDOW_EVENT_FOCUS_*)` through `_on_focus_lost` /
   `_on_focus_gained` (pause + emit / resume + emit + drain-once). Read-only
   counters (`get_app_event_count`, per-type counts in `get_snapshot()`).
2. **Reset / recovery.** `reset()` returns the adapter to a pristine `none`
   state for collection reload / runtime restart: teardown via existing ABI
   calls only, clears event + app-event registries, scheduler state, deferred
   work and counters; `on_error` handlers are kept (configuration, not session
   state).
3. **Advanced scheduling (all opt-in).** `defer(cb, delay_ms)` /
   `cancel_deferred(handle)` / `get_pending_deferred()` — main-thread callbacks
   sharing the per-frame budget (a frame can never be flooded); FIFO by
   registration order, scheduled against a monotonic `os.clock` millisecond
   timebase. `set_priority_tags({...})` reorders each poll batch
   (priority types first, stable order within groups). `set_event_coalescing(
   true, n)` caps per-type per-batch dispatch keeping the last `n` (dropped
   duplicates counted) — opt-in, off keeps lossless FIFO. `set_adaptive_polling(
   true, budget_ms)` measures real drain cost and backs the effective interval
   off/on within a frame budget. `set_idle_backoff(true, max_idle_ms)` raises
   the effective interval after 3 consecutive empty polls and drops it back the
   instant work arrives (never drops events). `set_callback_timing(true)`
   accumulates per-callback `os.clock` cost.
4. **Diagnostics.** `adapter_version()` (SemVer) and `get_snapshot()` — a
   read-only, redacted adapter-telemetry table (lifecycle, uptime, app-event
   counters, scheduler stats, error count, deferred depth) that never contains
   SDK internals or secrets; `get_scheduler_stats()` extended with
   `effective_interval_ms`, `drain_cost_ms`, `idle_empty_polls`, deferred /
   coalescing / timing counters. `_set_timebase` is a test-only seam for
   deterministic deferred tests.
5. **Determinism & regression guarantee.** Ordering (registration order,
   stable per-group) and coalescing are deterministic; the perf-regression gate
   (`tests/perf_regression.lua`) asserts the default path stays within 2x of
   baseline and advanced features never break lossless counts.
6. **Samples.** Four advanced samples: `examples/defold-{lifecycle,deferred,
   battery,diagnostics}/` (a fifth, dashboard-style sample is deferred).

## Consequences

### Positive

- Engine services without architecture change: every addition is Lua-side
  adapter bookkeeping over the verbatim ABI/facade.
- Opt-in features preserve the 27B/27C-certified default path exactly.
- Lifecycle resilience and recovery become testable in-repo (reset storms,
  defer floods, focus storms) — 70 native + 22 HTML5 harness tests, perf
  regression gate green.

### Negative

- New API surface adds documentation and test surface to maintain.
- `os.clock` millisecond resolution is coarser than the engine monotonic clock
  on some platforms for deferred scheduling.
- HTML5 focus transitions remain game-wired (`window.set_listener`); the
  adapter provides helpers but cannot observe focus itself in web builds.

### Mitigations

- All new features are documented in `API_REFERENCE.md` and `PLATFORM_MATRIX.md`
  with per-platform verification levels; limitations are recorded in
  `KNOWN_LIMITATIONS.md`.
- Exact behavior is asserted by the harness (ordering, counters, lossless
  counts) so contract drift is caught in-repo.
- C++ changes (`OnEventMusterBox` notification) remain contract-level verified
  against the Lua hook they invoke, matching the 27A/B/C posture until a
  Defold build-server pass is available.
