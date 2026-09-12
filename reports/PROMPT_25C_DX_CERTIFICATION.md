# PROMPT 25C — Cocos Adapter DX Certification

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Scope:** 25C P11 — developer experience of the Cocos adapter
(`@musterbox/cocos`, SDK 1.0.0): first-time journey, documentation, samples,
type safety, and error-message quality.
**Method:** walked every documented step against the implemented API; typechecked
the demo + all four samples against `cc-shim.d.ts`; audited all 11 `docs/cocos/`
documents for drift vs source.
**Verdict:** **PASS** — a new integrator can install, configure, run, and
diagnose from the shipped docs and samples without consulting crate source.

---

## 1. First-Time Journey (mapped to shipped docs)

| # | Step | Where | Verified |
|---|---|---|---|
| 1 | Install the adapter | `INSTALL.md` (A: package copy, B: repo sync) | ✅ both paths documented |
| 2 | Install the build template | `INSTALL.md` §2 (import map → facade, ADR-090) | ✅ template checked into `demo/build-templates/web-desktop/` |
| 3 | Configure the SDK | `CONFIGURATION.md` — `forwardConfig` verbatim, no defaults/validation | ✅ matches `src/config.ts` |
| 4 | Authenticate | `AUTHENTICATION.md` — restore-session pattern | ✅ matches `authenticate`/`refresh` API |
| 5 | Initialize | `QUICKSTART.md` — `initialize → start` | ✅ lifecycle order enforced by guards |
| 6 | Receive events | `EVENTS.md` — `SdkEvent { deliveryClass, emittedAtMs, event }`, `on(kind,…)`, pure narrowers | ✅ matches `src/events.ts` + `src/types.ts` |
| 7 | Submit events | `QUICKSTART.md` + `EVENTS.md` | ✅ `submitEvent(kind, payload)` |
| 8 | Purchases (native-only) | `cocos-purchases` sample + `EVENTS.md` boundary note | ✅ honest web/native boundary |
| 9 | Shut down cleanly | `LIFECYCLE.md` — `shutdown()` / `onDestroy()` | ✅ component destroy path warns on active runtime |
| 10 | Diagnose | `TROUBLESHOOTING.md` + `BEST_PRACTICES.md` | ✅ code-based, actionable |

## 2. Samples (all verified against the real API)

- `examples/cocos-basic` — initialize/start/submit via the Component.
- `examples/cocos-events` — narrowers (`getSdkEventTag`, `isKnownTag`,
  `isCommandProcessed`, `commandPayload`, `isTimerExecuted`, `timerTag`,
  `toPayload`) and `getSessionStatus()`.
- `examples/cocos-auth` — restore-session flow; comment corrected to the stable
  `backend-rejected` code.
- `examples/cocos-purchases` — explicit web/native purchase boundary (no fake
  success), consistent with the runtime surface.

**Result:** `tsc -p <harness>/tsconfig.json` (demo `assets/musterbox/` + all four
sample scripts + `Demo.ts` against `cc-shim.d.ts`) → **exit 0, 0 errors**.

## 3. Type Safety & Discoverability

- Full declaration surface ships in the package (`dist/*.d.ts` + `cc-shim.d.ts`),
  verified in the tarball contents.
- Compile-time drift guard `tests/types.compat.ts` enforces mutual assignability
  with `@musterbox/sdk-ts`.
- The `cc` engine dependency is satisfied by a minimal typed shim; the only file
  importing `cc` is `MusterBox.ts` (documented).

## 4. Error-Message Quality

- Missing-facade failure is actionable: `` `MusterBoxWeb is missing — use the
  MusterBox build-template (build-templates/web-desktop/index.html)` `` — matches
  `src/bridge.ts` and `INSTALL.md`/`TROUBLESHOOTING.md` rows.
- All lifecycle violations throw typed `MusterBoxError` (`NOT_INITIALIZED`,
  `NOT_STARTED`, …) with cause preserved; `TROUBLESHOOTING.md` maps each symptom
  to cause + fix.

## 5. Tooling

- `bash adapters/cocos/scripts/run-tests.sh` — unit + browser-smoke in one
  command.
- `node adapters/cocos/scripts/browser-smoke.mjs` — real-wasm Chromium gate
  (16 assertions, import map + facade, the exact production seam).
- `bash scripts/build-cocos-html5.sh` — artifact gate (`MusterBoxWeb` +
  importmap present in `build/web-desktop/index.html`).
- `bash adapters/cocos/scripts/sync-demo-lib.sh` — canonical source sync.

## 6. Documentation Certification

- All 11 `docs/cocos/` documents audited for drift tokens
  (`INVALID_ARGUMENT`, `AUTH_REJECTED`, `ALREADY_INITIALIZED`,
  `session-authenticated`, `session-expired`-as-emitted, `requestAnimationFrame`,
  config-builder wording): **zero stale references remain**. The
  `session-expired` mentions in `AUTHENTICATION.md`/`TROUBLESHOOTING.md` correctly
  state it is **not** emitted (expiry surfaces as `refresh-failed`, ADR-082).
- Five files were corrected during this certification: `ARCHITECTURE.md`,
  `API_REFERENCE.md`, `LIFECYCLE.md`, `DEPLOYMENT.md`, and the
  `cocos-auth` sample comment (see PROMPT_25C_PRODUCTION_CERTIFICATION_REPORT.md §P10).

## 7. Findings

1. **PASS** — Complete, code-accurate documentation set (11 guides).
2. **PASS** — Four working samples covering the full supported API.
3. **PASS** — Type-safe surface; demo + samples typecheck clean.
4. **PASS** — Actionable error messages match source strings.
5. **RESIDUAL** — Cocos Creator editor cannot run headless in this audit
   environment, so in-editor attachment UX was validated through the browser
   seam and unit harness instead (see KNOWN_LIMITATIONS §1).
