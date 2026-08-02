# Production Readiness

Production readiness is decided by the **five staging gates** (ADR-076).
A release candidate is accepted only when every gate passes in order. Any
failure stops the release.

## The five gates

### 1. Static analysis gate

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Both must exit `0`.

### 2. Test gate

```bash
cargo test --workspace --all-features
```

All suites (including doc-tests) must exit `0`.

### 3. Supply-chain gate

```bash
cargo deny check
cargo audit
```

`cargo deny check` covers advisories, bans, licenses, and sources;
`cargo audit` scans `Cargo.lock` for known vulnerabilities. Both must exit
`0`.

### 4. Certification gate

```bash
./scripts/run-certification.sh
```

Runs `musterbox certify --suite all --matrix`. Exit `0` requires 52/52
tests passed, 0 failed, 0 errored, verdict `PRODUCTION READY`. Timing
budgets:

| Check | Budget |
|---|---|
| Full certification suite | `< 5 min` |
| Smoke subset (`--suite smoke`) | `< 30 s` |
| Standalone compatibility matrix | `< 10 s` |

### 5. Artifact gate

Confirm the deliverables of the same run exist and carry the verdict:

- `reports/certification/CERTIFICATION_REPORT.md`
- `compatibility-matrix.json`

Both must state `PRODUCTION READY`.

## Verdict semantics

| Verdict | Condition | Meaning |
|---|---|---|
| `PRODUCTION READY` | `failed == 0 && errors == 0 && passed > 0` | Safe to distribute |
| `NOT READY` | any test failed or errored | Fix before release |

Verdicts are **derived only from test outcomes** — no report content and no
scenario can influence the verdict except through the counts.

## Non-goals

- The suite is offline; WebSocket connectivity and live backend behavior
  are certified by contract only (see the matrix's known limitations).
- Unity and Godot adapter packages are verified by contract; interactive
  on-device validation remains a manual step.

## Related

- `docs/operations/CERTIFICATION_SUITE.md` — running the suite
- `docs/compatibility/COMPATIBILITY_MATRIX.md` — the certified contract
- `docs/adrs/ADR-074-certification-suite.md`,
  `ADR-075-compatibility-matrix.md`, `ADR-076-production-certification-gate.md`
