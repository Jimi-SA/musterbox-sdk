# MusterBox Cocos — Lifecycle

How the adapter and the certified runtime move through states, and the exact
rules the adapter enforces. The adapter holds only two local flags
(`ready`, `started`); every other state lives in the runtime and is read via
`getStatus()`.

## State machine

```
(unattached) -> initialize() -> running -> start() -> started
                                      \                     \
                                       -> shutdown() -> released
                                        (or logout() first)
```

`RuntimeStatus.state` (owned by the runtime): `uninitialized` → `starting` →
`running` (→ `degraded` if the backend connection degrades) → `stopping` →
`stopped`; `failed` on an unrecoverable error. Read it from `getStatus()`; the
adapter never infers it.

## Rules

### `initialize(config)` — async, idempotent while alive

- Loads the certified Wasm runtime and binds the config.
- **Idempotent:** calling again before `shutdown()` returns `getStatus()`
  without re-creating the runtime (only one live runtime exists per page).
- Rejects with `MusterBoxError` if the facade is absent (`NOT_AVAILABLE`).

### `start()` — sync, requires `initialize()`

- Flips the adapter's `started` flag; the runtime begins accepting commands.
- `tick()` (manual-mode advance) additionally requires `started` →
  `NOT_STARTED` otherwise.

### `authenticate` / `refresh` / `logout` — async (network)

- Blocking network work never runs on the Cocos main thread: these return
  Promises backed by the facade's async methods.
- Offline `authenticate` rejects with a typed `MusterBoxError` carrying the
  runtime's stable code (e.g. `transport-failed` / `backend-rejected`); handle
  it or the rejection propagates.

### `submitEvent` / `tick` / `pollEvents` / `getStatus` / `getDiagnostics` — sync

- Sync relay into the runtime's JSON boundary (manual-mode, polled — ADR-025).
- `submitEvent` enqueues and synchronously pushes an `event-queued` `SdkEvent`
  into the runtime outbox; a later drain/poll reads it.

### Per-frame event drain

- `MusterBox.update(dt)` drains the runtime outbox **once per frame** through
  `EventDispatcher`, forwarding each event to its `deliveryClass` bucket and
  `'*'`. Drained events are gone from the outbox — consume them via `on()`,
  **not** by calling `pollEvents()` after the frame (see BEST_PRACTICES).
- Bounded: each drain polls at most 10 events, so the main thread stays free.

### `shutdown()` — sync, idempotent, releases the singleton

- Gracefully stops the runtime and releases the page-level singleton, so a new
  `initialize()` can run later.
- Idempotent: a second call is a no-op.
- `onDestroy()` on the component calls it automatically — if the component is
  destroyed with an active runtime, the adapter warns and releases.

## One runtime per page

The certified SDK enforces a single live runtime per page. To start over, call
`shutdown()` first. The adapter does not track sessions/tokens/queues — if you
need to verify a clean teardown, snapshot `getDiagnostics()` before/after.
