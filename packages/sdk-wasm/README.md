# @musterbox/sdk-wasm

The MusterBox SDK's certified WebAssembly runtime for browsers. This package
contains the compiled `wasm32-unknown-unknown` release binary plus the
`wasm-bindgen` ES module glue generated with `--target web`.

**This package is generated.** Do not edit `lib/` by hand. Regenerate it with:

```sh
bash scripts/build-wasm.sh
```

## Contents

| File | Description |
|---|---|
| `lib/musterbox_wasm.js` | ES module glue (default export is the async `init(moduleOrPath)` loader) |
| `lib/musterbox_wasm_bg.wasm` | The compiled runtime binary (ADR-085 certified) |
| `lib/musterbox_wasm.d.ts` | Generated TypeScript declarations for the raw 13-export surface |

## Raw exports (frozen ABI — see `scripts/check-wasm-exports.mjs`)

`version`, `init(configJson)`, `start`, `authenticate(identifier, password)`,
`refresh`, `logout`, `submit_event(kind, payloadJson)`, `tick`,
`poll_events(maximum)`, `get_status`, `get_diagnostics`, `shutdown`, `flush`.

Every JSON-returning call resolves to a **string** of JSON; errors are thrown
as strings of `{ "code": "...", "message": "..." }`.

## Usage

```js
import initWasm, * as wasm from '@musterbox/sdk-wasm';
await initWasm();
wasm.init(JSON.stringify({ gameId: 'game-1' }));
wasm.start();
```

You normally do not touch this package directly — use
[`@musterbox/sdk-js`](../sdk-js) for a typed, camelCase wrapper.
