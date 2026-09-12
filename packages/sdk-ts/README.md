# @musterbox/sdk-ts

The official TypeScript entrypoint for the MusterBox browser SDK. It
re-exports the `@musterbox/sdk-js` runtime together with its bundled TypeScript
declarations and adds a single `setup` convenience.

## Install

```sh
npm install @musterbox/sdk-ts
```

This pulls in `@musterbox/sdk-js` (runtime wrapper) and `@musterbox/sdk-wasm`
(the compiled WebAssembly module).

## Usage

```ts
import { setup, type MusterBox } from '@musterbox/sdk-ts';

const box: MusterBox = await setup({
  gameId: 'game-1',
  environment: 'sandbox',
  credentialStore: 'localStorage',
});

box.start();
await box.authenticate('player@example.com', 'hunter2');
box.submitEvent('score', { points: 10 });
box.tick();
const events = box.pollEvents(10);
box.shutdown();
```

## Exports

Everything from `@musterbox/sdk-js` (`MusterBox`, `MusterBoxError`,
`createMusterBox`, `SDK_NAME`, `SDK_VERSION`, type interfaces) plus:

| Export | Type |
|---|---|
| `setup(config)` | `Promise<MusterBox>` |

## Types

The public types are the canonical JSON boundary of the WebAssembly runtime:

- `MusterBoxConfig` — browser runtime configuration (camelCase of `WasmConfig`)
- `RuntimeStatus`, `HealthStatus`, `RuntimeState`
- `SessionInfo`, `SdkEvent`, `TickResult`, `Diagnostics`
- `MusterBoxError` (with stable `code`)
