# Development Documentation

This directory contains development workflow documentation for the MusterBox SDK.

## Developer Onboarding

- See `CONTRIBUTING.md` in the repository root for contribution guidelines
- See `scripts/verify-workspace.sh` for the workspace verification workflow
- See `.github/workflows/` for CI configuration
- See `docs/development/` in each crate's context for crate-specific guidance

## Building

The SDK is a Cargo workspace. From the repository root:

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Verification

- `scripts/verify-workspace.sh` — runs the full workspace verification (build, test, clippy, fmt, docs)
- `cargo run -p musterbox-cli -- doctor` — environment diagnostics
- `cargo run -p musterbox-cli -- certify` — production certification suite
