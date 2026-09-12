# ADR-076: Production Certification Gate

## Status

Accepted

## Context

The release workflow (ADR-071) publishes when CI is green, but nothing
blocked a release that had regressions invisible to unit tests: a broken
engine contract, a leaked secret in debug output, an FFI ABI drift. Prompt
13 must make certification a **mandatory, release-blocking stage** rather
than a documentation exercise.

The certification suite (ADR-074) and compatibility matrix (ADR-075)
provide the machinery. This ADR defines the gate that uses them.

## Decision

Every release candidate passes the **five staging gates** in order. A
failure at any gate stops the release:

1. **Static analysis gate** — `cargo fmt --all -- --check` and
   `cargo clippy --workspace --all-targets --all-features -- -D warnings`
   must exit 0.
2. **Test gate** — `cargo test --workspace --all-features` must exit 0
   (all suites, including doc-tests).
3. **Supply-chain gate** — `cargo deny check` (advisories, bans,
   licenses, sources) and `cargo audit` must exit 0.
4. **Certification gate** — `musterbox certify --suite all --matrix`
   (wrapped by `scripts/run-certification.sh`) must exit 0 with verdict
   `PRODUCTION READY` (54/54 passed, 0 failed, 0 errored). Timing is
   bounded: full suite < 5 minutes, smoke subset < 30 seconds, standalone
   matrix < 10 seconds.
5. **Artifact gate** — the report
   (`reports/certification/CERTIFICATION_REPORT.md`) and the certified
   `compatibility-matrix.json` must be present and carry the `PRODUCTION
   READY` verdict of the same run.

Invariant: **verdicts are derived only from test outcomes.** No scenario
and no report may influence the verdict other than through pass/fail/error
counts. The certification crate modifies no adapter code (Unity / Godot)
and contacts no backend.

A non-ready verdict yields CLI exit code `1`, so CI treats certification as
a hard gate; `run-certification.sh` propagates that code.

## Consequences

### Positive

- Releases that fail certification simply do not happen.
- The gate is mechanically verifiable and timing-bounded, so it can run in
  CI on every release candidate without slowing the loop materially.
- Because verdicts are outcome-derived, the gate cannot be gamed by report
  content.

### Negative

- The five gates duplicate some checks already run in PR CI; the
  certification gate is intentionally redundant as the release-time
  authority.
- Adapter behavior is certified by contract only; interactive engine
  validation remains an on-device activity (documented as a known
  limitation in the matrix).

### Mitigations

- Gate scripts are thin wrappers over the CLI and existing tooling, so they
  stay cheap to maintain.
- Timing budgets are asserted by tests inside the certification crate,
  preventing silent suite growth.
