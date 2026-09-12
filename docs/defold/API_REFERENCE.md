# MusterBox Defold — API Reference

`require("musterbox")` exposes the full adapter surface. Every function runs on
both backends (native C ABI relay / HTML5 facade) unless noted. Plain calls
return the **result** or **nil + err**; `*_or_throw` variants raise on failure.

## Lifecycle

The adapter owns a lifecycle state machine mirroring the certified SDK:
`none → created → started → stopped → destroyed`. Duplicate `create`, double
`destroy`, and invalid transitions are rejected with `(false, err)`. Observe the
current state with `get_lifecycle()`.

### `musterbox.get_lifecycle() -> string`
Current state: `"none" | "created" | "started" | "stopped" | "destroyed"`.

### `musterbox.create(config) -> ok, err`
Create the SDK from a config **table** or raw **JSON string**. Returns `true`
on success. The config must use the certified shape
`{ schema_version = 1, game = { game_id = "..." } }` (see `CONFIGURATION.md`);
the legacy top-level `game_id` layout is rejected with an actionable error.
Also rejected with `(false, err)` if the runtime is already created (state is
not `none`).

### `musterbox.start() -> ok, err`
Start the SDK background runtime (threaded mode). Valid from `created` and
`stopped`. Rejected if not created, already started, or destroyed.

### `musterbox.shutdown(mode) -> ok, err`
Shut the runtime down. `mode`: `0` = Graceful (default), `1` = Immediate.
Valid from `created` and `started`; transitions to `stopped`. Rejected when not
created or already stopped.

### `musterbox.destroy() -> ok, err`
Destroy the SDK handle and free owned memory. Transitions to `destroyed`.
Rejected before `create` and after a previous `destroy`.

### `musterbox.create_or_throw(config)`
### `musterbox.start_or_throw()`
### `musterbox.shutdown_or_throw(mode)`
The plain calls with a raise-on-failure variant.

### `musterbox.reset() -> ok`
Reset the adapter to a pristine `none` state for collection reload / runtime
restart. Tears down an existing runtime (existing ABI calls only), clears the
event + app-event registries, scheduler state, deferred work and diagnostics
counters. Registered `on_error` handlers are kept (they are configuration, not
session state). Safe to call at any time, including before `create`.

## Application lifecycle observability

An adapter-owned lifecycle channel, distinct from the SDK event registry:
listeners observe suspend/resume/focus transitions so game code can react
(flush UI state, gate matchmaking, pause animations) without touching SDK
state. This is pure wiring — the adapter never pauses the SDK runtime.

### `musterbox.on_app_event(callback) -> callback | nil, err`
Register a listener for application-lifecycle transitions. The callback
receives one event table: `{ type = "suspended"|"resumed"|"focus-lost"|
"focus-gained", timestamp_ms = n, lifecycle = <adapter state> }`.

### `musterbox.off_app_event(callback)`
Remove a listener registered with `on_app_event`.

### `musterbox.get_app_event_count() -> number`
Total lifecycle transitions observed by the adapter (read-only). Per-type
counters are available in `get_snapshot()`.

### `musterbox._notify_lifecycle(kind)` — internal
Adapter hook used by the native extension's `OnEvent` hook (`suspended` /
`resumed`) and the HTML5 focus helpers (`focus-lost` / `focus-gained`).
Ignored for unknown kinds.

### `musterbox._on_focus_lost()` / `_on_focus_gained()` — HTML5 helpers
Call from the game's `window.set_listener` handler. `_on_focus_lost` pauses the
drain and dispatches `focus-lost`; `_on_focus_gained` resumes the drain,
dispatches `focus-gained`, and drains once so events queued while unfocused are
delivered immediately. On native builds the extension's `OnEvent` hook already
handles suspend/resume, so these are optional.

## Authentication

### `musterbox.authenticate(identifier, password) -> session_id | nil, err`
Authenticate. Returns the session id string, or `nil + err`. On HTML5 this is
**async** — returns `nil` immediately and resolves via `authenticated` /
`auth-failed` events (drain `_poll_web_outbox()`).

### `musterbox.authenticate_or_throw(identifier, password) -> session_id`

### `musterbox.logout() -> ok, err`
### `musterbox.logout_or_throw()`

### `musterbox.refresh_session() -> table | nil, err`
Returns `{ refreshed = bool }` on native. On HTML5 the certified facade is
asynchronous — returns `nil` immediately and resolves via the `refreshed` event
(drain `_poll_web_outbox()`).
### `musterbox.refresh_session_or_throw() -> table`
Native: raises on failure. On HTML5 it returns `nil` without raising (async
convention, like `authenticate_or_throw`).

### `musterbox.get_session_status() -> table | nil, err`
Returns `{ authenticated, has_valid_token, game_id, session_id }` on native.
On HTML5 the adapter projects the flat shape from the runtime status:
`authenticated` (boolean), `session_id`, `game_id`. The `has_valid_token` field
is native-only and is `nil` on HTML5.
### `musterbox.get_session_status_or_throw() -> table`

## Events

### `musterbox.submit_event(kind, payload) -> event_id | nil, err`
`payload` is a table (encoded to JSON) or JSON string. Returns the event id
string on native. On HTML5 the certified facade returns
`{ accepted = true }` — no event id exists on the web runtime.

### `musterbox.submit_event_or_throw(kind, payload) -> event_id`

### `musterbox.on(tag, callback) -> callback | nil, err`
Register a callback for an SDK event tag. Callbacks receive one verbatim event
table: `{ type = tag, timestamp_ms = n, payload = {...} }`. Callbacks for a tag
fire in **registration order**; registering the same callback twice fires once.
Rejects non-string tags / non-function callbacks.

### `musterbox.off(tag, callback)`
Remove a callback. Remaining callbacks keep their registration order.

### `musterbox.poll_and_dispatch(now_ms?) -> count`
Drain the SDK event queue (up to the configured per-frame budget) and dispatch
to registered callbacks. Returns the number of events dispatched. Native builds
call this automatically each frame (`musterbox._drain`, which passes a monotonic
`now_ms` for poll-interval throttling); call it from `update()` on HTML5.

### `musterbox._drain`
Alias of `poll_and_dispatch`, invoked by the native extension `Update` hook.

### `musterbox._poll_web_outbox() -> entry | nil`
HTML5 only: drain **every** pending async create/authenticate/refresh/logout
result into the matching event. Returns the first entry drained, or `nil` when
empty.

## Scheduler

The adapter-owned event scheduler never blocks the frame loop: throttled or
paused events stay in the lossless SDK queue and are drained later.

### `musterbox.set_poll_interval_ms(ms) -> ok, err`
Minimum time between polls, in milliseconds. `0` = poll on every call
(default). Rejects negative values.

### `musterbox.set_max_events_per_frame(n) -> ok, err`
Maximum events dispatched per frame (default `64`). Rejects values `< 1`.

### `musterbox.set_scheduler_paused(paused) -> ok, err`
Pause/resume event draining. Events are never dropped while paused. Also
invoked by the native extension's app-lifecycle `OnEvent` hook (suspend →
pause, resume → drain). On HTML5 games should hook app focus with
`window.set_listener(WINDOW_EVENT_FOCUS_LOST/FOCUS_GAINED)` and call
`musterbox._set_scheduler_paused`; see `EVENTS.md` and `examples/defold-runtime/`.

### `musterbox.get_scheduler_stats() -> table`
Observability: `{ polls, dispatched, poll_failures, callback_errors,
last_poll_delta_ms, poll_interval_ms, max_events_per_frame, paused,
deferred_runs, deferred_pending, coalesced, drain_cost_ms,
effective_interval_ms, adaptive_enabled, adaptive_budget_ms,
idle_backoff_enabled, idle_backoff_ms, idle_empty_polls,
callback_time_total_ms, callback_time_max_ms }`. `last_poll_delta_ms` is
recorded when a poll interval and a monotonic clock are active.

### `musterbox.defer(callback, delay_ms) -> handle | nil, err`
Run `callback` on the main thread no earlier than `delay_ms` from now, at the
next poll that is due. Deferred callbacks are FIFO (registration order) and
share the per-frame event budget, so a single frame can never be flooded.
`delay_ms` defaults to `0`. Requires an active runtime and an unpaused
scheduler (same gate as event draining). Returns a numeric handle for
`cancel_deferred`.

### `musterbox.cancel_deferred(handle) -> ok`
Cancel a pending deferred callback by its handle. Returns `true` only if it was
still pending.

### `musterbox.get_pending_deferred() -> number`
Number of pending deferred callbacks (read-only).

### `musterbox.set_adaptive_polling(enabled, budget_ms?) -> ok, err`
Adaptive polling: when enabled, the adapter measures the real per-poll cost
(`os.clock`) and adjusts the effective poll interval to stay within
`budget_ms` per frame (default `2`), backing off when the drain exceeds the
budget and stepping back down when it comfortably fits. Opt-in; takes over the
poll interval while enabled. `budget_ms` must be `> 0` when provided.

### `musterbox.set_idle_backoff(enabled, max_idle_ms?) -> ok, err`
Idle backoff: after 3 consecutive polls that returned zero events, raise the
effective poll interval to `max_idle_ms` to save CPU on idle frames
(mobile/HTML5 battery). Events are never dropped — polling is just less
frequent while the queue is empty. Resets automatically the moment a poll
returns events. Opt-in; native Update-hook draining only.

### `musterbox.set_priority_tags(tags) -> ok, err`
Event prioritization: events whose `type` is in `tags` dispatch before all
others in a poll batch. Order within each group stays deterministic (batch
order). Pass an empty list to clear. Opt-in.

### `musterbox.set_event_coalescing(enabled, max_per_batch?) -> ok, err`
Event coalescing: when enabled, at most `max_per_batch` events of the same
type are dispatched per poll batch — the last ones are kept, earlier
duplicates are dropped and counted in `get_scheduler_stats().coalesced`.
Deterministic (batch order preserved); opt-in; default off preserves the
lossless FIFO guarantee.

### `musterbox.set_callback_timing(enabled) -> ok, err`
Per-callback timing: when enabled, every callback dispatch is measured with
`os.clock` and accumulated in `get_scheduler_stats().callback_time_total_ms` /
`callback_time_max_ms`. Default off so the hot path pays no timing cost.

### `musterbox._set_timebase(clock_fn)` — internal
Override the monotonic clock used for deferred scheduling (deterministic tests
only). Returns the previous clock function. Game code never touches this.

## Purchases (native only on web)

### `musterbox.purchase_request(request) -> table | nil, err`
### `musterbox.purchase_verify(verify) -> table | nil, err`
### `musterbox.purchase_report(report) -> table | nil, err`
### `musterbox.purchase_request_or_throw(request) -> table`
### `musterbox.purchase_verify_or_throw(verify) -> table`
### `musterbox.purchase_report_or_throw(report) -> table`
`request`/`verify`/`report` are tables or JSON strings. On HTML5 all three
return `nil, "purchases are not available on the HTML5 runtime"`.

## Status & diagnostics

### `musterbox.get_status() -> table | nil, err`
### `musterbox.get_status_or_throw() -> table`
### `musterbox.get_diagnostics() -> table | nil, err`
### `musterbox.get_diagnostics_or_throw() -> table`
Redacted diagnostics (see `docs/security/REDACTION_POLICY.md`).

### `musterbox.check_environment_integrity() -> table | nil, err`
### `musterbox.check_environment_integrity_or_throw() -> table`
Native builds forward to the C ABI verbatim. **Not available on HTML5** — the
certified facade has no `checkEnvironmentIntegrity`, so it returns
`nil, "check_environment_integrity is not available on the HTML5 runtime"`.

### `musterbox.tick(max_commands, max_timers, max_elapsed_ms) -> table | nil, err`
### `musterbox.tick_or_throw(max_commands, max_timers, max_elapsed_ms) -> table`
Manual (host-driven) mode parity only — the adapter uses threaded mode.

### `musterbox.adapter_version() -> string`  → `"1.0.0"`
SemVer of the adapter itself, independent of the SDK's `sdk_version()`.

### `musterbox.get_snapshot() -> table`
Adapter-owned runtime snapshot (read-only + redacted, safe for support logs):
`{ adapter_version, runtime, lifecycle, uptime_ms, app_events, suspend_count,
resume_count, focus_lost_count, focus_gained_count, error_count, scheduler =
<get_scheduler_stats()>, deferred_pending }`. Never contains SDK-internal data
or secrets.

## Versions

### `musterbox.abi_version() -> number | nil`
Packed ABI version: `(major << 16) | (minor << 8) | patch` → `0x00010200`
for ABI 1.2.0. **Native only** — on HTML5 there is no C ABI boundary and the
certified facade exposes no ABI version, so this is `nil`.

### `musterbox.check_abi_compatibility() -> table`
ABI evolution readiness check. Returns `{ web = true }` on HTML5 (no C ABI
boundary); otherwise `{ compatible = bool, adapter_abi = "1.2.0",
sdk_abi = <packed>, message = str }` comparing the loaded SDK's ABI against
the ABI the adapter was built for. A mismatch logs a warning at `create()`
but never blocks: an older/newer ABI library may still satisfy the relayed
symbol contract, so the adapter degrades gracefully instead of crashing.

### `musterbox.validate_config(config) -> true | nil, err`
Developer tooling: validates the certified config shape
(`{ schema_version = 1, game = { game_id = "..." } }`) for a table or JSON
string **without any SDK call or runtime state**. Returns `true` on success or
`nil, err` with an actionable message. Safe to call before `create()` or from
build-time tooling.

### `musterbox.sdk_version() -> string`  → `"1.0.0"`
Native reports the C ABI SDK version; on HTML5 it reports the certified
runtime's `version` field.

### `musterbox.protocol_version() -> string`  → `"1.0"`
**Native only** — the certified HTML5 facade does not expose a protocol
version, so on web this is `""`.

## Error observability

### `musterbox.on_error(handler) -> handler | nil, err`
Register a global error handler called with `(message, context)` whenever the
adapter observes a failure. `context` is a table:
`{ source = "callback"|"web", event_type = <tag>, op = <web op> }`.

### `musterbox.off_error(handler)`
Remove a handler registered with `on_error`.

### `musterbox.get_error_count() -> number`
Total adapter-observed errors: throwing callbacks plus failed web async ops.

### `musterbox._log(severity, message)`
Internal logger. Uses Defold's `log` module (`error`/`warning`/`info`) when
available, otherwise `print` with a `[MusterBox]` prefix.

## Error conventions

| Call style | Success | Failure |
|---|---|---|
| Plain | result (string / table) | `nil, err` |
| Void (`start`/`logout`) | `true, nil` | `false, err` |
| `*_or_throw` | result | raises `error(err, 2)` |
| `create` | `true, nil` | `false, err` |

Lifecycle-transition calls (`create`/`start`/`shutdown`/`destroy`) return
`false, err` when a transition is invalid (duplicate init, double destroy,
before-create, already-started/stopped). Operational calls
(`authenticate`/`submit_event`/`tick`/`purchase_*`/`get_session_status`/
`check_environment_integrity`) return `nil, err` when the runtime has not been
created or has been destroyed. `get_status`/`get_diagnostics` and the version
getters are read-only queries and always attempt the backend.

On HTML5, `authenticate`, `logout`, and `refresh_session` are async: they return
`nil` (no error) and resolve through the drained outbox as
`authenticated`/`auth-failed`/`logged-out`/`refreshed` events; their
`*_or_throw` variants never raise on the web backend.

Event callback errors are caught, counted in scheduler stats, and reported to
`on_error` handlers — they never propagate.
