# MusterBox Cocos Creator Adapter — Architecture

**Version:** 1.0.0 (in lockstep with the SDK)
**Applies to:** Cocos Creator 3.8.x (TypeScript), web-desktop / WebGL build
**Status:** Accepted (ADR-090)
**Boundary:** Adapter is a presentation-only relay (ADR-081 Layer 3, ADR-083).
Zero SDK business logic exists inside the Cocos adapter.

---

## 1. Principles

1. **Single source of truth.** The certified runtime owns session state,
   tokens, transport, retries, protocol parsing, purchase orchestration,
   storage, and diagnostics. The Cocos adapter owns none of it.
2. **Same runtime as every adapter.** The Cocos web/WebGL target binds the
   exact same certified WebAssembly runtime (`@musterbox/sdk-wasm`) through the
   JSON-string bridge contract (ADR-086/087), wrapped by the behaviour-free
   `@musterbox/sdk-js` facade (with `@musterbox/sdk-ts` static types). This is
   the same runtime used by the browser, Godot HTML5, and Unity WebGL.
3. **Polling, never callbacks** (ADR-025). The runtime's workers never invoke
   Cocos code. The Cocos main thread drains the event outbox once per frame.
4. **Main-thread affinity.** All SDK interaction happens on the Cocos main
   thread (director's update loop). Async SDK calls (`authenticate`, `refresh`,
   `logout`) return Promises; their resolution is marshaled back through normal
   JS microtask/`await` semantics, never through engine callbacks.
5. **Page-level singleton.** The runtime holds exactly one live instance per
   page (Rust `thread_local` slot + JS `MusterBox.#live` guard). The adapter
   mirrors this: one live adapter per page, released on `shutdown()`.
6. **Behaviour-free TypeScript.** The adapter only translates Cocos APIs into
   SDK calls. It performs no retries, no token handling, no queue management,
   no protocol parsing, no state machines, no networking, and no endpoint
   knowledge (enforced by `scripts/check-sdk-boundaries.sh`).

## 2. Package layout

```
adapters/cocos/
├── package.json                 # @musterbox/cocos library manifest (creator 3.8.x)
├── tsconfig.json                # strict TS; Cocos Creator 3.8 conventions
├── src/                         # canonical, distributable adapter library
│   ├── index.ts                 # public entrypoint (MusterBox + types + errors)
│   ├── types.ts                 # MusterBoxConfig / SdkEvent / MusterBoxStatus /
│   │                            #   facade contract — self-contained, inlined from
│   │                            #   @musterbox/sdk-js index.d.ts (drift-guarded by
│   │                            #   tests/types.compat.ts vs @musterbox/sdk-ts)
│   ├── errors.ts                # MusterBoxError { code, message } (sdk-js parity)
│   ├── bridge.ts                # SDK bridge: facade discovery + typed relay (Layer 2)
│   ├── config.ts                # forwardConfig: config passthrough seam (NO validation)
│   ├── lifecycle.ts             # LifecycleManager: init/start/auth/refresh/logout/
│   │                            #   submit/poll/diagnostics/shutdown + state guards
│   ├── events.ts                # EventDispatcher: per-frame poll drain -> EventTarget
│   ├── logging.ts               # diagnostics/log forwarding -> cc.log/warn/error
│   └── MusterBox.ts             # MusterBox Component (attach to a node; hosts manager)
├── demo/                        # Cocos Creator 3.8 demo project (absorbs existing demo/)
│   ├── assets/musterbox/        # sync-copied library (scripts/sync-demo-lib.sh)
│   ├── assets/scripts/          # Demo.ts (imports the copied library)
│   └── build-templates/
│       └── web-desktop/index.html   # custom template: importmap ->
│                                    #   @musterbox/sdk-js + @musterbox/sdk-wasm,
│                                    #   installs window.MusterBoxWeb facade, SystemJS boot
├── tests/                       # Node unit tests (mock facade; no engine dependency)
└── docs/                        # INSTALL, QUICKSTART, API_REFERENCE, LIFECYCLE,
                                 #   BEST_PRACTICES
```

The library is distributed as `@musterbox/cocos`. The demo project is a Cocos
Creator project; because Cocos Creator compiles only the `assets/` directory,
the demo sync-copies the library into `demo/assets/musterbox/`
(`scripts/sync-demo-lib.sh`), so the exact same code the tests exercise runs in
the engine. To keep that copy viable Cocos Creator cannot resolve npm packages
at compile time, so the adapter is self-contained: no runtime or type imports
beyond the engine's `cc` module — the SDK surface types are inlined in
`types.ts` and drift is prevented by a compile-time mutual-assignability check
against `@musterbox/sdk-ts` (`tests/types.compat.ts`). The import-map + facade
loading contract for the compiled web bundle is unchanged.

## 3. Layer map

```
┌──────────────────────────────────────────────────────────────┐
│  Cocos Game Code  (Component scripts, cc UI, director loop)  │
│  imports { MusterBox } from '@musterbox/cocos'               │
├──────────────────────────────────────────────────────────────┤
│  Layer 3 — adapter (adapters/cocos/src)                      │
│  MusterBox Component + LifecycleManager                      │
│  EventDispatcher (per-frame outbox drain, main thread)       │
│  config builder, logging bridge                              │
│  (NO business logic: no retries, tokens, HTTP, state         │
│   machines, protocol parsing, endpoint knowledge)            │
├──────────────────────────────────────────────────────────────┤
│  Layer 2 — bridge.ts (window.MusterBoxWeb relay)             │
│  facade discovery + availability check                       │
│  JSON stringify/parse at the boundary, MusterBoxError map    │
│  (zero logic; identical shape to sdk-js -> wasm glue)        │
├──────────────────────────────────────────────────────────────┤
│  Layer 1 — @musterbox/sdk-js (+ @musterbox/sdk-ts types)     │
│  camelCase class facade, page-level singleton guard,         │
│  typed MusterBoxError, JSON-string boundary                  │
├──────────────────────────────────────────────────────────────┤
│  Layer 0 — @musterbox/sdk-wasm  ->  Rust runtime (owns all)  │
└──────────────────────────────────────────────────────────────┘
```

The `window.MusterBoxWeb` facade (installed by the web build template) is the
sanctioned seam between Cocos's compiled bundle and the ESM SDK: Cocos 3.8
compiles project scripts into its own SystemJS bundle that cannot resolve bare
ESM specifiers at runtime, so the template's import map + facade decouple the
adapter from bundler resolution. The bridge may equally be pointed at a direct
`createMusterBox` import where the host toolchain supports it (test injection).

## 4. Module responsibilities

### 4.1 `bridge.ts` — SDK bridge (Layer 2)

- Discovers the facade (`window.MusterBoxWeb`, default) and exposes
  `isAvailable()`; throws `MusterBoxError('NOT_AVAILABLE', …)` with a message
  pointing at the build template when missing.
- Owns the facade type (see `types.ts`): `create(configJson)`, `start()`,
  `submitEvent(kind, payloadJson)`, `tick()`, `pollEvents(max)`,
  `getStatus()`, `getDiagnostics()`, `authenticate(id, pw)`, `refresh()`,
  `logout()`, `flush()`, `shutdown()` — mirroring the `sdk-js` surface.
- JSON-serializes payloads and parses SDK JSON responses. Async facade methods
  stay async; sync methods stay sync — matching `sdk-js` exactly. Rejects
  surface the SDK's typed `{code, message}` as `MusterBoxError` unchanged.

### 4.2 `config.ts` — config forward seam

- `forwardConfig(config)` forwards the Cocos-side config object to the
  certified runtime **untouched** (fields defined in `types.ts`, mirrored from
  `WasmConfig`: `gameId`, `environment`, `baseUrl`, `authBaseUrl`,
  `credentialStore`, `eventQueueCapacity`, `maxEventSizeBytes`,
  `requestTimeoutMs`, `shutdownTimeoutMs`, `refreshThresholdPercent`,
  `clockSkewGraceMs`, `oneClick`, `deviceId/Name/Os`, `location`, `wsUrl`,
  `wsHeartbeatIntervalMs`, `wsMaxReconnectAttempts`).
- **No validation, no defaults, no enrichment.** The seam only forwards; every
  value is validated by the certified runtime (`WasmConfig::validate` →
  shared manifest validator). The seam performs no logic that could substitute
  for or duplicate SDK validation. Its sole purpose is to give boundary tests
  and reviewers a single greppable point where config crosses from Cocos into
  the SDK.

### 4.3 `lifecycle.ts` — LifecycleManager

| Method | Facade call | Notes |
|---|---|---|
| `initialize(config)` | `create(configJson)` | async; idempotent while alive |
| `start()` | `start()` | sync; throws `NOT_STARTED`-style guards only |
| `authenticate(id, pw)` | `authenticate` | async; resolves to session data |
| `refresh()` | `refresh` | async |
| `logout()` | `logout` | async |
| `submitEvent(kind, payload)` | `submitEvent` | sync; object or JSON-string payload |
| `tick()` | `tick` | sync; manual-mode advance |
| `pollEvents(max = 10)` | `pollEvents` | sync; outbox drain |
| `getStatus()` / `getDiagnostics()` | `getStatus` / `getDiagnostics` | sync; returns SDK JSON verbatim |
| `shutdown()` | `shutdown` | sync; releases the page-level singleton |

The manager tracks two adapter-local flags only — `ready` (facade created) and
`started` — mirroring `sdk-js`'s `#initialized`/`#started`. All SDK state lives
in the runtime. `shutdown()` is idempotent and always clears the singleton so a
page can re-initialize.

### 4.4 `events.ts` — EventDispatcher

- Drains `pollEvents(n)` once per frame from the Cocos main thread
  (`Component.update(dt)`; the demo also chains off the director update event).
- Emits each SDK event to listeners keyed by the SDK-provided
  `deliveryClass` (`'critical' | 'operational' | 'diagnostic'`), plus a `'*'`
  catch-all — lossless passthrough, no classification logic (ADR-090). The
  runtime event outbox holds `SdkEvent { deliveryClass, emittedAtMs, event }`;
  the adapter forwards it untouched. `emit()` iterates the live listener set
  without snapshotting, so per-frame dispatch allocates nothing.
- `on(kind, listener)` returns an unsubscribe function.

### 4.5 `logging.ts` — logging bridge

- Maps SDK log/diagnostic levels to Cocos logging: info → `cc.log`, warning →
  `cc.warn`, error → `cc.error`. If `cc` is unavailable (Node tests, headless
  harness), falls back to `console`.
- The adapter adds no log formatting, classification, or redaction; it forwards
  only.

### 4.6 `MusterBox.ts` — Component

- `@ccclass('MusterBox')` `Component` that hosts the `LifecycleManager` +
  `EventDispatcher`. Attach to a persistent node (or self-attach at runtime via
  the director's `'director_after_scene_launch'` event for headless/CI builds).
- `update(dt)` calls the dispatcher drain; `onDestroy()` calls `shutdown()` if
  the adapter still owns the singleton, so teardown never leaks.
- Cocos 3.8 release builds inline enums, so literal director event strings
  (`'director_after_scene_launch'`, `'director_after_update'`) are used instead
  of `Director.EVENT_*` constants.

## 5. Async task model

- **Synchronous, fast, main thread:** `start`, `submitEvent`, `tick`,
  `pollEvents`, `getStatus`, `getDiagnostics`, `shutdown`. These enqueue into
  the SDK and return immediately or return small JSON.
- **Blocking (network) → async:** `initialize`, `authenticate`, `refresh`,
  `logout` return Promises backed by the facade's async methods (which in turn
  await the wasm runtime's `JsFuture`s). Results resolve through normal JS
  microtask semantics on the main thread. No engine callbacks cross the
  boundary (ADR-025).
- **Error delivery:** every rejection carries `MusterBoxError {code, message}`;
  the runtime's 13 stable codes are surfaced unchanged (e.g. `invalid-config`,
  `pipeline-full`, `session-not-authenticated`, `transport-failed`,
  `refresh-failed`, `internal`, from `error.rs`), plus the adapter-local codes
  `NOT_AVAILABLE`, `NOT_INITIALIZED`, `NOT_STARTED`, `INTERNAL`.
- **Shutdown ordering:** `shutdown()` is called after in-flight Promises are
  awaited or abandoned by the caller; it flushes the SDK, releases the
  singleton, and clears listeners. `onDestroy()` routes through the same path so
  scene/GameObject teardown never leaves a stale runtime claim.

## 6. Event dispatcher contract

SDK events arrive via `pollEvents` as `SdkEvent { deliveryClass, emittedAtMs,
event }`. The adapter forwards each event to its `deliveryClass` bucket and to
`'*'`, and never inspects the inner payload. Known tags (from the runtime,
`crates/musterbox-wasm/src/runtime.rs`): `sdk-starting`, `sdk-started`,
`configuration-accepted`, `sdk-stopping`, `sdk-stopped`, `session-opened`,
`session-refreshed`, `session-closed`, `session-logout-failed`, `event-queued`,
`command-processed`, `timer-executed`. Decode payloads with the pure narrowers
(`getSdkEventTag`, `isCommandProcessed`, `commandPayload`, `timerTag`,
`toPayload` — see `EVENTS.md`); unknown tags keep flowing to `'*'` losslessly.

## 7. Lifecycle (matches every adapter)

```
initialize(config) ──► start ──► authenticate ──► running ──► submitEvent
      │                  │           │                            │
      └──► shutdown() ◄──┴───────────┴─────────── pollEvents ◄────┘
```

- `initialize` is idempotent while alive: a second call returns `getStatus()`
  without re-creating the runtime (the page-level singleton guard in `sdk-js`
  still prevents two *live* runtimes per page).
- `shutdown` is idempotent; `Component.onDestroy` guarantees shutdown even if
  the game never calls it.

## 8. Boundary enforcement

`scripts/check-sdk-boundaries.sh` is extended to scan `adapters/cocos/`:

- no HTTP/WS client references or networking of any kind (the adapter never
  opens a connection; the runtime owns transport),
- no backend endpoint literals (`api/v1`, `user/login`, `auth/validate`,
  `user/s/logout`) outside comments in `.ts` sources,
- no secure-purchase endpoint tokens (`pin-session`, `x-secure-session`,
  `security/events`),
- no credential handling: tokens must never be read, stored, or logged by the
  adapter (the runtime owns all token state, ADR-082),
- no `localStorage`/`sessionStorage`/cookie access by the adapter (storage
  lives in the runtime's pluggable backends, ADR-026).

A library-level unit test additionally asserts the adapter never imports or
mentions transport/protocol/storage identifiers beyond the facade seam.

## 9. Diagnostics & logging

- Logging levels forward to Cocos: info → `cc.log`, warning → `cc.warn`,
  error → `cc.error` (with `console` fallback).
- `getDiagnostics()` returns the SDK's redacted diagnostics JSON verbatim; the
  adapter does not interpret it.
- `getStatus()` returns the SDK status JSON verbatim (`state`,
  session projection, health).

## 10. Build process

- `scripts/build-cocos-html5.sh` runs the Cocos Creator 3.8.8 editor headless
  to build the demo (`platform=web-desktop`, startScene
  `8ef98118-678c-4bf1-b8bc-48643a876871`) using the custom template that embeds
  the certified SDK and exposes `window.MusterBoxWeb`. Artifact gates assert the
  build (index.html/index.js, `MusterBoxWeb` + `packages/sdk-js` +
  `packages/sdk-wasm` markers, `director_after_scene_launch` bootstrap marker,
  no `Missing class:` in the project log). `--smoke` additionally runs
  `scripts/browser-smoke.mjs`.
- The library (`src/`) is compiled and unit-tested in Node with a mock facade,
  independent of the engine, so `tsc` + `node --test` gates the adapter's own
  logic without a Cocos install.
- Headless/CI builds cannot serialize custom components into scenes, so demo
  scenes ship plain Canvas/Camera and components self-attach at runtime
  (`ensureDemoRuns`); the headless editor reports a non-zero exit after a
  *successful* build, so gates assert artifacts, not the exit code.

## 11. Platform split

- **web-desktop / WebGL (in scope):** certified wasm runtime via the build
  template (importmap + facade). One binary, all browsers (ADR-087).
- **Native Cocos targets (Android/iOS/desktop, future):** Cocos native builds
  run the same JS runtime surface; a future native path can bind the certified
  C ABI (`musterbox_ffi`, 23 symbols, ABI 1.2.0) exactly as the Unity/Unreal
  adapters do (ADR-088/089). Not built in 25A; the TypeScript surface stays
  identical.
