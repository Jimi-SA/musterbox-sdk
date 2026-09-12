# MusterBox Cocos — Release Notes

## 1.0.0 (2026-08-04)

First certified GA release of the Cocos Creator adapter. A thin, stateless
Layer-3 relay over the MusterBox **web facade seam** (ADR-090) and the certified
`@musterbox/sdk-js` + `@musterbox/sdk-wasm` packages (import-mapped by the
MusterBox build template). All business logic, transport, retries, and purchase
orchestration live in the Rust SDK (ADR-081/082/083).

### New in this release

- **Cocos Creator Component** — `@ccclass('MusterBox')` component that owns a
  `LifecycleManager` and an `EventDispatcher`; `update()` drains the outbox every
  frame and `onDestroy()` shuts the runtime down cleanly.
- **Build-template integration** — `demo/build-templates/web-desktop/index.html`
  installs the `window.MusterBoxWeb` facade over an import map; the adapter
  relays JSON strings through it and performs no networking, storage, or
  credential handling.
- **Config forward seam** — `forwardConfig` passes the `MusterBoxConfig` verbatim
  to the runtime (no defaults, no validation, no drift).
- **Delivery-class events** — `SdkEvent { deliveryClass, emittedAtMs, event }`
  dispatched to `critical`/`operational`/`diagnostic` buckets **and** `'*'`;
  zero-allocation per-frame emit; pure narrowers (`getSdkEventTag`, `isKnownTag`,
  `isCommandProcessed`, `commandPayload`, `isTimerExecuted`, `timerTag`,
  `toPayload`).
- **Typed error fidelity** — adapter-local codes (`NOT_AVAILABLE`,
  `NOT_INITIALIZED`, `NOT_STARTED`, `INTERNAL`) plus the 13 stable runtime codes;
  a missing build template produces an actionable message.
- **Compile-time compatibility guard** — `tests/types.compat.ts` enforces mutual
  assignability with `@musterbox/sdk-ts` for `Config`, `SdkEvent`,
  `RuntimeStatus`, `SessionInfo`, `Diagnostics`, `SubmitResult`.
- **Packaging** — self-contained npm-style tarball (engine-agnostic sources +
  `cc`-shim typing + build template + README), 34 files / 84.6 kB, verified
  sha256 `83293456…a76c` pinned in `dist/manifests/compatibility-manifest.json`.
- **Docs** — 11-guide set in `docs/cocos/` (install, config, auth, lifecycle,
  events, API reference, deployment, troubleshooting, best practices, release
  notes, known limitations).
- **Samples** — `cocos-basic`, `cocos-events`, `cocos-auth` (restore-session),
  and `cocos-purchases` (honest web/native purchase boundary).

### Supported platforms

| Target | Status |
|---|---|
| Cocos Creator 3.8.x (web-desktop, WebGL) | Certified (3.8.8 reference) |
| Other Web/MiniGame targets with ES modules + Wasm | Supported (documented floor: ES2020) |
| Native (iOS/Android desktop) Cocos targets | Not in this release — purchase API is the native C ABI 1.2.0 surface |

### Requirements

- Cocos Creator **3.8.x**.
- MusterBox SDK **1.0.0** web packages (`@musterbox/sdk-js` +
  `@musterbox/sdk-wasm`), served at the import-map URLs (build template
  defaults to `/packages/...`).
- Node.js 20+ only when building/testing the adapter from the repository; the
  published package has no Node runtime requirement.

### Certification

- Adapter boundary: `check-sdk-boundaries.sh` PASS (0 errors).
- Rust workspace: **935 tests pass**; `cargo fmt --check` and
  `cargo clippy --all-features -D warnings` clean; certification crate 11/11.
- Adapter: **61 unit tests** + **16-assertion real-wasm browser smoke** in
  headless Chromium PASS.
- Wasm artifacts: `check-wasm-artifacts.sh` OK (13 frozen exports).
- Packaging: tarball sha256 **matches** the compatibility manifest; repack is
  byte-identical (reproducible); `SHA256SUMS` **25/25** verified.
- Docs/samples: demo + 4 samples typecheck clean against `cc-shim.d.ts`; all
  `docs/cocos/` docs audited, drift corrected.

See `KNOWN_LIMITATIONS.md` for the current limitation list and `docs/cocos/` for
the full guide set. Verdict for 25C: **PASS**.
