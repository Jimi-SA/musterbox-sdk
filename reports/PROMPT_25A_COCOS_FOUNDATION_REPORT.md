# PROMPT 25A — Cocos Creator Adapter: Foundation Report

**Status:** foundation complete. Library + demo + docs + sample + enforcement
gates are in place; the remaining gate (Cocos Creator GUI/headless build +
browser smoke) requires a Cocos Creator 3.8.x install and is documented as a
known limitation below.

## 1. Deliverables

| Phase | Deliverable | Status |
|---|---|---|
| 1 | `reports/PROMPT_25A_COCOS_DISCOVERY.md` | done |
| 2 | `docs/cocos/ARCHITECTURE.md` | done |
| 3 | `docs/decisions/ADR-090-cocos-creator-adapter-thin-boundary.md` (+ index), `scripts/check-sdk-boundaries.sh` section 3b, `docs/SDK_BOUNDARIES.md` | done |
| 4–9 | `adapters/cocos/src/` library (`index`, `types`, `errors`, `bridge`, `config`, `lifecycle`, `events`, `logging`, `MusterBox`) | done |
| 10 | build-template + facade + browser-smoke path (structurally verified) | done* |
| 11 | logging bridge (`cc.log/warn/error` with console fallback) | done |
| 12 | per-frame bounded drain (10 events) — documented | done |
| 13 | `examples/cocos-basic/` sample | done |
| 14 | Node unit suite — 40 tests green | done |
| 15 | `docs/cocos/` INSTALL, QUICKSTART, API_REFERENCE, LIFECYCLE, BEST_PRACTICES (+ existing ARCHITECTURE) | done |
| 16 | final gates + this report | done |

\* Phase 10's executable gates (editor build + headless Chromium smoke) cannot
run in this environment — see Known limitations.

## 2. Architecture in one paragraph

`@musterbox/cocos` is a thin TypeScript relay. Game code talks to a `MusterBox`
Cocos `Component` (or the engine-agnostic `LifecycleManager`); both relay
through the `window.MusterBoxWeb` facade installed by the demo's custom build
template (`demo/build-templates/web-desktop/index.html`), which wraps the
certified `@musterbox/sdk-js` + `@musterbox/sdk-wasm` (Layer 2 seam). All
business logic lives in the certified wasm runtime; the adapter holds exactly
two flags (`ready`, `started`), marshals JSON across the facade, drains the
runtime event outbox once per frame (bounded), and forwards events losslessly.
The adapter is **self-contained**: types are inlined (mirroring
`@musterbox/sdk-js`'s d.ts) with no imports beyond the engine `cc` module, so
it sync-copies straight into a Cocos project's `assets/` without any npm
package resolution (ADR-090).

## 3. Verification results

- **Unit suite** (`bash adapters/cocos/scripts/run-tests.sh`): **40/40 pass**
  (bridge discovery, lifecycle/idempotency/guards, event dispatcher, config
  forwarding, boundary enforcement, demo-flow end-to-end, SDK-type
  compatibility vs `@musterbox/sdk-ts`).
- **Typecheck**: library (`dist/`), the demo's sync-copied library + `Demo.ts`,
  and the `examples/cocos-basic/` sample all compile clean against
  `cc-shim.d.ts`.
- **Boundary scan** (`bash scripts/check-sdk-boundaries.sh`): **PASSED, 0
  errors**. Section 3b genuinely scans the adapter (see §5).

## 4. Notable decisions

1. **Self-contained types instead of `@musterbox/sdk-ts` imports.** Cocos
   Creator compiles only `assets/` and cannot resolve npm packages, so the
   adapter inlines the SDK surface types and guards against drift with a
   compile-time mutual-assignability check (`tests/types.compat.ts`).
2. **Events via `on()`/per-frame drain, not manual polling.** `update()`
   drains the outbox every frame, so a post-frame `pollEvents()` legitimately
   returns nothing; the demo and sample consume through the dispatcher (guarded
   by the demo-flow test).
3. **Sync-copied demo library.** `scripts/sync-demo-lib.sh` copies `src/` →
   `demo/assets/musterbox/`, rewriting relative `.js` specifiers to
   extensionless (NodeNext requires `.js` for `tsc`; Cocos resolves
   extensionless) — the exact code the tests exercise runs in the engine.
4. **ADR renumbering.** The boundary ADR is **ADR-090** (ADR-086 was already
   taken by the JS/TS SDK certification).

## 5. Boundary-scan fix (found while gating)

Section 3b's scan was added in the previous session but **never matched any
files**: `rg -l --glob ...` with no search pattern reads the pattern from
stdin (empty → zero files → every check passed vacuously). Additionally, the
comment-strip regex `:\s*(//...)` matched `https://` itself, which would have
silently neutralized URL-literal detection even once the globs worked. Both
fixed: file discovery now uses `rg --files` with correct order-sensitive globs
(includes first, `!` exclusions last), and comment stripping uses POSIX
classes that only drop whole comment lines (`^[^:]*:[0-9]+:[[:space:]]*(//|/*)`).
Verified both directions: clean tree passes; injected `fetch()`/endpoint-URL
and `window.localStorage` probes fail section 3b.

## 6. Known limitations

- **Cocos Creator build + browser smoke not run here.** `scripts/build-cocos-html5.sh`
  requires a Cocos Creator 3.8.x install (headless editor build), and
  `scripts/browser-smoke.mjs` requires Playwright + a built
  `demo/build/web-desktop/`. Both paths are wired and structurally gated
  (template imports, facade install, artifact checks, PASS/FAIL title
  contract) but must be executed on a machine with Cocos Creator installed.
- **`demo/assets/musterbox/` .meta files** are generated by the editor on first
  open/build (Cocos does not ship them in-repo).
- The demo/example use the **sync-copied** library; a published
  `@musterbox/cocos` package is not yet wired into a sample project (the
  package manifest and `tsconfig` are ready).

## 7. Files touched this phase

```
docs/cocos/            ARCHITECTURE.md (updated), INSTALL.md, QUICKSTART.md,
                       API_REFERENCE.md, LIFECYCLE.md, BEST_PRACTICES.md
adapters/cocos/        src/* (9 files), tests/* (8 files), cc-shim.d.ts,
                       scripts/run-tests.sh, scripts/sync-demo-lib.sh,
                       demo/assets/musterbox/ (synced copy),
                       demo/assets/scripts/Demo.ts, package.json, tsconfig*
examples/cocos-basic/  assets/scripts/MusterBoxBasic.ts, README.md
scripts/               check-sdk-boundaries.sh (3b + section-4 fixes)
docs/                  decisions/ADR-090, SDK_BOUNDARIES.md, decisions/README.md
CHANGELOG.md           [Unreleased] Added (Cocos 25A)
```

Next step when Cocos Creator is available: run `bash scripts/build-cocos-html5.sh --smoke`
and record the browser-smoke result in the certification trail.
