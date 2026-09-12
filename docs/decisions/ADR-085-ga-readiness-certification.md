# ADR-085: General Availability Readiness Certification

**Status:** Accepted
**Date:** 2026-08-03
**Deciders:** SDK Architecture Team, Release Engineering, Security Team
**Tags:** certification, ga, readiness, documentation, verification, release

## Context

After Prompts 22A–22E the SDK implementation, ABI, adapters, packaging and
release pipeline are coherent and verified. What remained unformalized was the
**release-blocking definition of "ready for general availability"**: a single,
documented, machine-verifiable set of criteria that the 1.0.0 line must satisfy,
plus an evidence trail that future releases can re-run.

Before this ADR, readiness was implied by the sum of ADR-076 (production
certification gate), ADR-084 (release packaging integrity) and ad-hoc audits.
There was no decision record stating:

- which documentation must exactly match the implementation,
- which versions must be consistent and where their canonical sources live,
- what a first-time developer must be able to do from documentation alone,
- and what evidence set constitutes the GA certification.

## Decision

The MusterBox SDK **1.0.0** is certified **General Availability Ready** when
**all** of the following gates hold. A failure in any gate blocks the 1.0 line
and every subsequent release until re-certified.

### 1. Documentation matches implementation (Prompt 22F)

- Every public document reflects the current SDK; no obsolete APIs, removed
  flags, stale config formats, fabricated error codes, or dead documentation
  remain.
- Every documented API exists with the documented signature; APIs that no
  longer exist are removed from docs.
- Every example reflects the real APIs (no placeholders or pseudocode).
- Evidence: `reports/PROMPT_22F_DOCUMENT_DRIFT_REPORT.md`,
  `reports/PROMPT_22F_PUBLIC_API_DOC_REPORT.md`,
  `reports/PROMPT_22F_EXAMPLES_REPORT.md`,
  `reports/PROMPT_22F_DOCUMENT_INDEX.md`.

### 2. Version consistency (Prompt 22F P3)

- SDK version `1.0.0` is a single workspace source
  (`[workspace.package] version`); all crates, adapters, packages and
  artifacts derive from it.
- ABI `1.1.0` (`ABI_VERSION_*` in `musterbox-sdk`/`musterbox-ffi`), protocol
  `1.0` (two-part, `musterbox-protocol`), config schema `1`.
- No conflicting version remains in docs, manifests, matrix, or artifacts.
- Evidence: `reports/PROMPT_22F_VERSION_AUDIT.md` (known code-level
  discrepancies D1/D2 are tracked follow-ups, not release blockers).

### 3. ADR chain is coherent (Prompt 22F P4)

- The required chain ADR-048 → ADR-081 → ADR-082 → ADR-083 → ADR-084 is
  internally consistent, cross-referenced, and supersedes nothing incorrectly.
- This ADR (085) continues the chain.
- Evidence: `reports/PROMPT_22F_ADR_AUDIT.md`.

### 4. First-time developer journey works from docs alone (Prompt 22F P8)

A new developer can complete: discover → install → configure → authenticate →
initialize → receive events → shutdown, using documentation only, without
fabricated or placeholder APIs.
- Evidence: `reports/PROMPT_22F_DX_CERTIFICATION.md`.

### 5. Production gates pass (ADR-076) and release is verifiable (ADR-084)

- `cargo fmt --check`, clippy `-D warnings`, workspace tests, doc build.
- `musterbox certify --suite all --matrix` verdict `PRODUCTION READY`.
- `scripts/check-sdk-boundaries.sh`, `scripts/check-abi-symbols.sh`,
  `scripts/check-secrets.sh`, `scripts/check-isolation.sh`.
- Release layout, checksums and manifest self-verify (ADR-084).
- Evidence: `reports/PROMPT_22F_DOCUMENTATION_CERTIFICATION.md`, `reports/certification/`.

### 6. Repository is open-source publication ready (Prompt 22F P9)

- README, CONTRIBUTING, LICENSE, SECURITY, CODE_OF_CONDUCT are present and
  consistent; no internal-only documentation leaks.
- Evidence: `reports/PROMPT_22F_OPEN_SOURCE_READINESS.md`.

## Consequences

### Positive

- **One definition of "GA"** — the criteria are enumerated, evidence-backed,
  and re-runnable for every future release.
- **Documentation is part of the release contract** — drift is now a release
  blocker, not a cleanup task.
- **Certified developer journey** — on-boarding is predictable and
  documentation-only verifiable.
- **Clear evidence trail** — the 22F report set is the canonical GA audit
  bundle, indexed from this ADR.

### Negative

- Certification is documentation- and verification-level; interactive
  on-device engine validation (Unity/Godot editor runs) remains out of scope
  of the automated gate (unchanged from ADR-076/075 known limitations).
- The two tracked code-level discrepancies (three-part core protocol version
  display; matrix platform set vs shipped 7-target set) are follow-ups, not
  blockers; they must be resolved before the next minor release.

### Mitigations

- Follow-ups are tracked in `reports/PROMPT_22F_VERSION_AUDIT.md` (D1, D2) and
  `reports/PROMPT_22F_REPOSITORY_HYGIENE.md`.
- Re-certification for future releases re-runs the 22F gate list; the
  documentation index (`PROMPT_22F_DOCUMENT_INDEX.md`) makes the surface to
  re-check explicit.

## Related

- ADR-048 (C ABI boundary) — ABI contract certified by this decision.
- ADR-074 / ADR-075 / ADR-076 — certification suite, matrix, and production
  gate that this decision relies on.
- ADR-081 / ADR-082 / ADR-083 — architecture boundaries, production
  authentication, boundary enforcement.
- ADR-084 — release packaging and distribution integrity.
- `reports/PROMPT_22F_*.md` — the GA evidence bundle.
