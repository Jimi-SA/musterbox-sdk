# ADR-095: Defold Runtime Integration & Event Pipeline

## Status

Accepted

## Context

PROMPT 27A certified the Defold thin adapter at the foundation level (ABI
relay, 23-symbol C ABI, ABI 1.2.0, boundary scan clean). PROMPT 27B must turn
that relay into a production runtime: a lifecycle state machine, a lossless
event scheduler, complete Lua API surface, gameplay samples, and expanded
validation.

Three design tensions needed resolution:

1. **Who owns the event pipeline?** The certified C ABI exposes a batch
   `poll_events` surface and a threaded runtime. Engine callbacks from SDK
   threads are forbidden (ADR-025). The adapter therefore owns a Lua-side
   drain + dispatch, and an adapter-owned scheduler to bound frame cost.
2. **How is the native lifecycle signaled?** Modern Defold extensions receive
   app-focus events through `dmExtension::OnEvent` with a two-argument
   signature (`dmExtension::Params*`, `const dmExtension::Event*`). The
   original one-argument callback compiled but the engine called it with two
   arguments — undefined behavior (genuine bug, fixed in 27B).
3. **How far may the Lua layer go?** The hard constraint is ADR-094: the
   adapter is a presentation-only relay with zero business logic. Game concepts
   with no SDK API (matchmaking, tournament, achievements) must appear only as
   game-side `submit_event` kinds.

## Decision

The Lua module owns a **lifecycle state machine** and a **scheduler**, both
thin and observable, with the certified SDK as the single source of truth:

1. **Lifecycle state machine.** `none → created → started → stopped →
   destroyed`, observable via `get_lifecycle()`. Duplicate `create`, double
   `destroy`, `destroy`-before-`create`, `start` without `create`, `start`
   after `start`, and `start` after `destroy` are rejected with exact error
   strings. Web async `create` failure reverts to `none`. The SDK's own
   lifecycle is never touched by the adapter — the state machine guards the
   relay surface only.
2. **Lossless event scheduler.** Lua-side, never blocking the frame loop.
   Poll interval (`0` = every call), per-frame budget (`max_events_per_frame`,
   default 64, lossless — excess events drain next frame), and a pause flag.
   Dispatch is deterministic: per-tag callback lists fire in registration
   order, deduped, snapshotted for safe mid-list `off`, with throwing
   callbacks isolated and counted in `get_scheduler_stats().callback_errors`.
3. **Monotonic clock.** The native `Update` hook passes a monotonic
   `now_ms` (`dmTime::GetMonotonicTime`, `emscripten_get_now` on Emscripten)
   so poll-interval throttling is frame-rate independent.
4. **Native focus handling.** `OnEventMusterBox` uses the modern two-argument
   signature, mapping DEACTIVATEAPP/ICONIFYAPP → pause the scheduler and
   ACTIVATEAPP/DEICONIFYAPP → resume + immediate drain. HTML5 games wire
   `set_scheduler_paused` from `sys.set_listener`. The SDK runtime is never
   paused — only the drain.
5. **HTML5 parity posture.** `purchase_*` and `check_environment_integrity`
   return `"not available on the HTML5 runtime"` (the certified facade has no
   such methods — matches the ADR-089 purchases posture). Web `authenticate`
   is async and resolves through a fully-drained outbox into
   `authenticated`/`auth-failed`/`logged-out`/`refreshed` events.
6. **Out-of-scope surface.** Matchmaking, tournament, achievements, presence,
   wallet, and notifications are **not** adapter features — no such SDK APIs
   exist (23-symbol ABI verified). They are expressed as game-side
   `submit_event` kinds only (see `examples/defold-gameplay/`).

## Consequences

### Positive

- Frame-loop safety: the scheduler never blocks and never drops events.
- Deterministic, observable, testable event pipeline (40/40 native, 16/16 web
  harness tests; perf harness: idle poll ~0.8µs/frame, 100-listener fan-out
  ~13.1M evt/s, 50k-queue drain at 64/frame ~38.4k evt/s).
- The ABI-relay boundary is preserved: all additions are Lua-side adapter
  bookkeeping; the certified C ABI and facade are called verbatim.

### Negative

- HTML5 loses two certified surfaces by facade reality
  (`checkEnvironmentIntegrity`, purchases) — parity with Cocos, documented as
  known limitations.
- Defold C++ bridge remains contract-level verified (no Defold toolchain on
  this host); the full compile pass requires the Defold build server, same
  posture as 27A.

### Mitigations

- Exact error strings are asserted by the harness so contract drift is caught
  in-repo.
- The scheduler design is simple enough to be fully covered by the Lua harness
  (budget, interval, pause, ordering, isolation).
