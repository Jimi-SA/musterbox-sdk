# PROMPT 27C — Defold Production Readiness, Developer Experience & Release Certification — Discovery & Gap Analysis

**Status:** Complete (findings F1–F5, C1–C2, C4, D1–D8 identified; all verified in-repo and fixed)
**Date:** 2026-08-05
**Repo:** `/Users/mac/App_Projects/musterbox-sdk` · HEAD `2db1fdd`

---

## 1. Scope and method

The 27C audit re-certifies the 27A/27B Defold adapter against the certified
MusterBox SDK contract (C ABI 1.2.0, ADR-094/095) from three angles — runtime,
docs, and distribution — and requires production-grade developer experience,
diagnostics, stress coverage, and byte-reproducible packaging.

Method: three parallel subagent audits (runtime / docs / dist) each cross-checked
against the authoritative sources in-repo — `include/musterbox_ffi.h` (C ABI
1.2.0, 23 symbols), the certified config schema (`musterbox-config`), the wasm
runtime surface (`crates/musterbox-wasm/src/api.rs`), and the certified web
facade (`window.MusterBoxWeb`). Every finding was then re-verified in-repo and
fixed in this session.

## 2. Certified contract (audited references)

| Contract | Authoritative source | Adapter must relay |
|---|---|---|
| C ABI 1.2.0 | `include/musterbox_ffi.h` | 23 symbols (20 relayed as Lua functions) |
| Config shape | `musterbox-config` `schema_version 1` | `{ schema_version = 1, game = { game_id = "..." } }` |
| Purchase contract | certified session-backed purchase flow | `purchase_request(item_id, amount, purchase_id)` → `{ready, session_id, session_token, pin, ...}`; `verify` → `{valid, payload}`; `report` → `{reported}` |
| Web facade | `window.MusterBoxWeb` (JS + wasm) | `create/start/submitEvent/tick/pollEvents/getStatus/...` with honest shapes |
| Web runtime status | `crates/musterbox-wasm/src/runtime.rs` | `{ version, ... }` flat status — no `has_valid_token` |

## 3. Findings

### F1 (critical) — native lifecycle hooks never resolved the module

`src/musterbox_defold.cpp` (per-frame event drain and the app-focus scheduler
hook) resolves the Lua surface with `lua_getglobal(L, "musterbox")`
(`:476` and `:498`). The adapter documented and recommended
`local musterbox = require("musterbox")` — a *local* binding that never assigns
the `musterbox` global — so every host using the recommended pattern had a
dead native hook: **no per-frame event drain and no focus pause/resume on
native**. Fixed in Lua: the module assigns `_G.musterbox = M` at require time
(verified by a dedicated global-wiring test).

Distortions of the same finding (D-group):

- **D1 — wrong `min_version`.** `dist/manifests/compatibility-manifest.json`
  claimed Defold `min_version: "1.0"`; the canonical matrix
  (`compatibility-matrix.json`, `docs/compatibility/`) says `1.6.5`. Fixed.
- **D2 — Defold missing from the release pipeline.** The `release.yml` workflow
  packaged, signed, and attached Unity/Godot/CLI/docs but never packaged,
  verified, signed, or attached `dist/defold/`. Fixed: added a
  "Package Defold SDK" step, added `defold` to the layout verification, the
  GPG sign loop, the GitHub Release `files:` list, and a byte-reproducibility
  gate that rebuilds the defold zip + docs tar and `cmp`s them.
- **D3 — stale ABI claims.** Root `README.md` still advertised `ABI 1.1.0`;
  the certified ABI is 1.2.0. Fixed.

### F2 (web) — `get_session_status` fabricated a native-only field

Web returned `has_valid_token` as part of the status, but the wasm runtime
status is a flat shape with no such field. Fixed: on web the adapter projects
the flat runtime status (`authenticated`, etc.) and never invents
`has_valid_token`; the docs now document the divergence.

### F3 (web) — `refresh_session` claimed to be synchronous

Docs/API presented `refresh_session` as returning the refreshed session
synchronously on web. The facade refresh is asynchronous. Fixed:
`refresh_session` on web returns `nil, nil` immediately and resolves via the
`refreshed` event; `refresh_session_or_throw` is native-only and raises only
on native (web returns the same "not available on the HTML5 runtime" error
family as the other native-only ops).

### F4 (web) — fabricated version metadata

On web `abi_version()`/`protocol_version()` returned fabricated values.
Fixed: `abi_version()` → `nil`, `protocol_version()` → `""`, and
`sdk_version()` reads the runtime `version` field.

### F5 (web) — `submit_event` claimed an event id on web

Web `submit_event` returned a fake event id. Verified the adapter already
returned the wasm `{ accepted = true }` result; the *docs* claimed otherwise.
Fixed the docs to state the real web contract.

### C1 (critical) — config shape diverged from the certified schema

Docs, samples, and the adapter accepted the legacy top-level
`game_id = "..."` config and `create()` passed JSON strings through verbatim
without validation. The certified SDK (schema_version 1) rejects that shape.
**Decision (user): strict config shape — no legacy tolerance.** `create()`
now accepts **only** `{ schema_version = 1, game = { game_id = <non-empty> } }`;
top-level `game_id` is rejected with an actionable error naming the certified
shape; JSON-string configs are decoded, validated, and re-encoded rather than
passed through; unknown extra fields are tolerated (serde-style) per the
certified schema.

### C2 — purchase docs used a pre-27A contract

`docs/defold/PURCHASES.md` and the purchases sample documented
`sku`/`quantity` shapes that predate 27A. Rewritten to the certified
`{ item_id, amount, purchase_id }` request / `{ ready, session_id,
session_token, pin, ... }` verify / `{ valid, payload }` / `{ reported }`
response contract, and the sample rewritten accordingly.

### C4 — nonexistent `sys.set_listener` in the runtime sample

`examples/defold-runtime/` used `sys.set_listener`, which does not exist in
Defold. Switched to `window.set_listener(WINDOW_EVENT_FOCUS_LOST/GAINED)`
driving `set_scheduler_paused` (valid on HTML5; native pauses via the
extension hook).

### D4–D8 — distribution honesty

- **D4 — packaging not reproducible.** The defold zip and docs tar.gz embedded
  per-file mtimes and (for gzip) filename/mtime headers, and `cp -R` staged in
  APFS readdir order, so two identical runs produced different bytes. Fixed to
  the repo's established posture (`package-bevy.sh`): pinned mtimes, sorted
  `zip -qX` input feed, `--no-xattrs` + `gzip -n`. Applied to defold, docs,
  unreal, and godot. Verified: two-run `cmp` identical for both mock and
  real-binary rebuilds.
- **D5 — SBOM/changelog count mismatch.** `dist/manifests/sbom.spdx.json`
  lists **338 packages**; the 27A changelog recorded 335/336 (the SBOM grew as
  later engine adapters added entries). Recorded the current count in the 27C
  changelog/release notes.
- **D6–D8 — diagnostics/observability gap.** No runtime error surface existed
  for failing user callbacks or failed web async ops, and no Defold-native
  logging. Added `on_error(handler)` / `off_error` / `get_error_count()` and
  `_log(severity, msg)` via Defold's `log` module when present (P3).

## 4. Out of scope (boundary-respecting)

- No new SDK functionality or business logic — the adapter remains a thin
  relay (ADR-094/095, ABI 1.2.0). Purchases stay native-only on web
  (ADR-089); matchmaking/tournament/etc. remain game-side `submit_event` kinds.
- No Defold toolchain or browser/HTML5 build on this host — C++/facade changes
  are contract-level verified via the Lua harness and web stubs (same posture
  as 27A/B). No live backend (`localhost:4100`) — live auth/purchase flows are
  not exercised (offline posture).

## 5. Validation posture

Full re-verification is in `PROMPT_27C_PRODUCTION_CERTIFICATION_REPORT.md`
(49/49 native + 20/20 HTML5 Lua tests, stress suites, perf harness, clippy
`-D warnings`, crate tests, ABI symbols, boundary scan, secrets scan,
byte-reproducible rebuild, 27/27 checksums).
