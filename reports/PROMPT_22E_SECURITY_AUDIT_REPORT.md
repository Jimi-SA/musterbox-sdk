# PROMPT 22E — Security & Integrity Audit Report

**Repo:** `/Users/mac/App_Projects/musterbox-sdk`
**Verdict:** **PASS** — no secrets, license-clean dependency set, no host-path
leaks in any distributable.

## 1. Secret scan

```
$ bash scripts/check-secrets.sh
Total potential secrets found: 0
PASSED: No secrets detected
```

The scanner covers API keys, tokens, AWS/cloud credentials, private keys,
`.env`/`.pem`/`.pfx` patterns and live-bearer/token literals across the repo
(including the staged `dist/`). **0 findings.**

## 2. License audit

```
$ cargo deny check licenses
licenses ok
```

- Allowlist updated in `deny.toml` to include **`MPL-2.0`** — required by
  **godot-rust 0.5.4** (OSI-approved weak copyleft) — unblocking the Godot
  adapter's dependency set.
- Remaining warnings are benign "license not encountered" notices, not
  failures. `scripts/check-licenses.sh` passes; the SBOM (329 packages) reflects
  the same license-clean set.

## 3. Path-leak audit (build-machine privacy)

Distribution must not leak the build machine's absolute paths. Hardening:

- `.cargo/config.toml` rustflags remap
  `/Users/mac/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f=/cargo/registry`
  and `/Users/mac/.rustup=/rustup` (path remapping is a rustc flag, not a
  Cargo profile key — the invalid key was removed from `Cargo.toml`).
- `xtask::strip_staticlib_debug` runs `llvm-strip --strip-debug` on every `.a`
  staged to `dist/` (DWARF inside `ring`/assembly members is not covered by
  remap-path-prefix). Tool resolution falls back to Homebrew `llvm@21`
  prefixes, so stripping works without a PATH export.

**Final scan (post-regeneration):** 0 `/Users/|/home/` refs across all sampled
shared libraries (darwin/linux/android/windows), all 6 staticlibs, and the
packaged CLI binary.

## 4. Boundary + isolation

- Authoritative boundary gate `check-sdk-boundaries.sh`: **PASSED** (0 errors)
  — only the SDK core reaches the network.
- Legacy `check-isolation.sh`: 14 flagged, all **confirmed false positives**
  (sanctioned `reqwest` usage in `musterbox-transport`, `tokio_tungstenite` in
  `musterbox-event-plane`, live-backend calls in `musterbox-e2e`). No real
  violation. CI runs it with an explicit known-false-positive guard.

## 5. Supply-chain integrity

- SBOM (SPDX-2.3, 329 pkgs) validated structurally.
- `SHA256SUMS` (19 entries) + manifest `artifact_hashes` (18 entries) agree
  (19/19 and 18/18), and both re-derive independently.
- CI GPG-signs the checksums/manifest before the draft release — the release is
  cryptographically attributable end-to-end.

## 6. Residuals

- Unity validation is static-only (editor unavailable in this environment);
  the C ABI contract is still gate-checked (18/18 symbols).
- Live e2e (4 tests) requires the backend at `localhost:4100`, currently down —
  unrelated to 22E.
