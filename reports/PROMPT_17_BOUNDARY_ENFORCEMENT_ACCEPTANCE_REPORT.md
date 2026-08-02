# Prompt 17 — Boundary Enforcement Acceptance Report

**Project:** Musterbox SDK — `/Users/mac/App_Projects/musterbox-sdk`
**Date:** 2026-08-01
**Scope:** Codify the SDK-as-facilitator / backend-as-authority boundary (ADR-077) and the MPC-only wallet mandate (ADR-078); update documentation; add negative static boundary tests; purge wallet/signing primitives from the product SDK.

> This is an internal acceptance report. Changes remain **uncommitted** per project rule (never `git add`). The purge scope is limited to the product SDK (`musterbox-sdk` + `musterbox-client`); the e2e harness (`musterbox-e2e`) and its backend-signing scripts are intentionally kept as-is so tests keep exercising the real backend contract.

---

## 1. Prerequisite gate

| Gate | Status |
|------|--------|
| Isolated staging stack reachable (backend :4100, Postgres :5434, Keycloak :8081, Solana :8899, Mailpit :8025) | **PASS** |
| Backend running with e2e USDC mint `GdnrCkzFhH2Z1LX1mktGnfjm6gV1dR8qrfvTWSYc6iAX` (pid 21662) | **PASS** |
| e2e Rust harness wired to staging stack (`MB_E2E_*` config) | **PASS** |

## 2. ADRs

| ADR | Title | Status |
|-----|-------|--------|
| ADR-077 | SDK-as-Facilitator / Backend-as-Authority | **Adopted** |
| ADR-078 | MPC-Only Wallet Mandate | **Adopted** |

- `docs/decisions/ADR-077-SDK-facilitator-backend-authority.md` — the SDK is a thin facilitator; all financial authority (PIN validation, signing, escrow, settlement) lives in the backend.
- `docs/decisions/ADR-078-MPC-only-wallet-mandate.md` — all wallets are MPC-managed; the SDK never generates, stores, or signs with raw private keys.

## 3. Documentation updates

| Document | Change |
|----------|--------|
| `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md` | Added **§4.1 Strictly Forbidden Actions** (5 rules: no local signing, no private-key/seed custody, no PIN handling, no tournament construction authority, no funds movement without backend) + items under "Forbidden Responsibilities". |
| `docs/integration/PURCHASE_FLOW_GUIDE.md` | Mermaid sequence + step-by-step; SDK only forwards, never validates PIN or signs. |
| `docs/security/WALLET_SECURITY_POLICY.md` | Mandate: "Seed phrases are never generated, stored, or exposed by the MusterBox SDK. All wallets are MPC-managed." |

## 4. Purge status (product SDK only)

- Target: `crates/musterbox-sdk/src` and `crates/musterbox-client/src`.
- Verification scan: `rg -i "seed.?phrase|mnemonic|local.?keypair|local.?sign|Keypair|partial_sign"` → **CLEAN** (no matches).
- Intentional exclusions:
  - Redaction allowlists (`musterbox-config` `validate.rs`/`redact.rs`, `musterbox-diagnostics` `redaction.rs`) retain seed-phrase terms as **security features** (to redact them) and are out of scope.
  - `musterbox-e2e` harness + `scripts/e2e/sign-withdrawal.mjs` retain backend-signing capability as the test fixture for the client-signs-tx contract; out of scope by decision.

## 5. Negative static boundary tests

File: `crates/musterbox-e2e/tests/boundary_enforcement.rs`

| Test | Assertion | Result |
|------|-----------|--------|
| `local_signing_is_rejected_by_absence` | No signing/Keypair primitives in product SDK sources | **PASS** |
| `tournament_construction_is_rejected_by_absence` | No tournament-construction authority in product SDK sources | **PASS** |
| `seed_phrase_terminology_is_absent` | No seed/mnemonic generation or custody terminology in product SDK sources | **PASS** |

## 6. Quality gates

| Gate | Command | Result |
|------|---------|--------|
| Format | `cargo fmt --all -- --check` | **PASS** (informational rustfmt escaped-newline warnings in `musterbox-storage/src/sqlite.rs` are pre-existing, non-fatal) |
| Lint | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | **PASS** |
| Tests | `cargo test --workspace --all-features` | **PASS** (117+ unit/integration tests across workspace green; one pre-existing flaky testkit test `endpoint_config_matches_request` passed on isolated rerun) |
| E2E | `cargo test -p musterbox-e2e` | **PASS** (keycloak auth, wallet lifecycle, tournament create+register, withdrawal full lifecycle, 3 boundary tests) |

### e2e stack fixes landed this session

- `scripts/e2e/solana/solana-up.sh` — validator wedge detection (`is_slot_advancing()`) + always `--reset`; stack re-provisioned, validator ledger preserved.
- Backend restarted with correct e2e USDC mint (was initialized with devnet `4zMMC…` from repo `.env` fallback).
- `scripts/e2e/db-user-bootstrap.sh` — per-user active subscription + KYC verified.
- `scripts/e2e/sign-withdrawal.mjs` — partial-signs backend-issued unsigned withdrawal tx with the user keypair (`requireAllSignatures: false`, backend co-signs).
- Harness additions: `db_bootstrap`, `db_scalar`, `register_wallet_pubkey` (now also releases orphaned `user_crypto_deposit_addresses` rows for idempotency), `mailpit_wait_for_otp`, `wallet_set_pin`, `sign_unsigned_tx`, `patch_authed`.

## 7. Verdict

**PASS** — All prerequisites, ADRs, documentation, purge checks, negative boundary tests, and quality gates are green. The SDK no longer exposes any local-signing, seed-custody, or authority primitives, codified by ADR-077/078 and enforced by static boundary tests.

## 8. Files changed (this prompt)

**Docs**
- `docs/decisions/ADR-077-SDK-facilitator-backend-authority.md` (new)
- `docs/decisions/ADR-078-MPC-only-wallet-mandate.md` (new)
- `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md`
- `docs/integration/PURCHASE_FLOW_GUIDE.md`
- `docs/security/WALLET_SECURITY_POLICY.md`

**Tests / harness**
- `crates/musterbox-e2e/tests/boundary_enforcement.rs` (new — 3 static tests)
- `crates/musterbox-e2e/tests/tournament.rs` (new — create + publish + register)
- `crates/musterbox-e2e/tests/withdrawal.rs` (new — full withdrawal lifecycle)
- `crates/musterbox-e2e/src/harness.rs`, `crates/musterbox-e2e/src/config.rs`, `crates/musterbox-e2e/src/client.rs`

**Report**
- `reports/PROMPT_17_BOUNDARY_ENFORCEMENT_ACCEPTANCE_REPORT.md` (this file)
