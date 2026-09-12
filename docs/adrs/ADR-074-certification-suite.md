# ADR-074: Deterministic Offline Certification Suite

## Status

Accepted

## Context

The release pipeline (ADR-071–073) can produce artifacts, but nothing before
Prompt 13 established whether those artifacts are *safe to ship*. Quality
gates stopped at "tests pass and lints are clean"; they did not certify the
product's production contract: engine compatibility, backend requirements,
security posture, and the offline guarantee.

A production SDK must also certify *negatively*: that invalid input is
rejected, that panics are contained, that nothing phones home, and that
version contracts hold. These checks are not unit tests — they form a
release-blocking acceptance gate.

## Decision

Introduce a dedicated `musterbox-certification` crate that owns a
deterministic, offline certification suite of **54 tests across 9
categories**:

| Category | Code | Tests | Covers |
|---|---|---|---|
| Installation | `INST` | 4 | SDK identity, crate presence, version alignment, config contract |
| Lifecycle | `LIFE` | 5 | start/stop, duplicate start, pre-start rejection, shutdown modes |
| Network | `NET` | 5 | retry classification, retry bounds, idempotency, backoff, endpoint safety |
| Session | `SESS` | 6 | lifecycle, refresh, single-flight, logout/revoke, expiry, redaction |
| Events | `EVT` | 7 | acceptance, delivery, ordering, validation, backpressure, journal, bundles |
| Protocol | `PROT` | 6 | negotiation, version rules, partial compat, envelopes, validation |
| Platform | `PLAT` | 8 | engine minimums, versions, platforms, backend minimum, checksums, ABI surface |
| Configuration | `CONF` | 6 | default validity, warnings, rejection, modes, redaction, parsing |
| Security | `SEC` | 7 | secret detection, redaction, offline operation, panic containment, FFI |

Key properties:

1. **Deterministic** — scenarios use only fixture data; no randomness, no
   wall-clock dependence, no network. `RetryPolicy` jitter is asserted only
   within its deterministic bounds.
2. **Panic-safe** — the runner executes every scenario inside
   `catch_unwind`; a panicked scenario is recorded as `ERROR`, never aborts
   the run. Deliberate boundary-panic scenarios suppress the panic hook so
   intentional panics produce no output noise.
3. **Verdict-derived** — `CertificationVerdict::ProductionReady` is granted
   only when `failed == 0 && errors == 0 && passed > 0`.
4. **Fast** — the full suite runs in well under five minutes (measured
   ~220 ms); a 9-test smoke subset (one per category) runs in under thirty
   seconds.
5. **Real code paths** — scenarios exercise the actual SDK, session,
   transport, protocol, config, storage, diagnostics, and FFI crates, not
   mocks.

The CLI exposes the suite as `musterbox certify` with `--suite all|smoke`,
`--category`, `--output`, `--json`, `--matrix`, and `--verbose`. Exit code
is `0` only when the verdict is `PRODUCTION READY`.

## Consequences

### Positive

- A single command answers "is this release safe to ship?".
- Negative-path certification (rejections, panics, offline operation) is
  mechanically enforced.
- The smoke subset gives fast pre-release feedback without weakening the
  full gate.

### Negative

- The suite is offline-only; network-dependent behaviors are documented as
  known limitations rather than certified live.
- A new crate adds to the workspace build and review surface.

### Mitigations

- Timing constraints are enforced by tests (`< 30 s` smoke, `< 5 min`
  full).
- Scenario determinism is reviewed as part of the crate; adapter code is
  never modified (see ADR-076).
