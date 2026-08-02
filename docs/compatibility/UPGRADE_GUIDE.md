# Upgrade Guide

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
