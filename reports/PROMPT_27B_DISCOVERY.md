# PROMPT 27B — Defold Runtime & Gameplay Integration — Discovery & Gap Analysis

**Status:** Complete (gaps G1–G14 identified; G15 documented as out-of-scope)
**Date:** 2026-08-04
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`

---

## 1. Certified SDK surface (audited)

The complete certified MusterBox SDK surface, verified against three
authoritative sources, is **fully relayed** by the current Defold adapter:

| Source | Surface |
|---|---|
| C ABI 1.2.0 (`include/musterbox_ffi.h`) | 23 symbols: `create`, `start`, `shutdown`, `destroy`, `authenticate`, `logout`, `refresh_session`, `get_session_status`, `submit_event`, `poll_events`, `poll_event`, `tick`, `purchase_request/verify/report`, `get_status`, `get_diagnostics`, `check_environment_integrity`, `abi_version`, `sdk_version`, `protocol_version`, `string_free`, `buffer_free` |
| wasm runtime (`crates/musterbox-wasm/src/api.rs`) | `version`, `init`, `start`, `authenticate`, `refresh`, `logout`, `submit_event`, `tick`, `poll_events`, `get_status`, `get_diagnostics`, `shutdown`, `flush` |
| certified web facade (`packages/sdk-js`, Cocos build template `window.MusterBoxWeb`) | `create`, `start`, `submitEvent`, `tick`, `pollEvents`, `getStatus`, `getDiagnostics`, `authenticate`, `refresh`, `logout`, `flush`, `shutdown` |

The adapter relays 20 of 23 ABI symbols as Lua functions (the two memory-owner
helpers `string_free`/`buffer_free` are invoked internally by the bridge; the
singular `poll_event` convenience is deliberately not relayed — batch
`poll_events` is used).

## 2. Certified event surface

The wasm runtime emits a closed set of SDK events (`crates/musterbox-wasm/src/runtime.rs`):

`sdk-starting`, `sdk-started`, `configuration-accepted`, `sdk-stopping`,
`sdk-stopped`, `session-opened`, `session-refreshed`, `session-closed`,
`session-logout-failed`, `event-queued`, `command-processed`, `timer-executed`.

The Defold adapter forwards these verbatim (plus its own web-bridged
`authenticated` / `auth-failed` / `logged-out` outbox events).

## 3. Runtime integration model (Defold)

- Native builds: `dmExtension` lifecycle (`AppInitialize → Initialize → Update
  (per frame) → OnEvent → Finalize → AppFinalize`); Lua module registered in
  `Initialize`; events drained once per frame from the `Update` hook into
  `musterbox._drain()` (a Lua call). FFI is main-thread only; the SDK runs its
  own background runtime after `start`.
- HTML5: no wasm32 C ABI library; Lua routes through the `html5` module →
  `js/musterbox_web.js` → the certified `window.MusterBoxWeb` facade. The
  extension registers no-op stubs (`MUSTERBOX_DEFOLD_WEB_ONLY`); async
  results land in a JS outbox drained via `_poll_web_outbox()`.
- Lua 5.1 / LuaJIT 2.1 semantics throughout (no `#` on tables with holes, no
  `table.unpack`, no `goto`, etc.).

## 4. Gaps

### G1 — `dmExtension::OnEvent` signature is the legacy API (compile/UB risk)
`musterbox_defold.cpp:486` declares
`dmExtension::Result OnEventMusterBox(dmExtension::Params*)` (1 arg, returns
`Result`). Modern Defold SDK defines `FExtensionOnEvent` as
`void (*)(ExtensionParams*, const ExtensionEvent*)` and `DM_DECLARE_EXTENSION`
C-casts the callback — so the 27A code compiles but the engine calls it with
two arguments, which is undefined behavior. **Fix:** adopt the two-arg void
signature and handle `EXTENSION_EVENT_ID_ACTIVATEAPP / DEACTIVATEAPP /
ICONIFYAPP / DEICONIFYAPP / ENGINE_INITIALIZED / ENGINE_DELETE` (verified
against `defold/engine/extension/src/dmsdk/extension/extension.h`, dev).

### G2 — Web `check_environment_integrity` calls a non-existent facade method
`js/musterbox_web.js:125` calls `window.MusterBoxWeb.checkEnvironmentIntegrity()`,
which does not exist on the certified facade (verified against `packages/sdk-js`
and the Cocos build template). It throws inside `html5.run`. **Fix:** return
`nil, "check_environment_integrity is not available on the HTML5 runtime"`
(ADR-089 posture) and drop the dead JS function.

### G3 — Web sync path is not error-guarded
`web_sync`/`web_run` (`lua/musterbox.lua:43,88`) are not `pcall`-protected; a
missing facade or a JS exception raises a Lua error out of `create`/`start`/
`shutdown`/`logout`/`refresh`. **Fix:** guard `html5.run`, return
`(ok, value, err)`; `create` reports the failure instead of always returning
`true`.

### G4 — No lifecycle state machine
The Lua layer tracks a single `created` boolean. There is no protection against
duplicate `create`, `destroy` before `create`, `start` in invalid states, or
double `destroy`; `created` is set only after the web outbox resolves. **Fix:**
adapter lifecycle state machine mirroring the certified lifecycle
`none → created → started → stopped → destroyed`, with transition guards and a
`get_lifecycle()` observer. (Lifecycle wiring is adapter-owned per ADR-094.)

### G5 — Non-deterministic callback dispatch
The event registry is `tag → { [callback] = true }`; `pairs()` iteration order
is arbitrary, so multi-listener dispatch order is non-deterministic. **Fix:**
insertion-ordered per-tag callback list with O(1) `off` and duplicate
registration dedupe; count callback errors in scheduler stats.

### G6 — No runtime scheduler
Polling is fixed at 64 events every frame with no configurable interval, frame
budget, idle optimization, or observability. **Fix:** configurable poll
interval, `max_events_per_frame` frame budget, idle skip when not
created/started, and scheduler stats (polls, dispatched, callback errors,
dropped, last poll delta). Scheduler never blocks the frame loop (bounded
dispatch per call; remainder stays in the SDK queue).

### G7 — Web outbox drains one entry per call
`_poll_web_outbox` returns after a single entry; several async completions in
one frame spread over frames. **Fix:** drain the full outbox per call.

### G8 — No app suspend/resume handling
On mobile, suspend/resume should pause/resume event draining (pure adapter
scheduling). **Fix:** in the fixed `OnEvent`, pause the drain scheduler on
`DEACTIVATEAPP`/`ICONIFYAPP`, resume + drain on `ACTIVATEAPP`/`DEICONIFYAPP`.
SDK runtime state remains SDK-owned — no new ABI calls are invented.

### G9 — Lua API surface gaps
Missing `*_or_throw` variants for most result-returning calls; no
`get_lifecycle()`, no scheduler API. **Fix:** add
`start_or_throw`, `shutdown_or_throw`, `logout_or_throw`,
`refresh_session_or_throw`, `get_session_status_or_throw`, `purchase_*_or_throw`,
`get_status_or_throw`, `get_diagnostics_or_throw`,
`check_environment_integrity_or_throw`, `tick_or_throw`, plus
`get_lifecycle()`, `set_poll_interval_ms()`, `set_max_events_per_frame()`,
`get_scheduler_stats()`.

### G10 — Test harness covers the happy path only
No lifecycle-transition, event-ordering, dedupe, large-queue, malformed-JSON,
rapid init/shutdown stress, or scheduler tests. **Fix:** expand `run_tests.lua`
(both backends).

### G11 — No performance harness
No measurements of dispatch throughput, poll cost, or Lua allocations.
**Fix:** `tests/perf.lua` micro-benchmark feeding the certification report.

### G12 — Samples miss runtime + gameplay patterns
Existing samples cover basic/auth/events/purchases. No runtime-lifecycle sample
and no gameplay sample (login flow → matchmaking/tournament/achievement event
submission through the certified event plane). **Fix:** add
`examples/defold-runtime/` and `examples/defold-gameplay/`.

### G13 — Documentation gaps
`DEPLOYMENT.md` and `BEST_PRACTICES.md` missing; ARCHITECTURE / EVENTS /
API_REFERENCE / KNOWN_LIMITATIONS need lifecycle + scheduler coverage.
**Fix:** add/update docs.

### G14 — Certification artifacts missing
No `ADR-095`, no production certification report, compatibility matrix still
says "27A foundation". **Fix:** add ADR-095, write the 27B report, promote the
matrix row to production.

## 5. Out-of-scope (boundary-respecting)

### G15 — Wallet / Tournament / Match / Presence / Notification APIs
The certified SDK exposes **no** such APIs (C ABI = 23 symbols; wasm facade
verified above). Exposing them would require adapter-owned implementations,
which ADR-094 forbids. Production games express these as **gameplay events**
through the certified `submit_event` event plane (matchmaking-queued,
tournament-started, achievement-unlocked, …). Documented as a known limitation,
not fabricated.

---

## 6. Validation posture

No Defold SDK toolchain on this host (pre-existing). C++ changes are validated
structurally against the verified `dmsdk` headers (signatures, enum names);
all Lua-layer changes are validated by the LuaJIT 2.1 harness (native + HTML5
backends) plus the existing repo gates (boundary scan, ABI symbols, secrets,
packaging, checksums).
