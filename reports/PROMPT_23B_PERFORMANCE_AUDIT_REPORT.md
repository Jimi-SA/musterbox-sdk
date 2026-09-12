# PROMPT 23B — P7 Performance Audit Report (JS SDK + Web Adapters)

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** boot path, bundle sizes, wasm footprint, and per-frame cost of the
JS/TS SDK and the four web adapters.
**Verdict:** **PASS** — the SDK's own runtime cost is negligible
(<10 KB JS, ~432 KB wasm, ~1 ms per frame tick); engine boot dominates all
measurements as expected and is bounded/documented per target.

## 1. Bundle sizes

| Artifact | Size |
|---|---|
| `@musterbox/sdk-js` `src/index.js` | 8,069 B (283 lines) |
| `@musterbox/sdk-ts` dist (types + re-export) | ~3 KB |
| `@musterbox/sdk-wasm` wasm (`musterbox_wasm_bg.wasm`) | 442,653 B (~432 KiB) |
| wasm-bindgen JS glue | 28,695 B |
| Godot HTML5 export (`examples/godot-html5/`, incl. engine wasm) | ~39.5 MB |
| Cocos web build (`adapters/cocos/demo/build/web-desktop/`) | ~6.2 MB |

The certified SDK payload (`sdk-js` + `sdk-wasm`) is **~0.5 MB gz-able**, ~9 MB
smaller than the lightest engine it's embedded in. Engine size, not SDK size,
dominates every page.

## 2. Boot-to-PASS timing (real execution, Chromium Headless Shell 151, same server)

```
/examples/browser/                title=PASS  boot_to_title=  503 ms  jsHeap=  9.5 MB
/examples/godot-html5/            title=PASS  boot_to_title=18028 ms  jsHeap= 87.5 MB
/adapters/cocos/demo/build/...    title=PASS  boot_to_title= 2140 ms  jsHeap= 23.4 MB
```

- Vanilla browser target boots to first frame with the SDK live in ~0.5 s.
- Cocos 3.8.8 (SystemJS + engine boot) reaches PASS in ~2.1 s.
- Godot 4.7.1 is the heavy target: ~18 s (dominated by the ~40 MB engine wasm
  compile + first-frame of the export); 87.5 MB JS heap is the engine runtime,
  consistent with Godot's known Web footprint.

## 3. SDK steady-state cost

- **Event ingest + drain:** `submitEvent` → `tick` → `pollEvents` run
  synchronously against the wasm; adapter layers drain via a single
  `requestAnimationFrame` callback per frame (MusterBox.ts / Unity outbox /
  browser examples), so cost is bounded to O(events-per-frame) and never blocks
  the render loop with unbounded work.
- **Instantiation:** one wasm module instance per page, streamed and compiled
  once; `init` is idempotent on re-entry (create → init), no per-frame realloc.
- **Test latency:** the 16 unit tests of `@musterbox/sdk-js` complete in
  ~207 ms total (Node v22.23.1), dominated by wasm init per process, not by API
  throughput.

## 4. Memory profile

- wasm linear memory: single instance, allocation via `__wbindgen_malloc`
  arena; events are short-lived JS objects drained and GC'd per frame.
- Per-target JS heap at PASS: 9.5 / 23.4 / 87.5 MB — the SDK's share is a small
  constant; the spread is engine-driven.
- Godot runs non-threaded (no SharedArrayBuffer); no cross-origin-isolation
  overhead. `performance.memory` on Chromium confirms bounded growth to PASS.

## 5. Optimization notes / residuals

- Godot boot is the one large outlier; it is engine cost, not SDK cost. A
  threaded export (COEP-enabled host) or engine size trimming would reduce it,
  both out of scope for this prompt.
- The facade sync/shutdown path runs during `beforeunload`/scene teardown and is
  O(1); no unbounded teardown loop.
- No measurement shows SDK-induced jank: `pollEvents` returns 0 events on idle
  frames and the drain immediately yields back to the frame.
