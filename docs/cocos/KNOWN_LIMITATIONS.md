# MusterBox Cocos — Known Limitations

Current as of **release 1.0.0** (SDK 1.0.0, Cocos Creator 3.8.x, web-desktop
wasm facade). Each entry: scope, why it exists, and the path forward.

## 1. No in-editor validation in this audit environment

- **Scope:** Cocos Creator's editor cannot run headless in the certification
  environment, so the in-editor attachment/UI flow was not exercised. The adapter
  was validated through the unit harness and a real-browser integration gate
  (headless Chromium) that installs the exact `window.MusterBoxWeb` seam and the
  import map the build template serves — the same code path a built game uses.
- **Path:** open `adapters/cocos/demo/` in Cocos Creator 3.8.x and run once as
  part of GA validation; `scripts/build-cocos-html5.sh` then gates the artifacts
  (`MusterBoxWeb` + importmap present in the built `index.html`).

## 2. Web/wasm surface only; no native Cocos binding

- **Scope:** the adapter binds the web facade (ADR-090) and targets
  web-desktop/WebGL. There is no Cocos-specific native (iOS/Android/desktop)
  binding in this release, and there is **no purchase API on the web runtime** —
  the `cocos-purchases` sample documents the native C ABI 1.2.0 boundary rather
  than faking success.
- **Path:** a native adapter would link `musterbox-ffi` per platform (mirroring
  the Unreal/Unity adapters); purchases then map to the ABI 1.2.0 surface.

## 3. Live-backend e2e unavailable in the audit environment

- **Scope:** `musterbox-e2e` `registration_is_verifiable_via_keycloak` fails with
  Connection refused at `http://localhost:4100/api/v1/user/register` because the
  ADR-084 backend is not running here. This is environmental, not a Cocos
  regression; all 935 non-e2e workspace tests pass.
- **Path:** run the e2e suite with the backend + Keycloak up; the adapter itself
  has no backend tests to add (backend ownership is core-only, ADR-083).

## 4. Cocos artifact lags the 1.2.0 ABI surface

- **Scope:** the core C ABI is **1.2.0** (`musterbox-certification` PLAT-003
  asserts 1.2.0) and `dist/manifests/compatibility-manifest.json` reports
  `ffi_abi_version 1.2.0`, but the published Cocos artifact
  (`dist/cocos/musterbox-cocos-1.0.0.tgz`, `bridge.js`) is the 18-symbol 1.1.0
  web surface — no `refresh_session`/purchase relays (web runtime has no
  purchase API, ADR-090). ADR-089 documents that non-host release artifacts stay
  1.1.0 until the next pipeline build.
- **Path:** next release pipeline run rebuilds the Cocos package from source and
  regenerates the manifest/SBOM; the web facade then matches the 1.2.0 seam.

## 5. Browser platform floor

- **Scope:** certified on Chromium (headless shell 151, Playwright). The
  documented floor is ES2020 + Wasm (Chromium 89+, Firefox 108+, Safari 16.4+).
  In-app browsers on iOS/Android are not individually verified.
- **Path:** covered by the wasm/JS floor in `musterbox-certification`; add
  per-browser smoke in CI as needed.

## 6. Polling event model

- **Scope:** the SDK outbox is drained on the game thread each frame (ADR-025
  polling; callbacks across the seam are intentionally not used). A high event
  rate means per-event JSON parse on the game thread. `pollEvents(max)` is the
  explicit manual-drain escape hatch for batching.
- **Path:** keep per-tick event volume bounded; batch via `pollEvents`.

## 7. No editor plugin/panel

- **Scope:** Cocos Creator has no plugin concept used here; the adapter is a
  library + `Component` + build template. There is no in-editor diagnostics
  window (cf. the Unreal Tools → MusterBox panel).
- **Path:** add editor-extension UX only if integrators require it; runtime
  diagnostics are already available via `getDiagnostics()`.

## 8. Distribution is a tarball, not a registry package

- **Scope:** `@musterbox/cocos` ships as `dist/cocos/musterbox-cocos-1.0.0.tgz`
  (integrators copy `dist/` into `assets/musterbox/` or vendor it); it is not yet
  published to an npm registry.
- **Path:** publish to the registry once the release pipeline runs; the tarball
  layout is registry-ready (engine-agnostic sources + `cc`-shim typing).
