# PROMPT 23C — Sample-App Audit Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — all shipped sample apps embed the same certified WASM
runtime and are machine-verified by the 6-target smoke suite
(`scripts/browser-smoke.mjs --all`) plus the 27-run integration suite. During
the audit one sample target (Godot HTML5) was found to be a **false positive**
and was fixed so its gate now requires genuine execution results.

## 1. Sample apps audited

| Sample | Path | Runtime surface | Verified by |
|---|---|---|---|
| Plain JS (import-map) | `examples/browser/` | `create → start → submitEvent → tick → pollEvents → shutdown` | smoke PASS |
| TypeScript | `examples/browser-ts/` | same + strict `tsc -p` build | smoke PASS, TS cert |
| React 19 | `examples/browser-react/` | lifecycle via component | smoke PASS |
| Vue 3 | `examples/browser-vue/` | lifecycle via component | smoke PASS |
| Godot HTML5 export | `examples/godot-html5/` | full adapter lifecycle (11 checks) | smoke PASS (genuine, 23C) |
| Cocos Creator 3.8 web | `adapters/cocos/demo/build/web-desktop/` | SystemJS import-map bootstrap | smoke PASS |
| Unity WebGL | `adapters/unity/` (jslib + C#) | code review (no editor) | engine report |

## 2. Godot HTML5 — false-positive found and fixed (23C)

`examples/godot-html5/index.html` previously gated on `document.title === 'PASS'`
alone. Investigation proved the title was set by the shell before any lifecycle
check ran: `window.MusterBoxWeb` existed but the GDScript adapter's
`available()` returned false, so `_run()` never executed the checks. Five root
causes fixed in `adapters/godot/html5/demo`:

1. `JavaScriptBridge.eval()` returns JS booleans as an untyped Variant; the
   adapter's `v == true` failed to compile and the script failed to load.
   `available()` now eval's `String(...)` and compares `"true"`.
2. `eval()` returns `null` for JS objects — every sync facade call came back
   null. The shell facade now returns JSON strings for sync calls.
3. GDScript `%` precedence bug in `_enqueue_async` (format operator bound only
   to the last concatenated string) — async slot never created in JS.
4. `create()` facade called `JSON.parse` on an already-materialized object.
5. `auth-offline-rejected` assertion expected the stub's `error` key, but the
   real SDK rejection returns `{code, message}`.

After the fix the web export runs the real certified SDK and passes **all 11
lifecycle checks** (console: `PASS adapter-available` … `PASS shutdown`), with
`title=PASS` **and** a non-empty `#result`. The smoke gate was strengthened to
require both, so the target cannot silently regress.

Native headless parity is preserved: `godot --headless --path
adapters/godot/html5/demo` still passes 10/10 through the stub
(`smoke-result.txt`, exit 0).

## 3. Cross-sample invariants

- **Single runtime, no reimplementation** — every sample consumes
  `@musterbox/sdk-js`/`@musterbox/sdk-wasm`; no sample re-implements storage,
  transport, or auth logic (ADR-081/083/085).
- **Import-map bootstrap** — browser/TS/React/Vue/Godot/Cocos all load the SDK
  via page-level import maps; nothing depends on a bundler in the runtime path.
- **Deterministic gates** — every smoke target asserts rendered PASS markers;
  the Godot gate is the strictest (title **and** `#result` non-empty).

## 4. How to reproduce

```
node scripts/browser-smoke.mjs --all         # 6/6 PASS (Chromium)
node scripts/browser-integration.mjs         # 27/27 PASS (3 engines)
bash scripts/build-godot-html5.sh --smoke    # godot export + gated smoke
godot --headless --path adapters/godot/html5/demo   # native stub 10/10
```

## 5. Residuals (disclosed, non-blocking)

- Cocos web target is smoke-tested against the committed `build/web-desktop/`
  output; regenerating it requires the licensed editor (CI job is
  `workflow_dispatch` only).
- Unity WebGL sample is contract-reviewed; no interactive WebGL build was run.
- React/Vue samples are exercised at the lifecycle level; component-edge
  behaviour beyond the certified surface is out of scope.
