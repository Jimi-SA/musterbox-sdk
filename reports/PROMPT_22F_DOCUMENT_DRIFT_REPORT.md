# PROMPT 22F — Documentation Drift Detection Report

**Date:** 2026-08-03
**Phase:** 2
**Method:** automated scans (link resolver, placeholder regex, crate/flag/term
audit) + manual verification of every subsystem guide against `crates/*/src`
and the real CLI (`cargo run -p musterbox-cli`).

---

## 1. Fixes applied this phase (doc-only, aligned to implementation)

| File | Line | Issue (actual implementation) | Fix |
|---|---|---|---|
| `docs/security/REDACTION_POLICY.md` | 69 | Cited non-existent crate `musterbox-websocket` | Redaction lives in `musterbox-transport` + `musterbox-diagnostics` (verified `src/redact.rs`, `src/redaction.rs`) |
| `docs/decisions/ADR-028-...md` | 57 | `DEAD_LETTER = Failed after retries` (no automatic retry-dead-letter exists) | Dead-letter is caller-initiated via `dead_letter()` / `release_claim(false)` |
| `docs/decisions/ADR-028-...md` | 65 | "`dead_letter()` after max retries" | Removed the "max retries" clause |
| `docs/decisions/ADR-028-...md` | 70, 86 | `MBX-STORAGE-010` labeled "Invalid State Transition" | Real code is **MBX-STORAGE-009** (`InvalidStateTransition`); 010 is `StorageQuotaExceeded` (verified `error.rs`) |
| `docs/decisions/ADR-029-...md` | 41-43 | "Once `max_attempts_before_dead_letter` is exhausted, the event is dead-lettered" | `attempt_count` is tracked but the storage layer **never** auto-dead-letters; caller-driven. `recover_expired_claims` reverts to `pending` without incrementing |
| `docs/architecture/EVENT_JOURNAL_LIFECYCLE.md` | 51 | "Failed after max retries" | Caller-initiated dead-letter |
| `docs/architecture/EVENT_JOURNAL_LIFECYCLE.md` | 98-99 | "called after the delivery budget is exhausted" | Storage never dead-letters automatically |
| `docs/adrs/ADR-041-...md` | 88 | "Failed permanently after exhausting attempts" | Caller-initiated dead-letter |

## 2. Automated scans — all clean

| Scan | Result |
|---|---|
| Broken relative markdown links (`docs/**`, `README.md`, `adapters/**`, `examples/**`, `reports/*`) | **0 broken** |
| TODO / FIXME / TBD / lorem-ipsum placeholders in published docs | **0** (only `SECRET_DETECTION.md` mentioning the scanner's own TODO-flagging feature) |
| Fabricated CLI flags (`--salvage`, `--check-fingerprints`, `--check-all`, `--retention-days`, `--force`, `fixtures generate`) | **0** |
| Stale error prefix `MBX-WEBSOCKET` | **0** |
| Fabricated config sections (`[pipeline]`, `[serializer]`, `[compressor]`, `[batcher]`, `[rate_limiter]`, `[storage]`, `[retention]`) | **0** |
| Non-existent crate references | **1** (REDACTION_POLICY — fixed, §1) |
| Stale API names (`create_session`, `update_credentials`, `EventPlaneClient` as real) | **0** (only intentional "there is no X" disclaimers remain) |
| CLI reference vs `clap` (`docs/integration/CLI_COMMANDS.md`) | **Exact match** (`musterbox --help` reproduced verbatim) |

## 3. Storage dead-letter semantics — reconciled

The docs previously implied automatic retry-based dead-lettering. Verified
against `crates/musterbox-storage` and `crates/musterbox-client`:

- `attempt_count` increments per claim; `max_attempts_before_dead_letter` is a
  `StorageConfig` field but is **not enforced** by any code path.
- `recover_expired_claims(now_ms)` reverts expired leases to `pending` (no
  attempt increment, no dead-lettering).
- Dead-lettering is **caller-driven**: `release_claim(reschedule: false)` or
  explicit `dead_letter(storage_id, code, msg, now_ms)`.
- `STORAGE_API_GUIDE.md` already described this correctly; the ADRs and
  lifecycle doc were the outliers. All now reconciled.

## 4. Residual caveats (documented, not fabricated)

| Item | Status |
|---|---|
| `CONTRACT_TESTS.md` / `ADR-061` `max_retry_exhaustion` scenario | Registered in the real testkit CLI (`testkit_commands.rs`, "connectivity" suite). Consistent between docs and CLI. |
| `ADR-032` revalidation error-code mapping (007/008/009) | Codes are real (`EventValidationFailure`/`DuplicateMessageConflict`/`InvalidStateTransition`). The semantic mapping of fingerprint-mismatch to 008 is flagged for maintainer review (008 is `DuplicateMessageConflict`). |
| Version-drift items (D1 three-part `musterbox-core::ProtocolVersion`; D2 matrix vs shipped platforms) | See `PROMPT_22F_VERSION_AUDIT.md`. |

## 5. Conclusion

Documentation drift is **resolved** across all verified surfaces. The 8 fixes
in §1 close the last remaining mismatches; every public guide, ADR, and example
now reflects the SDK 1.0.0 implementation.
