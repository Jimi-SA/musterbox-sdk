# Upgrade Guide

## JavaScript/TypeScript SDK + web engine adapters

The certified web stack (`@musterbox/sdk-js`, `@musterbox/sdk-wasm`,
`@musterbox/sdk-ts`, and the browser/Godot HTML5/Cocos web/Unity WebGL
adapters) ships as a single lockstep version (currently `1.0.0`):

- **Patch upgrades** are drop-in: swap the packages (import map or npm) and
  redeploy; no engine re-export needed.
- **Minor upgrades** may add facade surface (never remove); engine adapters
  should be re-exported after updating `@musterbox/sdk-wasm` so the new glue is
  embedded.
- **Major upgrades** break the JS facade and/or the wasm export contract
  (ADR-087). Re-export every engine target and re-run the browser validation
  suite before shipping.
- Verifying an upgrade: `node scripts/browser-smoke.mjs --all` (6/6) and
  `node scripts/browser-integration.mjs` (27/27) on the new package set.
- Godot HTML5 consumers re-export via `bash scripts/build-godot-html5.sh` after
  upgrading; the export gate asserts the embedded wasm/glue strings.

## 1.x → 1.x (minor/patch)

- No breaking ABI changes.
- SDK crate: bump version, recompile.
- FFI shared library: drop-in replacement.

## 1.x → 2.x (major)

### ABI breaking changes

- `musterbox_abi_version()` will return `2.x.x`.
- Engine plugins must check the ABI version before calling any function.
- Existing handles cannot be passed across major ABI versions.

### Migration steps

1. Update `musterbox_sdk` crate dependency to `"2"`.
2. Update FFI shared library to matching version.
3. Recompile engine plugin.
4. Verify `musterbox_abi_version()` returns `2.x.x`.
5. Run smoke test: `musterbox sdk smoke-test`.

### What does NOT change

- Protocol version (wire format) is independent.
- Configuration format is stable within a major version.
- Environment (sandbox/prod) is unaffected.
