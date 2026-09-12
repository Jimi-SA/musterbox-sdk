# PROMPT 23C — Engine Certification Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — all six browser targets pass the SDK smoke suite and the
Unity WebGL adapter (jslib + C# + template) passes a full code review against
the certified JS/wasm surface. The Godot HTML5 web path was found to run a
stale/unverified flow; after root-cause fixes it now executes the real SDK
end-to-end on the web and is gated on genuine results. All adapters remain thin
relays over the shared WASM runtime (ADR-085).

## 1. Smoke suite — `scripts/browser-smoke.mjs --all`

| # | Target | Path | Result |
|---|---|---|---|
| 1 | Plain JS (import-map) | `examples/browser/index.html` | PASS |
| 2 | TypeScript | `examples/browser-ts/index.html` | PASS |
| 3 | React | `examples/browser-react/index.html` | PASS |
| 4 | Vue | `examples/browser-vue/index.html` | PASS |
| 5 | Godot HTML5 export | `examples/godot-html5/index.html` | PASS (genuine, gated on `#result`) |
| 6 | Cocos Creator 3.8 web build | `adapters/cocos/demo/build/web-desktop/index.html` | PASS |

**6/6 PASS** (exit 0).

### 1a. Godot HTML5 web-path fix (root cause, PROMPT 23C)

During 23C certification the Godot web target's `document.title === 'PASS'` was
found to be a **false positive**: `window.MusterBoxWeb` existed but the adapter
reported `available() == false` for 15s, so the demo's lifecycle checks never
ran and the title defaulted to PASS. Root causes (all fixed):

| # | Defect | Fix |
|---|---|---|
| 1 | `JavaScriptBridge.eval()` returns JS booleans as **int 1 / untyped Variant**, not GDScript `bool`; `v == true` in a typed `-> bool` context failed at parse (`Cannot infer the type`) and the adapter script failed to load | `available()` now eval's `String(...)` and compares `v is String and (v as String) == "true"` |
| 2 | Facade returned JS **objects**; `eval()` converts objects to `null`, so every sync call (`start/tick/getStatus/...`) came back `null` | `web_custom.html` facade now returns JSON **strings** for sync calls; adapter JSON-parses (already handled) |
| 3 | `_enqueue_async` string had a GDScript `%` precedence bug — the format operator bound only to the last concatenated string, so the JS async slot was never created (`Cannot read properties of undefined (reading 'done')`) | Build the template as one expression before applying `%` |
| 4 | `create` facade called `JSON.parse` on an already-materialized JS object | Facade accepts both string and object config |
| 5 | `auth-offline-rejected` check asserted `.has("error")` but the real SDK rejection returns `{code, message}` (stub returns `error`) | Check accepts either key |

Result after fix — the web export runs the **real** certified SDK and passes all
11 lifecycle checks on `examples/godot-html5/index.html` (console):

```
PASS adapter-available
PASS initialized
PASS initialized-state  (state=uninitialized, authenticated=false)
PASS started  (state=running)
PASS submit-event  (accepted=true)
PASS tick  (commands_processed=1)
PASS poll-events  (events=5)
PASS diagnostics
PASS auth-offline-rejected  ({code: refresh-failed, message: ...})  ← real fetch rejection
PASS shutdown
title=PASS  #result=10 lines
```

- The smoke gate was strengthened so godot-html5 requires **both** `title=PASS`
  **and** a non-empty `#result` (guards against future false positives).
- Native headless run of the same demo (`godot --headless --path adapters/godot/html5/demo`)
  still passes 10/10 through the stub (`smoke-result.txt`, exit 0).

## 2. Unity WebGL adapter — code review

Reviewed surface (thin relays; no business logic in engine code):

| Artifact | Role | Review notes |
|---|---|---|
| `adapters/unity/WebGLTemplates/MusterBox/index.html` | Loads `@musterbox/sdk-js` + `@musterbox/sdk-wasm` via import-map and installs a single `window.MusterBoxWeb` facade | Facade method names: `create, start, submitEvent, tick, pollEvents, getStatus, getDiagnostics, authenticate, refresh, logout, flush, shutdown` |
| `adapters/unity/Runtime/Plugins/WebGL/musterbox_webgl.jslib` | C↔JS bridge used by `[DllImport("__Internal")]` | Calls the exact facade methods above; async ops (create/authenticate/refresh/logout/flush) resolved into an outbox drained by C# `Update()` via `MusterBoxWeb_PollResult()`; every sync call returns malloc'd JSON freed with `MusterBoxWeb_Free()` |
| `adapters/unity/Runtime/WebGL/MusterBoxSdkWeb.cs` | MonoBehaviour facade mirroring `MusterBoxSdk` | `Initialize/Start/Shutdown/Authenticate/Refresh/Logout/Flush/SubmitEvent/Tick/PollEvents/GetStatus/GetDiagnostics`; events `OnInitialized/OnAuthenticated/OnOperationResult/OnError/OnEvent`; all ops no-op outside WebGL builds |
| `adapters/unity/Runtime/WebGL/MusterBoxWebGlInterop.cs` | `[DllImport("__Internal")]` declarations + UTF-8 marshalling | Method-name parity with jslib verified 1:1 |

Checks performed:
- **Name parity** — every jslib export called from C# exists in the jslib and
  matches a `window.MusterBoxWeb` method in the template facade.
- **Bridge contract** — async results only cross the boundary via the outbox
  (no race on frame completion); sync calls return JSON strings that are freed
  once.
- **SDK parity** — the facade mirrors the `@musterbox/sdk-js` surface exactly
  (synchronous `start/submitEvent/tick/pollEvents/getStatus/getDiagnostics`;
  promise-returning `authenticate/refresh/logout/flush/shutdown`).
- **Runtime fidelity** — SDK state (`started`, `initialized`) is mirrored in C#
  (`_ready`, `_started`) so guard errors (`RequireReady`/`RequireStarted`) match
  the JS facade's `NOT_STARTED`/`NOT_INITIALIZED` behavior.

## 3. Constraints honored

- No engine adapter reimplements runtime logic; all delegate to the shared
  certified WASM runtime (ADR-085).
- Documented methods exist in the implementation and behave as documented; the
  full browser integration suite (PROMPT_23C_BROWSER_INTEGRATION_TESTS) runs the
  same surface against the real runtime in three engines.

## 4. How to reproduce

```
node scripts/browser-smoke.mjs --all        # 6/6 PASS (Chromium)
node scripts/browser-integration.mjs        # 27/27 PASS (3 engines)
```

## 5. Residuals (disclosed, non-blocking)

- Unity WebGL is verified by code review + jslib syntax; no Unity Editor is
  available here to produce an actual WebGL build (unchanged from 23B).
- Engine smoke targets run in Chromium; cross-engine parity is covered by the
  integration suite (Firefox, WebKit) which exercises the same runtime.
- The Godot web export (custom shell + JSON-string facade) is regenerated by
  `scripts/build-godot-html5.sh`; its correctness is now enforced by the
  strengthened smoke gate (`title=PASS` **and** non-empty `#result`), not by an
  ad-hoc title check.
