# MusterBox Defold Adapter — Architecture

**Version:** 1.0.0 (in lockstep with the SDK)
**Applies to:** Defold 1.x (LuaJIT 2.1 native / vanilla Lua 5.1 HTML5)
**Status:** Accepted (ADR-094)
**Boundary:** Adapter is a presentation-only relay (ADR-081 Layer 3, ADR-083).
Zero SDK business logic exists inside Defold.

---

## 1. Principles

1. **Single source of truth.** The SDK core (`musterbox-sdk`) owns session
   state, tokens, transport, retries, protocol parsing, purchase orchestration,
   storage, and diagnostics. Defold owns none of it.
2. **Same runtime as every adapter.** The native Defold path binds the exact
   same C ABI (`musterbox_ffi`, 23 symbols, ABI 1.2.0) used by the Unity and
   Unreal adapters. The HTML5 path binds the same certified wasm runtime through
   the JSON-string bridge contract used by Godot/Cocos/Unity WebGL
   (`window.MusterBoxWeb`, ADR-085/086).
3. **Polling, never callbacks** (ADR-025). SDK workers never invoke Defold
   code. The main (game) thread drains the event outbox once per frame in the
   `dmExtension::Update` hook (native) or from the game's `update()` (HTML5).
   The adapter-owned **scheduler** throttles/pauses draining without ever
   dropping events (lossless SDK queue).
4. **Game-thread affinity.** Every FFI call happens on the main thread; the SDK
   runs its own background runtime after `musterbox_start`.
5. **ABI gate.** The bridge relays `musterbox_abi_version()`; a mismatch against
   ABI 1.2.0 surfaces through the error path (`create`/`authenticate` fail).
6. **Lifecycle mirror.** The adapter owns a Lua-side state machine
   (`none → created → started → stopped → destroyed`) that rejects invalid
   transitions with typed errors and is observable via `get_lifecycle()`.
   The SDK lifecycle itself stays SDK-owned; the adapter only guards its own
   relay surface.

## 2. Extension layout (Defold conventions)

```
adapters/defold/
├── ext.manifest              # extension descriptor (name only — see §3)
├── include/musterbox_ffi.h   # the certified 23-symbol C ABI header
├── src/
│   ├── musterbox_defold.h    # <dmsdk/sdk.h> + musterbox_ffi.h
│   └── musterbox_defold.cpp  # dmExtension + `musterbox_native` Lua module
├── lua/musterbox.lua         # idiomatic `musterbox.*` API (both backends)
├── js/musterbox_web.js       # HTML5 plugin bridge onto window.MusterBoxWeb
├── lib/<arc-platform>/       # prebuilt C ABI libs (staged by package-defold.sh)
├── docs/                     # engine docs (this folder)
├── examples/                 # sample project pointer
└── tests/                    # Lua-layer harness (LuaJIT 5.1)
```

The Defold build server uploads everything under `src/`, `include/`, `lib/`
and `js/` and links `lib/<platform>/` automatically (ExtenderUtil).

## 3. Why `ext.manifest` is minimal

The extension manifest carries **no per-platform flags**. The certified C ABI
library is a prebuilt binary staged under `lib/<arc-platform>/` and linked by
the build server without a manifest `libs` entry. Defold's own HTML5 example
(`extension-html5`) uses the same `name:`-only manifest. Supported platforms
are the canonical `arc-platform` names:

| Defold platform | `lib/` dir | Artifact from `dist/native/<triple>/` |
|---|---|---|
| Windows x64 | `x86_64-win32` | `musterbox_ffi.dll` + generated `musterbox_ffi.lib` |
| macOS x64 | `x86_64-osx` | `libmusterbox_ffi.dylib` |
| macOS arm64 | `arm64-osx` | `libmusterbox_ffi.dylib` |
| Linux x64 | `x86_64-linux` | `libmusterbox_ffi.so` |
| Android arm64 | `arm64-android` | `libmusterbox_ffi.so` |
| iOS | `arm64-ios` | `libmusterbox_ffi.a` |
| iOS simulator | `x86_64-ios` | `libmusterbox_ffi.a` |
| HTML5 | — (no C ABI lib) | certified `window.MusterBoxWeb` facade (ADR-085/086) |

## 4. Layer map

```
┌─────────────────────────────────────────────────────────────┐
│ Game scripts  (examples/defold-*, user code)                │
│   require("musterbox")  ->  musterbox.create/start/on/...   │
├─────────────────────────────────────────────────────────────┤
│ lua/musterbox.lua  — idiomatic API, backend auto-select     │
│   native: require("musterbox_native") (C module)            │
│   web:    require("html5").run -> js/musterbox_web.js       │
│   owns: certified config shape validation, config->JSON, JSON->Lua, │
│         lifecycle state machine, on/off registry (ordered, deduped),│
│         per-frame scheduler (interval / budget / pause), verbatim  │
│         dispatch, error conventions + on_error observability,      │
│         web async outbox                                            │
├─────────────────────────────────────────────────────────────┤
│ src/musterbox_defold.cpp — dmExtension lifecycle + raw relay│
│   registers `musterbox_native` (one fn per ABI call)        │
│   UpdateMusterBox -> musterbox._drain(now_ms) each frame    │
│   OnEventMusterBox -> pause/resume scheduler on app focus   │
│   AppFinalize -> shutdown + destroy                         │
│   #ifdef __EMSCRIPTEN__: no-op stubs (no wasm C ABI lib)    │
├─────────────────────────────────────────────────────────────┤
│ certified C ABI (23 symbols, ABI 1.2.0)  /  wasm runtime    │
└─────────────────────────────────────────────────────────────┘
```

## 5. Threading & event flow

- SDK-threaded runtime (FFI default). All adapter FFI calls run on the main
  thread; the engine `Update` hook runs on the main thread by contract.
- Native: `UpdateMusterBox` calls `musterbox._drain(now_ms)` → the scheduler
  (honoring `set_poll_interval_ms`, `set_max_events_per_frame`, and the paused
  flag) → `poll_and_dispatch()` → `musterbox_native.poll_events(max)` → decode
  → verbatim dispatch to the `on()` registry. `now_ms` is a monotonic clock
  (`dmTime::GetMonotonicTime`, or `emscripten_get_now` on Emscripten) so poll
  throttling is frame-rate independent. Events are
  `{ type = tag, timestamp_ms = n, payload = {...} }`.
- Callback dispatch is deterministic: per-tag lists fire in registration order
  (deduped); the list is snapshotted so a callback removing itself/another is
  safe; throwing callbacks are isolated and counted in
  `get_scheduler_stats().callback_errors`.
- App focus (native): `OnEventMusterBox` maps DEACTIVATEAPP/ICONIFYAPP →
  `set_scheduler_paused(true)` and ACTIVATEAPP/DEICONIFYAPP → resume + an
  immediate drain. HTML5 games do the equivalent via
  `window.set_listener(WINDOW_EVENT_FOCUS_LOST/WINDOW_EVENT_FOCUS_GAINED)` +
  `_set_scheduler_paused`. The SDK runtime itself is never paused by the
  adapter — only the drain.
- HTML5: the Lua layer's `update()`-driven `poll_and_dispatch()` drains the
  facade's event array, then `_poll_web_outbox()` resolves **every** pending
  async create/authenticate/refresh/logout result into events (one call per
  frame is sufficient — the two paths are combined).

## 5a. Lifecycle & scheduler

The lifecycle state machine (`none → created → started → stopped → destroyed`)
rejects invalid transitions: duplicate `create`, double `destroy`,
`destroy`-before-`create`, `start` without `create`, `start` after `start`, and
`start` after `destroy`. Web async `create` failure reverts to `none`. The
scheduler (`set_poll_interval_ms`, `set_max_events_per_frame`,
`set_scheduler_paused`) bounds frame cost while keeping the SDK queue lossless;
`get_scheduler_stats()` exposes polls/dispatched/failures/errors for tuning.

## 6. Memory rules

Out buffers returned through the C ABI (`MusterBoxString`/`MusterBoxBuffer`)
are heap-allocated by the SDK and must be freed with `musterbox_string_free` /
`musterbox_buffer_free`. The bridge copies every out value into Lua and frees
the SDK buffer in the same call — no Lua-side ownership.

## 7. HTML5 posture

Purchases and secure-PIN flows are **native-only** on web (ADR-089 posture,
matches Cocos). `purchase_request/verify/report` return
`nil, "purchases are not available on the HTML5 runtime"`. The same posture
applies to `check_environment_integrity` — the certified facade has no
`checkEnvironmentIntegrity`. `tick` (manual mode) is exposed for parity only;
both backends use threaded mode. Game concepts with no SDK API (matchmaking,
tournament, achievements) are expressed as game-side `submit_event` kinds —
never as adapter-owned implementations (ADR-094; `reports/PROMPT_27B_DISCOVERY.md`
G15).

## 8. Validation

- `tests/` — Lua-layer harness run under LuaJIT 2.1 (Lua 5.1): native backend
  49/49 and HTML5 backend 20/20 passing (exit 0 both).
- `tests/perf.lua` — scheduler/event-throughput measurements (idle poll
  ~0.8µs/frame, 100-listener fan-out ~13.1M evt/s, 50k-queue drain at 64/frame
  ~38.4k evt/s, total ~47.9k evt/s).
- The C++ bridge is Defold-SDK-gated: it compiles only under the Defold
  toolchain, so validation is structural/contract-level (same posture as
  UE/Unity editor-gated builds).

See `docs/defold/INSTALL.md` for setup and `docs/defold/API_REFERENCE.md` for
the full surface.
