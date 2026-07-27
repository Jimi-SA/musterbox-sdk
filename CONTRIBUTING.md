# Contributing to MusterBox SDK

Thank you for considering contributing.

## Requirements

All contributions must:

1. **Maintain architecture compliance.** Follow the architecture contract and ADRs.
2. **Include tests** for behavioral changes.
3. **Include ADRs** for major architectural changes.
4. **Avoid backend coupling.** No imports from backend repositories.
5. **Avoid hidden business logic.** All logic must be documented and reviewed.
6. **Avoid unreviewed `unsafe` code.** `unsafe` is restricted to `musterbox-ffi`.
7. **Avoid unreviewed dependencies.** New dependencies require discussion.
8. **Avoid secret material.** No credentials, keys, or seeds in source or tests.
9. **Document public interfaces.** Public items must have doc comments.
10. **Include changelog entries** where required.

## Engine Adapter Rules

Engine adapters must:

- Be thin wrappers that translate types and events
- Not duplicate Rust core logic
- Not contain authentication, retry, or protocol logic
- Handle only engine-specific lifecycle and threading concerns

## Development Workflow

```bash
# Before submitting
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
bash scripts/check-isolation.sh
```

## Code Style

- Follow `rustfmt` defaults (see `rustfmt.toml`)
- Address all Clippy warnings (warnings are errors in CI)
- Prefer explicit types over inference where it aids readability
- Use `thiserror` for error types
- Prefix test functions with descriptive context

## ADR Process

For significant changes:

1. Create a new ADR in `docs/decisions/`
2. Use the next sequential number
3. Follow the format of existing ADRs
4. Submit for review with your PR
