# @musterbox/sdk-js

Thin, behaviour-free JavaScript wrapper around the MusterBox SDK's certified
WebAssembly runtime (`@musterbox/sdk-wasm`). All validation, session, transport
and event logic lives in the Rust runtime; this package only maps the raw
JSON-string wasm surface onto a typed, camelCase class API.

## Install

```sh
npm install @musterbox/sdk-js
```

This pulls in `@musterbox/sdk-wasm` (the compiled `.wasm` + glue).

## Usage

```js
import { createMusterBox } from '@musterbox/sdk-js';

const box = await createMusterBox({
  gameId: 'game-1',
  environment: 'sandbox',
  credentialStore: 'localStorage',
});

box.start();
await box.authenticate('player@example.com', 'hunter2');

box.submitEvent('score', { points: 10 });
box.tick();

const events = box.pollEvents(10); // [{ deliveryClass, emittedAtMs, event }]
console.log(box.getStatus());
box.shutdown();
```

## API

| Method | Returns | Notes |
|---|---|---|
| `await init()` | `RuntimeStatus` | Loads WASM + initializes runtime (idempotent) |
| `start()` | `RuntimeStatus` | Start the manual-mode runtime |
| `await authenticate(identifier, password)` | `SessionInfo` | Async — talks to the backend |
| `await refresh()` | `RuntimeStatus` | Rotate credentials via stored refresh token |
| `await logout()` | `RuntimeStatus` | Server revocation + local cleanup |
| `submitEvent(kind, payload)` | `{ accepted: true }` | `payload` object or JSON string |
| `tick()` | `TickResult` | Advance the manual-mode runtime |
| `pollEvents(maximum = 10)` | `SdkEvent[]` | Drain emitted events (max 256) |
| `getStatus()` | `RuntimeStatus` | Live runtime status |
| `getDiagnostics()` | `Diagnostics` | Runtime diagnostics snapshot |
| `await flush()` | `void` | Drain pending JS-executor async work (tests) |
| `shutdown()` | `void` | Graceful shutdown; resets the page singleton |

Errors are thrown as `MusterBoxError` with a stable machine-readable `code`.

## Runtime constraints

- One `MusterBox` per page (the Rust runtime is a module-level singleton).
  `shutdown()` releases it so a fresh runtime can be created.
- The runtime runs in manual mode: submit → `tick()` → `pollEvents()`.
- `authenticate`/`refresh`/`logout` require a reachable backend and are the only
  network-touching calls (SDK network boundary, ADR-081/083).

## TypeScript

Use [`@musterbox/sdk-ts`](../sdk-ts), which re-exports this package with full
static types.
