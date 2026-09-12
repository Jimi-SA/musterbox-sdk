# PROMPT 27A — Defold Adapter Foundation — Discovery Report

**Date:** 2026-08-04
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`
**Program:** MusterBox SDK Engine Certification — Track: Engine Integrations

---

## 1. Objective

Establish a production-grade Defold engine adapter that integrates the certified
MusterBox SDK through a strict thin-adapter architecture. The adapter exposes
the SDK using idiomatic Defold APIs (Lua modules + native extension) while
preserving every previously certified architectural boundary. No business
logic, networking, authentication, transport, or platform behavior may exist
outside the SDK.

---

## 2. Defold Runtime Audit

### 2.1 Defold version target

Certification targets **Defold 1.x** (stable editor line, `defold/defold@dev`),
the version line with the current `dmExtension` SDK surface. Lua runtime is
**LuaJIT 2.1 on desktop/mobile** and **vanilla Lua 5.1 on HTML5** — i.e. the
Lua API contract for the adapter is **Lua 5.1** (no 5.2+ features: no `goto`,
no `table.unpack` under that name, integer division absent, etc.).

### 2.2 Native extension model (confirmed)

- Extensions are directories inside the Defold project with an
  `ext.manifest` (YAML) declaring `name:`, `platforms:`, and platform links.
- C/C++ entry points are declared via the `DM_DECLARE_EXTENSION(symbol, name,
  app_init, app_final, init, update, on_event, final)` macro from
  `<dmsdk/sdk.h>`; the `name` field must match `ext.manifest`.
- Lifecycle hooks available: `AppInitialize` / `AppFinalize` (process scope),
  `Initialize` / `Finalize` (game scope), `Update` (per-frame, main thread),
  `OnEvent` (platform events: activate/deactivate/iconify/deiconify).
- Lua modules are registered in `Initialize` with `luaL_register(L, NAME,
  Module_methods)`; functions are plain `lua_CFunction`s.
- `Update` runs on the main (game) thread each frame — the natural tick point.
- Platform-specific sources (`.mm`, Java JNI, `.js`) and prebuilt `lib/`
  binaries can be linked per-platform.
- Native extensions are built either by the Defold cloud extender or a local
  `build.yml` toolchain; the adapter must ship **source + prebuilt `lib/`
  libraries** so both paths work.

### 2.3 Lua runtime model

- Single Lua state per game (`lua_State*` provided as `params->m_L`).
- Lua 5.1 semantics: strings are byte strings; JSON must be produced/parsed
  explicitly (no native JSON). We keep JSON bytes as Lua strings and decode on
  the Lua side with `json.decode` from the bundled `json.lua` library (shipped
  with Defold) — the adapter returns **typed tables** for ergonomics but never
  interprets event *meaning*.
- Memory ownership: Lua strings owned by Lua GC; C-side owned buffers from the
  FFI must be freed with `musterbox_string_free` / `musterbox_buffer_free`
  (ABI contract) before returning.

### 2.4 Script lifecycle & message passing

- `.script` components get `init()`, `final()`, `update()`, `on_message()`,
  `on_input()`, `on_reload()`.
- Defold uses asynchronous message passing (`msg.post`); native extensions can
  post to script URLs. The adapter uses **callback registration on the Lua
  side** (Defold idiom: `musterbox.on("event", function(...) end)`) rather than
  `msg.post` routing, matching the Godot signal and Cocos `on()/off()` patterns
  for architectural parity.

### 2.5 Update loop

- Fixed per-frame `Update` (native) and `update()` (Lua). The adapter drains
  SDK events once per frame in the native `Update` hook, like Unity's
  `ThreadDispatcher` + per-frame `poll_events`. Manual-tick mode is **not**
  needed because the SDK's threaded mode (`musterbox_start`) runs the internal
  runtime on its own background thread (verified: `RuntimeMode::Threaded` is
  the FFI default) and exposes a pollable event queue.

### 2.6 Resource management

- The SDK handle is opaque (`MusterBoxSdkHandle*`) and owned by the adapter.
- All `MusterBoxBuffer`/`MusterBoxString` out-params are heap allocations owned
  by the caller; freed through the ABI frees (never by Lua GC directly).
- The adapter converts bytes to Lua strings (copies) and immediately frees the
  ABI buffer — no retention of C memory past a single call.

### 2.7 HTML5 export compatibility

- Defold HTML5 = Emscripten/WebAssembly. Native extensions are compiled by the
  Defold toolchain for wasm32; **JS plugins** (`.js` files in the extension)
  coexist with native code and are the certified integration point for web.
- There is **no wasm32 C-ABI build of the SDK** in `dist/native` (targets: 7
  native triples only). The certified web runtime is the
  `musterbox-wasm` wasm32-unknown-unknown build exposed as `window.MusterBoxWeb`
  (ADR-085/086) and used by Cocos, Unity WebGL, and Godot HTML5.
- **Decision:** HTML5 support uses the **JS-plugin facade** pattern: a Defold
  `.js` plugin in the extension loads the certified wasm runtime and exposes a
  `window.MusterBoxWeb`-style bridge to a thin native shim; the Lua API surface
  is identical to native. This mirrors Unity WebGL (`MusterBoxWebGlInterop` →
  jslib) and Cocos (build-template facade) exactly — **no new architecture
  exception**. Purchase/secure-PIN surfaces are documented as native-only on
  web (same as Cocos ADR-089 posture).

### 2.8 Desktop deployment

- macOS (x86_64/arm64), Windows (x86_64), Linux (x86_64): all have matching
  native libs in `dist/native`. Direct FFI linking via `ext.manifest` platform
  links.

### 2.9 Mobile deployment

- Android arm64-v8a (`libmusterbox_ffi.so`), iOS arm64 + x86_64-simulator
  (`libmusterbox_ffi.a`): matching libs exist. Defold iOS uses static linking —
  matches the `.a` artifact. Android uses `.so` — matches.

### 2.10 Threading limitations

- Lua is main-thread only; the adapter must never call Lua APIs from the SDK's
  background thread.
- The SDK's threaded runtime touches only its own internal state; the adapter
  stays on the main thread and polls. No adapter-created worker threads (unlike
  Unreal's optional worker-thread dispatch, which Defold does not need because
  the SDK runtime is already threaded).
- All FFI calls from the adapter happen on the main thread (game `Update` /
  Lua calls), which is the documented safe pattern for the certified FFI.

### 2.11 Memory ownership

- Handle: create in `musterbox_create`, destroy in `musterbox_destroy`.
- Out-strings/buffers: free via `musterbox_string_free`/`musterbox_buffer_free`
  immediately after copying into Lua.
- Version/protocol strings are process-lifetime statics — never freed.

### 2.12 Packaging constraints

- Distribution as a **Defold extension directory** `adapters/defold/` with:
  `ext.manifest`, `src/` (C++ bridge), `lib/<platform>/` (prebuilt libs),
  `include/` (`musterbox_ffi.h`), `js/` (HTML5 facade), and a Lua module.
- The extension is added to a project's `game.project` as a dependency
  (`project.dependencies`) or copied into the project's `defold/` folder.
- SDK native libs staged into `lib/<platform>/` at package time by a new
  `scripts/package-defold.sh`, mirroring `package-unreal.sh`.

---

## 3. Adapter Architecture (designed)

### 3.1 Thin-adapter boundary (ADR-094)

Only these responsibilities live in the adapter:

- lifecycle integration (`dmExtension` hooks),
- Lua bindings (`luaL_register` module),
- runtime bootstrap (`musterbox_create/start/shutdown/destroy`),
- event forwarding (per-frame `musterbox_poll_events` → Lua callbacks),
- type conversion (FFI buffers ↔ Lua strings/tables),
- callback bridging (Lua callback registry, `musterbox.on/off`).

Prohibited in the adapter (delegated entirely to the SDK core):

- authentication logic, networking, HTTP, WebSocket, purchases, wallets,
  serialization/deserialization of event meaning, retry policies, session
  management, business logic. Every operational request terminates inside the
  certified SDK via the 23-symbol C ABI (ABI 1.2.0).

### 3.2 Module surface (Lua)

`musterbox.*` module (Lua 5.1, error-returning + throwing variants):

| Lua function | FFI call |
|---|---|
| `musterbox.create(config_json)` | `musterbox_create` |
| `musterbox.start()` | `musterbox_start` |
| `musterbox.shutdown(mode)` | `musterbox_shutdown` |
| `musterbox.destroy()` | `musterbox_destroy` |
| `musterbox.authenticate(identifier, password)` | `musterbox_authenticate` |
| `musterbox.logout()` | `musterbox_logout` |
| `musterbox.refresh_session()` | `musterbox_refresh_session` |
| `musterbox.get_session_status()` | `musterbox_get_session_status` |
| `musterbox.submit_event(kind, payload)` | `musterbox_submit_event` |
| `musterbox.poll_events(max)` | `musterbox_poll_events` |
| `musterbox.tick(...)` | `musterbox_tick` (reserved; manual mode not used) |
| `musterbox.purchase_request(json)` | `musterbox_purchase_request` |
| `musterbox.purchase_verify(json)` | `musterbox_purchase_verify` |
| `musterbox.purchase_report(json)` | `musterbox_purchase_report` |
| `musterbox.get_status()` | `musterbox_get_status` |
| `musterbox.get_diagnostics()` | `musterbox_get_diagnostics` |
| `musterbox.check_environment_integrity()` | `musterbox_check_environment_integrity` |
| `musterbox.abi_version()` | `musterbox_abi_version` |
| `musterbox.sdk_version()` | `musterbox_sdk_version` |
| `musterbox.protocol_version()` | `musterbox_protocol_version` |
| `musterbox.on(tag, cb)` / `musterbox.off(tag, cb)` | — (Lua callback registry fed by poll) |
| `musterbox.set_log_level(...)` | — (Lua-side local helper) |

- **Restore session:** the certified SDK persists sessions internally; the
  adapter exposes `get_session_status()` to check for a valid restored session
  and `refresh_session()` to refresh near expiry. This satisfies the "restore
  session" requirement without duplicating session management.
- **Event forwarding is lossless passthrough:** events arrive as JSON bytes
  with the SDK's `tag`; the adapter maps to Lua tables with keys
  `{type=tag, timestamp_ms=..., payload=...}` (the exact shape the certified
  runtime emits) and forwards them verbatim to registered Lua callbacks. No
  engine-side interpretation.

### 3.3 Parity with certified siblings

| Sibling | Threading | Event delivery | Web | Session restore |
|---|---|---|---|---|
| Unity | SDK-threaded + per-frame poll | C# event → `DispatchEvents` | jslib → `MusterBoxWeb` | `GetSessionStatus` |
| Unreal | SDK-threaded + per-frame poll | delegates | n/a | `GetSessionStatus(Json)` |
| Cocos | SDK-threaded + per-frame drain | `on()/off()` | build-template facade | `getSessionStatus()` |
| Godot | SDK-threaded + per-frame poll | GDScript signals | jslib facade | `get_session_status` |
| **Defold (this)** | SDK-threaded + per-frame poll | `musterbox.on/off` | `.js` plugin facade | `get_session_status()` |

The Defold design is deliberately isomorphic to Cocos (module + `on()/off()`
callbacks) and Godot (polled events, typed projections).

---

## 4. Integration Strategy & Decisions

| # | Decision | Rationale |
|---|---|---|
| D1 | Native extension (C++) + Lua module, not pure Lua | Full SDK surface, direct FFI, matches Defold extension model |
| D2 | Threaded SDK mode + per-frame `Update` poll | SDK owns runtime; adapter stays main-thread; no manual tick |
| D3 | Lua 5.1-compatible API only | LuaJIT (native) + vanilla 5.1 (HTML5) parity |
| D4 | HTML5 via `.js` plugin facade over certified wasm | Reuses ADR-085/086 artifact; identical Lua API; no new exception |
| D5 | `musterbox.on/off` callback registry | Defold-idiomatic, mirrors Cocos/Godot |
| D6 | Errors as `(ok, err)` + throwing variant | Lua convention; FFI status surfaced verbatim |
| D7 | Prebuilt libs staged by `package-defold.sh` | Matches certified packaging (24C/25D) |
| D8 | ADR-094 for the Defold boundary | ADR-093 is unused; next free ADR slot per decisions index |

---

## 5. Gaps & Risks (to close in execution)

| # | Item | Plan |
|---|---|---|
| G1 | No `adapters/defold/` exists | Create extension + Lua module + docs |
| G2 | No ADR-094 | Write boundary ADR; update decisions index |
| G3 | No docs under `docs/defold/` | `ARCHITECTURE`, `INSTALL`, `QUICKSTART`, `AUTHENTICATION`, `EVENTS`, `CONFIGURATION`, `PURCHASES`, `API_REFERENCE`, `RELEASE_NOTES`, `KNOWN_LIMITATIONS` |
| G4 | No samples | `examples/defold-{basic,auth,events,purchases}/` |
| G5 | No `package-defold.sh` | New script staging extension zip from `adapters/defold/` + `dist/native/` |
| G6 | No manifest/SBOM/matrix entries | Update compatibility manifest, matrix, SBOM, checksums |
| G7 | `docs/README.md` stale ABI refs (lines 38, 61: `18 exported symbols`, `ABI 1.1.0`) | Fix to `23 symbols`, `ABI 1.2.0` |
| G8 | HTML5 purchase/secure-PIN surface | Native-only on web (documented), matching Cocos ADR-089 |
| G9 | No wasm32 C-ABI lib | Not built (out of scope); HTML5 uses facade — documented |

---

## 6. Validation Targets

- **Desktop:** macOS arm64 (host), Windows x86_64 + Linux x86_64 by contract
  (no cross-compile host) — structural + ABI symbol checks.
- **HTML5:** facade contract parity verified against the certified wasm
  artifact and Cocos/Godot HTML5 precedent; browser smoke not run in this
  prompt (no Defold build server).
- **Android/iOS:** native libs verified by `check-abi-symbols.sh`; Defold
  bundle not built (requires Defold toolchain).
- All Lua-visible behavior is verified by a **test harness** that compiles the
  bridge against the FFI and exercises every function against a mock/real SDK
  handle, asserting boundary compliance (no adapter-side endpoints/logic).

---

## 7. Deliverables (map)

| Deliverable | Path |
|---|---|
| ADR-094 | `docs/decisions/ADR-094-defold-adapter-boundary.md` |
| Discovery | `reports/PROMPT_27A_DISCOVERY.md` (this) |
| Certification | `reports/PROMPT_27A_DEFOLD_FOUNDATION_REPORT.md` |
