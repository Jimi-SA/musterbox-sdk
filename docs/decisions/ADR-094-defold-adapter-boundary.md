# ADR-094: Defold Adapter Boundary — Thin Native-Extension Relay

**Status:** Accepted
**Date:** 2026-08-04
**Deciders:** SDK Architecture Team, Defold Integration Team, Security Team
**Tags:** defold, lua, native-extension, adapter, boundary, html5, purchases, diagnostics

## Context

Defold joins the certified engine family (WebAssembly/JS, Unity, Godot, Cocos
Creator, Bevy, Unreal). Defold integrates the SDK through its native-extension
model: a C/C++ `dmExtension` plus Lua 5.1 modules (LuaJIT 2.1 on native,
vanilla Lua 5.1 on HTML5). The SDK core is certified as a single C ABI
(`include/musterbox_ffi.h`, 23 symbols, ABI 1.2.0) with an internally threaded
runtime, a pollable event queue, and all operational behavior (networking,
authentication, session, purchases, transport, retries) owned by the core.

The existing certified adapters establish the required shape:

- **Unity / Unreal / Godot**: thin FFI relay + per-frame event poll; the SDK's
  threaded runtime runs itself and the adapter drains events.
- **Cocos / Unity WebGL / Godot HTML5**: no wasm32 C ABI exists; the certified
  wasm runtime (`musterbox-wasm`, ADR-085/086) is exposed as a
  `window.MusterBoxWeb` facade and driven from the engine's web layer.

Defold needs both paths: a native extension for desktop/mobile and a `.js`
plugin facade for HTML5, behind **one identical Lua API**.

## Decision

Create `adapters/defold/` as a **thin native-extension relay** over the certified
C ABI, with a Lua 5.1 module surface. The adapter may only contain:

- lifecycle integration (`dmExtension` hooks),
- Lua bindings (`luaL_register` module),
- runtime bootstrap (`musterbox_create/start/shutdown/destroy`),
- event forwarding (per-frame `musterbox_poll_events` → Lua callbacks),
- type conversion (FFI buffers ↔ Lua strings/tables),
- callback bridging (`musterbox.on/off` registry).

The adapter **must not** implement: authentication, networking, HTTP,
WebSocket, purchases, wallets, serialization of event meaning, retry policies,
session management, or business logic. Every operational request terminates
inside the certified SDK via the C ABI.

### Module surface

`musterbox.*` exposes one Lua function per ABI call plus the event-callback
registry (`musterbox.on(tag, cb)` / `musterbox.off(tag, cb)`). Events are
forwarded **verbatim** as `{type=tag, timestamp_ms=..., payload=...}` tables
derived from the certified runtime's JSON; no engine-side interpretation.
Return values are `(ok, result, err)` Lua conventions with the FFI status
surfaced verbatim; a throwing variant is provided for convenience.

### Threading

The SDK's threaded runtime (`RuntimeMode::Threaded`) runs on its own background
thread after `musterbox_start`. The adapter performs all FFI calls on the main
game thread (Lua calls, `dmExtension::Update`) and drains events once per frame
in `Update`. No adapter-created worker threads. Lua is never touched from SDK
background threads.

### HTML5

HTML5 uses a Defold `.js` plugin that loads the certified wasm runtime and
bridges it to a thin native shim, mirroring Unity WebGL (`MusterBoxWebGlInterop`)
and Cocos (build-template facade). The Lua API is identical. Secure-PIN purchase
surfaces are documented as native-only on web (Cocos ADR-089 posture).

### Session restore

Session persistence is SDK-owned. The adapter exposes `get_session_status()`
(restore check) and `refresh_session()` (refresh near expiry); it does not
re-implement session management.

## Consequences

**Positive**

- Defold becomes a first-class certified engine with the same thin-boundary
  contract as all siblings; the boundary scan stays green.
- One Lua API across native and HTML5 targets; LuaJIT 5.1 and vanilla 5.1
  parity.
- No new architecture exception: web reuses the certified ADR-085/086 artifact.

**Trade-offs / residuals**

- No wasm32 C ABI build of the SDK is produced (out of scope); HTML5 depends on
  the JS facade, so purchase/secure-PIN is native-only on web.
- Full Defold bundle builds (UBT-equivalent) require the Defold toolchain /
  build server; certification here is structural + contract (same posture as
  Unity WebGL and Cocos editor-gated builds).
- Android/iOS/Windows/Linux are verified by ABI symbol checks and contract;
  interactive runs require a Defold build.

## References

- ADR-085/086: certified wasm runtime + JS facade.
- ADR-088: Unreal thin-boundary (same FFI-relay pattern).
- ADR-089: purchase-boundary posture for web runtimes.
- ADR-091/092: Bevy thin-relay boundary.
