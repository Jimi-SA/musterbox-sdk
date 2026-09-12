# PROMPT 25C — Cocos Adapter Architecture Audit

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** 25C P1 (SDK architecture) + P3 (engine integration) for the **Cocos**
adapter (`adapters/cocos/`, `@musterbox/cocos`, SDK 1.0.0). There is no Bevy
adapter / ADR-091 in this repository; 25A/25B covered Cocos, so 25C audits the
same adapter against the production-certification suite with ADR-091 → **ADR-090**
and "Bevy" → **Cocos**.
**Method:** source read of every `adapters/cocos/src/*.ts` file plus the demo's
build template and Component, against the certified runtime surface
(`crates/musterbox-wasm`, `crates/musterbox-sdk`, `crates/musterbox-ffi`) and the
ADR trail (081/082/083/084/086/089/090).
**Verdict:** **PASS** — architecture is a thin, stateless, Layer-3 relay over the
certified web facade seam (ADR-090); all business logic, transport, retries, and
purchase orchestration live in the Rust SDK.

---

## 1. Layer Model

The adapter is a three-layer stack; the Cocos surface is Layer 3 only:

| Layer | Component | Owner |
|---|---|---|
| L1 — Core | Rust SDK crates (`musterbox-sdk`, `musterbox-config`, `musterbox-protocol`, `musterbox-wasm`) | Rust, compiled to Wasm |
| L2 — Web seam | `window.MusterBoxWeb` facade installed by the build template (`adapters/cocos/demo/build-templates/web-desktop/index.html`) over the import-mapped `@musterbox/sdk-js` + `@musterbox/sdk-wasm` packages | certified JS/Wasm packages |
| L3 — Engine | `adapters/cocos/src/*` (TypeScript, engine-agnostic except `MusterBox.ts`) | Cocos adapter |

The adapter relays **JSON strings only** across the L2 seam (ADR-090). It performs
no parsing of event payloads beyond string round-tripping, no config validation,
no networking, and no storage access.

## 2. Module Inventory (`adapters/cocos/src/`)

| File | Responsibility | Stateless? |
|---|---|---|
| `MusterBox.ts` | `@ccclass('MusterBox')` `Component`; public facade class; owns a `LifecycleManager` | instance state = readiness flags only |
| `lifecycle.ts` | `LifecycleManager`: initialize/start/tick/poll/getStatus/getDiagnostics/shutdown, outbox drain | per-instance flags |
| `events.ts` | `EventDispatcher` (delivery-class buckets + `'*'`), pure narrowers (`getSdkEventTag`, `isKnownTag`, `isCommandProcessed`, `commandPayload`, `isTimerExecuted`, `timerTag`, `toPayload`) | zero-allocation per-frame dispatch |
| `config.ts` | `forwardConfig` — verbatim JSON passthrough; no defaults, no validation | pure function |
| `errors.ts` | `MusterBoxError` (code/message/cause) + `isMusterBoxError` | pure |
| `bridge.ts` | facade discovery + `setFacadeName` test hook; typed guard when template missing | module flag `facadeName` (test-only mutation) |
| `logging.ts` | forward-only logger (cc or console) | pure |
| `types.ts` | `MusterBoxWeb` interface (the L2 seam), `SdkEvent`, `RuntimeStatus`, `SessionInfo`, `Diagnostics`, `SubmitResult` | — |
| `version.ts` | `SDK_VERSION` constant | — |
| `index.ts` | public exports | — |

No source file contains endpoint literals, fetch/XHR, WebSocket, IndexedDB,
localStorage/sessionStorage/cookies, or `unsafe`.

## 3. Engine Integration — Cocos Creator mapping

| Bevy/ECS concept (25A reference) | Cocos Creator mapping (25C) |
|---|---|
| World / App | `MusterBox extends Component` attached to a scene node; headless self-attach path in the demo |
| System (game tick) | `update(dt)` — drains the adapter outbox to `EventDispatcher` every frame |
| Resources | singleton Component hosting one `LifecycleManager` + `EventDispatcher` |
| Events | `EventDispatcher` keyed by `deliveryClass` (`critical`/`operational`/`diagnostic`) **and** `'*'`; listeners unsubscribe via returned `off()` |
| Scheduling | per-frame via `update()`; async work (authenticate/refresh) via Promises/microtasks through the facade |
| Plugin system | N/A — Cocos has no plugin concept; the adapter ships as a library + Component + build template |

**E2E loop:** `onLoad`/caller → `initialize(config)` → `forwardConfig` JSON →
`MusterBoxWeb.create` → `start()` → per-frame `update()` drains queued events →
`on('*', …)` delivers `{ deliveryClass, emittedAtMs, event }` → `onDestroy()` calls
`shutdown()` and logs a static warning if the runtime was still active.

## 4. Threading / Async Model

- Single-threaded JS: everything on the main thread / Cocos game loop.
- `EventDispatcher.emit()` iterates a live `Set` (no snapshotting) — the
  documented zero-allocation per-frame dispatch. No `requestAnimationFrame`
  fallback exists in source (the earlier ARCHITECTURE.md claim was corrected).
- Async facade calls (`create`, `authenticate`, `refresh`, `logout`, `flush`,
  `shutdown`) are awaited; the adapter converts rejections to typed
  `MusterBoxError` via a single error-shape conversion in `bridge.ts`.

## 5. Statelessness & Ownership

- Adapter holds only: `ready`/`started` flags, the outbox, and listener sets.
  No caches, no timers, no connection state, no credential material.
- Session, token lifecycle, refresh thresholds, retries, and the queue live in
  the Rust runtime; the adapter never sees tokens (`SessionInfo` carries expiry
  metadata only).
- `initialize()` is idempotent while the component is alive (no
  `ALREADY_INITIALIZED`; verified by `lifecycle.test.ts` and the browser smoke).

## 6. Error Model (verified against thrown surface)

- Adapter-local codes actually thrown: `NOT_AVAILABLE` (facade missing),
  `NOT_INITIALIZED`, `NOT_STARTED`, `INTERNAL` (unmapped failure).
- Runtime-owned stable codes (13): `initialization-failed`, `not-running`,
  `already-running`, `invalid-config`, `pipeline-full`, `shutdown-timeout`,
  `session-not-authenticated`, `event-too-large`, `invalid-event-payload`,
  `transport-failed`, `backend-rejected`, `refresh-failed`, `internal`.
- `INVALID_ARGUMENT` / `AUTH_REJECTED` / `ALREADY_INITIALIZED` are **not** thrown;
  documentation referencing them was corrected (see PROMPT_25C_PRODUCTION_CERTIFICATION_REPORT.md §P10).

## 7. ADR Trail

ADR-081 (SDK layers), ADR-082 (auth/token lifecycle SDK-owned), ADR-083 (core owns
networking), ADR-084 (backend contract), ADR-086 (engine adapters as Layer-3
relays), ADR-089 (ABI 1.2.0; staged non-host artifacts remain 18-symbol 1.1.0),
ADR-090 (web facade seam; supersedes the draft that 25C would have consumed as
ADR-091). All audit findings are consistent with this trail.

## 8. Findings

1. **PASS** — Layer-3 relay, no business logic in the engine layer.
2. **PASS** — Stateless; no storage, networking, or credentials in adapter.
3. **PASS** — Component/update/onDestroy maps cleanly onto Cocos Creator life.
4. **PASS** — Error/tag surfaces match the runtime (verified in
   `crates/musterbox-wasm/src/runtime.rs` + `error.rs`).
5. **RESIDUAL** — The dist-level compatibility manifest still reports
   `ffi_abi_version 1.1.0` while the core ABI is 1.2.0; this is the documented
   ADR-089 staging residual (non-host artifacts refresh on the next release
   pipeline run) and does not affect the Cocos entry. See KNOWN_LIMITATIONS §4.
