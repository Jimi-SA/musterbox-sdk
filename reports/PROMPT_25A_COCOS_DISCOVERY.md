# PROMPT 25A — Cocos Creator Adapter: Repository Discovery Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-04
**Verdict:** Discovery complete — the certified WebAssembly runtime
(`@musterbox/sdk-wasm`, JSON-string bridge, ADR-086/087) is the sanctioned
binding point for the Cocos Creator adapter on its web/WebGL target, with the
`@musterbox/sdk-js` camelCase facade (mirrored by `@musterbox/sdk-ts`) as the
typed surface the TypeScript adapter wraps. A pre-25A Cocos demo project
(`adapters/cocos/demo/`) and a headless build gate
(`scripts/build-cocos-html5.sh`) already exist and must be absorbed, not
recreated. The adapter will be a presentation-only TypeScript relay with zero
business logic — exactly like the Unity/Godot/Unreal adapters (ADR-081 Layer 3,
ADR-083, ADR-088).

## 1. What was inspected

| Domain | Location | Key findings |
|---|---|---|
| Wasm runtime crate | `crates/musterbox-wasm/` (api.rs, config.rs, auth.rs, runtime.rs, error.rs, storage.rs, transport/) | `wasm32-unknown-unknown` only; **15-export wasm-bindgen surface** (snake_case): `version, init, start, authenticate, refresh, logout, submit_event, tick, poll_events, get_status, get_diagnostics, shutdown, flush` + module init. Single page-level singleton (Rust `thread_local` slot); errors as JSON `{code, message}` |
| Wasm config schema | `crates/musterbox-wasm/src/config.rs` | `WasmConfig` (camelCase JSON): `gameId` (required), `environment`, `baseUrl`, `authBaseUrl`, `credentialStore` (`memory` default / `localStorage` / `sessionStorage`), `eventQueueCapacity`, `maxEventSizeBytes`, `requestTimeoutMs`, `shutdownTimeoutMs`, `refreshThresholdPercent` (10–95), `clockSkewGraceMs`, `oneClick`, `deviceId/Name/Os`, `location`, `wsUrl`, `wsHeartbeatIntervalMs`, `wsMaxReconnectAttempts`. Validated by the core manifest validator, never by adapters; manual-mode runtime only |
| JS SDK | `packages/sdk-js/src/index.js` + `index.d.ts` | `@musterbox/sdk-js` 1.0.0 (ESM, node>=20). Thin behaviour-free facade: maps snake_case wasm → camelCase class API, JSON-string boundary, throws typed `MusterBoxError {code, message}`. One live instance per page (`MusterBox.#live`), reset on `shutdown()`. Exports: `createMusterBox`, `MusterBox`, `MusterBoxError`, `SDK_NAME`/`SDK_VERSION` = `'musterbox-sdk-js'`/`'1.0.0'`, `defaultBindings` |
| TS SDK | `packages/sdk-ts/src/index.ts` + `index.d.ts` | `@musterbox/sdk-ts` — re-exports sdk-js + `setup(config): Promise<MusterBox>`; full static types (`MusterBoxConfig`, `RuntimeState`, `HealthStatus`, `SessionInfo`, `RuntimeStatus`, …) |
| Wasm package | `packages/sdk-wasm/` | `lib/index.js` (wasm-bindgen glue entry, browser + Node file:// fix), `lib/musterbox_wasm.js` + `.wasm`; `type: module`, node>=20 |
| Native C ABI | `include/musterbox_ffi.h`, `crates/musterbox-ffi/` | 23 symbols, ABI 1.2.0 (`0x00010200`) — **not** the Cocos binding path (Cocos targets WebGL/WebAssembly, native Android/iOS/desktop runs the JS runtime through the web build); reference for the thin-boundary contract only |
| Existing Cocos adapter | `adapters/cocos/README.md`, `adapters/cocos/demo/` | Pre-25A Cocos Creator **3.8.8** demo project: `assets/scripts/MusterBox.ts` (page-level singleton relay over `window.MusterBoxWeb`, `on`/`emit` listeners, per-frame `requestAnimationFrame` event drain, `MusterBoxError` codes), `assets/scripts/Demo.ts` (`@ccclass('MusterBoxDemo')`, drives initialize→start→submitEvent→pollEvents→shutdown, sets `document.title` PASS/FAIL), `build-templates/web-desktop/index.html` (importmap → `@musterbox/sdk-js` + `@musterbox/sdk-wasm`, installs `window.MusterBoxWeb` facade, SystemJS boot for Cocos 3.8) |
| Build gate | `scripts/build-cocos-html5.sh`, `scripts/browser-smoke.mjs` | Headless Cocos Creator 3.8.8 CLI build of the demo → `build/web-desktop/` (startScene `8ef98118-678c-4bf1-b8bc-48643a876871`), artifact gates (index.html/index.js non-empty, `MusterBoxWeb` + `packages/sdk-js` + `packages/sdk-wasm` markers, `director_after_scene_launch` bootstrap marker, no `Missing class: MusterBoxDemo` in project.log), optional `--smoke` browser test (120s budget) |
| Unity adapter (native model) | `adapters/unity/` | The model engine adapter for native paths (C-ABI P/Invoke, MonoBehaviour lifecycle, `ThreadDispatcher`, game-thread outbox drain). Also ships a WebGL path (`WebGLTemplates/MusterBox/index.html`, `MusterBoxSdkWeb.cs`) that embeds the same wasm runtime — the same relay contract Cocos uses |
| Godot adapter (HTML5 model) | `adapters/godot/html5/demo/` | HTML5 plugin (`addons/musterbox-html5/musterbox_html5.gd`) loads the wasm runtime via a custom export template; reference for the web-embed pattern (importmap / `export/web_custom.html`) |
| Unreal adapter (native model) | `adapters/unreal/` | C++/Blueprint relay over the C ABI; the thin-boundary template ADR-088; **HTML5 noted as a future wasm consumer** |
| Network boundary | `scripts/check-sdk-boundaries.sh` | Enforces ADR-083: only core crates may touch HTTP/WS; adapters banned from endpoint literals and HTTP clients. **Currently scans Godot/CLI/FFI, Unity, Unreal — `adapters/cocos` is NOT yet scanned; the scan must be extended in Phase 3.** |
| ADRs | `docs/decisions/` | Index up to **ADR-089**. ADR-086 already exists ("Certified JavaScript/TypeScript SDK and Web Engine Adapters") and names Cocos as a web target. ADR-087 (cross-browser validation/CI gate), ADR-088 (Unreal thin boundary), ADR-089 (C ABI 1.2.0). **Next ADR number is ADR-090** — the Cocos thin-boundary record. (The plan's working label "ADR-086-cocos" collides with the existing JS/TS SDK ADR and must be ADR-090.) |
| Release/CI | `.github/workflows/release.yml`, `cross-compile.yml`, `ci.yml` | Version-consistency → fmt/clippy/test → network boundary → native matrix build → package/publish (Unity, Godot, CLI, docs, SBOM, checksums, compatibility manifest, ABI symbol gate on all artifacts) |

## 2. The JS/WebAssembly contract the Cocos adapter binds

Surface: `@musterbox/sdk-js`'s `MusterBox` (via `createMusterBox(config)` /
`setup(config)`), which wraps the 13-function wasm runtime (`api.rs`) behind the
JSON-string boundary:

- Lifecycle: `init()` (loads wasm + `initRuntime(configJson)`), `start()`,
  `shutdown()`
- Session: `authenticate(identifier, password)`, `refresh()`, `logout()`
- Events: `submitEvent(kind, payload)`, `pollEvents(maximum = 10)`, `tick()`
- Introspection: `getStatus()`, `getDiagnostics()`, `runtimeVersion`
- Test helper: `flush()`

**Async delivery model (critical for Cocos):** the runtime is **manual-mode**
and **polled, never callback-driven** (ADR-021/025). The engine drains the
outbox on its own schedule. The existing Cocos adapter drains via
`requestAnimationFrame`; the 25A adapter should expose an explicit per-frame
`update(dt)` drain (Cocos `Component.update`) as well as the rAF path so games
can attach it to their update loop.

**Page-level singleton:** exactly one live `MusterBox` per page (Rust
`thread_local` + JS `#live` guard). The Cocos adapter must mirror this: one
adapter instance, released on `shutdown()`.

**Error contract:** thrown `MusterBoxError {code, message}` with stable codes
(`ALREADY_INITIALIZED`, `INVALID_CONFIG`, `INVALID_ARGUMENT`, `NOT_INITIALIZED`,
`NOT_STARTED`, `INTERNAL`, plus runtime codes surfaced from `error.rs`). The
adapter re-throws these untouched.

**Config contract:** the adapter forwards the config object **as-is** to
`createMusterBox`; it performs **no validation, no defaults, no enrichment**
beyond building the object from Cocos-side inputs (a small `MusterBoxConfig`
builder that merely collects fields, then hands them to the SDK). All
validation/fingerprinting happens inside the certified runtime
(`WasmConfig::validate` → shared manifest validator).

## 3. Boundary rules the adapter must obey (ADR-081 Layer 3 + ADR-083)

May do: type conversion / marshaling, Cocos engine lifecycle wiring (attach to
`Component`, drain per frame), event forwarding to `cc` event targets, engine
logging (`cc.log`), config object construction, ABI/version surface checks,
page-level singleton management.

Must NEVER do: authentication workflows, credential storage, refresh
orchestration, retry/backoff/reconnection, event sequencing, batching, queue
management, protocol parsing, session state machines, HTTP/WebSocket
networking, endpoint paths, wallet/purchase orchestration, business rules,
error classification, security decisions. Enforced statically by
`scripts/check-sdk-boundaries.sh` (extend the scan to `adapters/cocos`).

## 4. Key facts driving the design

1. **Binding path:** certified wasm runtime (`@musterbox/sdk-wasm`) through the
   JSON-string bridge, wrapped by `@musterbox/sdk-js`/`@musterbox/sdk-ts`
   (ADR-086/087). Cocos Creator's web/WebGL build is the target; the build
   template (importmap → sdk-js + sdk-wasm → `window.MusterBoxWeb`) is the
   loading contract. Native Cocos targets (Android/iOS/desktop) embed the same
   wasm runtime through the web build; a future native path would use the C ABI
   (ADR-088/089) — out of scope for 25A.
2. **Polling cadence:** per-frame drain of `pollEvents` on the Cocos main
   thread. The adapter both supports `Component.update(dt)` and retains the
   rAF drain for headless/template use. No callbacks cross the boundary
   (ADR-025).
3. **Singleton:** one live adapter/runtime per page; `initialize` idempotent
   while alive; `shutdown` releases the singleton so the page can re-initialize.
4. **Existing artifacts to absorb (do not recreate):**
   `adapters/cocos/demo/` (MusterBox.ts relay, Demo.ts, build template) and
   `scripts/build-cocos-html5.sh` (headless build + artifact + browser-smoke
   gate). The 25A deliverable is the **library form**: an `adapters/cocos/src/`
   package the demo imports, replacing the demo-local `MusterBox.ts` with the
   canonical adapter modules while keeping the demo scene/bootstrap intact.
5. **No business logic anywhere in TS:** the adapter may only translate Cocos
   APIs into SDK calls. The existing `MusterBox.ts` already honors this; the 25A
   refactor keeps that invariant and adds explicit boundary tests.
6. **Logging:** SDK diagnostics/log events forwarded to `cc.log`/`cc.warn`/
   `cc.error`; the adapter adds no log formatting/classification.
7. **Build constraint:** the headless/CI Cocos build cannot serialize custom
   components into scenes (no class registry in the build worker), so scenes
   ship plain Canvas/Camera and components self-attach at runtime
   (`ensureDemoRuns`). Director event strings must be literal
   (`'director_after_scene_launch'`, …), not `Director.EVENT_*` constants, due
   to `inlineEnum`. Headless editor exits non-zero after a *successful* build —
   gates assert artifacts, not the exit code.
8. **Conventions to follow:** new ADR **ADR-090** (`docs/decisions/`), library
   under `adapters/cocos/src/`, docs under `docs/cocos/` (mirroring
   `docs/unreal/`), `examples/cocos-basic/`, unit tests mirroring
   `adapters/unreal/Tests`/`adapters/unity/Tests` patterns, boundary-scan
   additions to `check-sdk-boundaries.sh`, CHANGELOG entry.

## 5. Deliverable for this phase

This report. Next: `docs/cocos/ARCHITECTURE.md` (Phase 2), ADR-090 (Phase 3),
`adapters/cocos/src/` library skeleton (Phase 4), and the SDK bridge /
lifecycle / event-dispatcher / async API / config implementation (Phases 5–9),
followed by verification, docs, examples, tests, and the final certification
report.
