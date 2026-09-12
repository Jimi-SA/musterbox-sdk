# Certification Suite

The certification suite is the release-blocking quality gate for the
MusterBox SDK. It is deterministic, fully offline, and executed entirely
in-process against the real SDK crates.

## Overview

- **Crate:** `musterbox-certification`
- **Suite size:** 54 tests across 9 categories
- **Verdict:** `PRODUCTION READY` or `NOT READY`
- **Runtime:** full suite `< 5 min` (measured ~0.2 s), smoke `< 30 s`
- **Network:** none — no scenario contacts a backend

## Running the suite

From the repository root:

```bash
./scripts/run-certification.sh            # full suite + matrix + report
./target/debug/musterbox certify --suite all      # full suite
./target/debug/musterbox certify --suite smoke    # fast smoke subset
./target/debug/musterbox certify --category events
./target/debug/musterbox certify --suite all --json --matrix --verbose
```

Flags:

| Flag | Meaning |
|---|---|
| `--suite all\|smoke` | `all` (default) runs 54 tests; `smoke` runs 9 (one per category) |
| `--category <name>` | Run a single category (overrides `--suite`) |
| `--output <path>` | Markdown report path (default `reports/certification/CERTIFICATION_REPORT.md`) |
| `--json` | Emit the summary as JSON on stdout |
| `--matrix` | Write `compatibility-matrix.json` at the repository root |
| `--verbose` | Print one line per test |

Exit code is `0` only when the verdict is `PRODUCTION READY`; otherwise `1`.

## Categories

| Code | Name | Tests | Scenario coverage |
|---|---|---|---|
| `INST` | installation | 4 | identity constants, required crates, version alignment, config contract |
| `LIFE` | lifecycle | 5 | transitions, duplicate start, pre-start rejection, graceful/immediate shutdown |
| `NET` | network | 5 | retry classification, retry bounds, idempotency keys, backoff, endpoint safety |
| `SESS` | session | 6 | authentication, refresh, single-flight, logout/revoke, expiry, redaction |
| `EVT` | events | 7 | acceptance, delivery, ordering, validation, backpressure, journal, bundles |
| `PROT` | protocol | 6 | negotiation, version rules, partial compat, envelopes, inbound validation |
| `PLAT` | platform | 6 | engine minimums/versions, platforms, backend minimum, checksums |
| `CONF` | config | 6 | default validity, warnings, rejection, modes, redaction, parsing |
| `SEC` | security | 7 | secret detection, redaction, offline operation, panic containment, FFI |

## Determinism rules

- Scenario closures use only fixture-generated input.
- No `thread::sleep` beyond sub-second bounds; no wall-clock assertions.
- `RetryPolicy` jitter is only asserted within its deterministic bounds.
- Deliberate boundary-panic scenarios suppress the panic hook and are
  recorded as contained `ERROR`s.
- Verdicts are derived solely from pass/fail/error counts.

## Reports

The Markdown report includes the suite selector, totals, executive
summary, per-category and per-test tables, the compatibility matrix, the
verdict, and sign-off. `--json` emits the same data machine-readably.

See `docs/operations/PRODUCTION_READINESS.md` for how the suite is used as
a staging gate.

## Web/WASM certification (Prompt 23 series)

The in-process suite above certifies the Rust core. The **web stack** has its
own deterministic, offline certification gates (ADR-086/087), all documented in
`docs/wasm/BROWSER_VALIDATION.md` and evidenced in the `reports/PROMPT_23C_*`
bundle:

```bash
node scripts/browser-smoke.mjs --all            # 6 web targets, Chromium
node scripts/browser-integration.mjs            # 27 scenarios, 3 engines
bash scripts/ts-certification.sh                # JS/TS API surface cells
bash scripts/build-godot-html5.sh               # godot export + artifact gate
```

The Godot HTML5 smoke gate additionally requires `title=PASS` **and** a
non-empty `#result` so a shell-level false positive cannot satisfy it. The
`browser-smoke` job runs the 5 buildable targets on every CI push/PR to `main`.
