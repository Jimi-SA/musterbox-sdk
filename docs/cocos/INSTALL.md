# MusterBox Cocos — Installation

Applies to the **MusterBox** Cocos Creator adapter (`adapters/cocos/`,
`@musterbox/cocos`), SDK 1.0.0.

## Requirements

- **Cocos Creator 3.8.x** (web-desktop/WebGL targets; the certified runtime is
  a browser Wasm module, so Web/MiniGame targets that support ES modules +
  Wasm work, but this release is verified against **web-desktop**).
- **Node.js 20+** only if you build/test the adapter from the repository
  (`adapters/cocos/`). A published `@musterbox/cocos` package has no Node
  requirement at runtime.
- The **MusterBox certified JS SDK** (`@musterbox/sdk-js` +
  `@musterbox/sdk-wasm`). The adapter never ships these — they are embedded at
  page load by the **MusterBox build template** (see below). No npm packages
  are needed inside the Cocos project itself.

## 1. Install the adapter into your project

Cocos Creator compiles only a project's `assets/` directory and cannot resolve
npm packages at compile time, so the adapter is a **self-contained TypeScript
library** (no imports beyond the engine `cc` module). Two equivalent ways to
get it into a project:

**A. Published package** — copy the `dist/` output of `@musterbox/cocos` into
`assets/musterbox/` (or vendor it with your build pipeline) and import from
`./musterbox/index`.

**B. From this repository** — sync-copy the canonical sources:

```bash
bash adapters/cocos/scripts/sync-demo-lib.sh
# -> adapters/cocos/demo/assets/musterbox/  (the demo project's copy)
```

Then copy `adapters/cocos/demo/assets/musterbox/` into your project's
`assets/musterbox/`. The sources are engine-agnostic except for `MusterBox.ts`
(which imports `cc`).

## 2. Install the MusterBox build template

The runtime `window.MusterBoxWeb` facade is installed by a custom web build
template. Copy `adapters/cocos/demo/build-templates/` into your project root
(`build-templates/web-desktop/index.html`). The template:

1. Declares an import map from `@musterbox/sdk-js` / `@musterbox/sdk-wasm` to
   the certified package files you host (the demo serves them from
   `/packages/...`),
2. Loads the SDK and installs the `window.MusterBoxWeb` facade — the exact
   Layer-2 seam the adapter relays through (ADR-090).

Your build output must therefore serve the certified SDK at the URLs in the
import map (copy `packages/sdk-js/` + `packages/sdk-wasm/` next to the build,
or change the import map to your CDN/embed).

## 3. Build

In Cocos Creator: **Project → Build**, platform **web-desktop**, and confirm the
template is selected. Gate the artifacts (also performed by
`scripts/build-cocos-html5.sh`):

```bash
test -s build/web-desktop/index.html
rg 'MusterBoxWeb'        build/web-desktop/index.html   # facade installed
rg 'packages/sdk-js'     build/web-desktop/index.html   # importmap present
```

## 4. Verify

Run the Node test suite (from `adapters/cocos/`):

```bash
bash scripts/run-tests.sh
```

And run the real-browser integration gate — the adapter core against the
*certified* wasm in headless Chromium (import map + `window.MusterBoxWeb`
facade, the same seam the build template serves):

```bash
node adapters/cocos/scripts/browser-smoke.mjs
# -> RESULT=PASS when initialize -> start -> submit -> drain -> shutdown completes
```

## 5. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `MusterBoxWeb is missing — use the MusterBox build-template` | Built without the custom template, or the SDK failed to load (check the import map URLs) |
| `NOT_INITIALIZED` on `start()` | `await initialize()` first (lifecycle is guarded — see `docs/cocos/LIFECYCLE.md`) |
| `NOT_AVAILABLE` during discovery | Facade absent because the template's module script did not run (Wasm/CORS failure in the dev server) |

See `docs/cocos/QUICKSTART.md` for the first lifecycle.
