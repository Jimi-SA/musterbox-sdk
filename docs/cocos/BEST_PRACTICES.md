# MusterBox Cocos — Best Practices

## Attach to a persistent node

`MusterBox` is a `Component`; attach it to a node that lives for the whole game
session (the `Canvas`, or a node with `persistRootNode`). It hosts the lifecycle
manager and drains the outbox from `update()` — destroying it tears down the
runtime. Resolve it with
`this.node.getComponent(MusterBox) ?? this.node.addComponent(MusterBox)`.

## Consume events through `on()`, not manual polling

`MusterBox.update()` drains the runtime outbox once per frame, so events are
gone from the outbox by the time your `director_after_update` / next-frame code
runs. Register listeners:

```ts
const unsubscribe = sdk.on('*', (event) => this.handle(event));
// or per-class:
sdk.on('critical', (event) => this.handleCritical(event));
```

Unsubscribe when the owning component is disabled/destroyed. Prefer
`on('*')` once + a switch on `event.event` over many listeners.

## Keep the frame cheap

- The per-frame drain is bounded (10 events). If you poll manually, pass a
  small `maximum` and do it during your own component's `update`, **before**
  `MusterBox`'s update drains.
- Never run `await sdk.authenticate()` inside a render loop — it is already
  async/off-main-thread; just don't fan it out per frame. Cache the resulting
  `SessionInfo` on your side.

## Handle offline / rejection paths

`authenticate` (and `refresh`, `logout`) reject with typed `MusterBoxError`.
Every sample (`examples/cocos-basic/`, the demo) treats the offline rejection
as a first-class path: log it, continue the lifecycle, and let the runtime's
retry/heartbeat machinery drive reconnection. Do not wrap every call in
`try/catch` that swallows `INTERNAL` errors silently.

## Security and the boundary (non-negotiable)

The adapter is a **zero-business-logic relay** (ADR-081 Layer 3, ADR-090):

- No `fetch` / `XMLHttpRequest` / `WebSocket` / `sendBeacon` in game code
  paths to MusterBox — all networking lives in the certified runtime.
- Never put endpoint URLs, API keys, or purchase/pin tokens in
  `MusterBoxConfig` beyond `gameId`/`environment` (and optional base-URL
  overrides). `gameId` is public; credentials never belong in config.
- Do not read `window.MusterBoxWeb` internals. Treat it as opaque; the adapter
  already wraps it behind `isFacadeAvailable()` + the typed relay.
- The repository enforces this with `scripts/check-sdk-boundaries.sh` (section
  3b scans `adapters/cocos`) and `tests/boundary.test.ts`.

## Configuration

Set only what you need. Defaults (capacity, timeouts, refresh threshold,
skew grace) are runtime defaults; override them deliberately (e.g. a busy
action game may raise `eventQueueCapacity`). `environment` defaults to
`'sandbox'`. For a release build set `'production'` and host the build-template
import-map at real CDN URLs (see INSTALL).

## Testing

- Run the library test suite from `adapters/cocos/`:
  `bash scripts/run-tests.sh` (mock facade; no engine required).
- Typecheck the demo copy and the sample against the engine shim:
  `tsc -p <temp-tsconfig>` with `paths: { "cc": [cc-shim.d.ts] }`.
- After editing `adapters/cocos/src/`, re-run
  `scripts/sync-demo-lib.sh` and `scripts/run-tests.sh`.
