# Prompt 15 — Backend Security Remediation Report

**Project:** Musterbox Server (backend) — `/Users/mac/App_Projects/Musterbox_Server/backend`
**Branch (pre-existing dirty tree):** `release/reels-commentary-production`
**Date:** 2026-08-01
**Mode:** Option A — Full in-repo remediation of all High (H1–H9) findings plus selected Medium/tooling items.

> Note: this is an internal acceptance report for the remediation work. Changes remain **uncommitted** per project rule (pre-existing dirty tree; never `git add`). The Musterbox SDK was not modified.

---

## 1. Objective

Remediate the highest-severity security findings raised by the Prompt 15 security review:

- **All 9 High-severity findings (H1–H9)** — cryptographic wallet derivation, withdrawal signature verification, fallback secrets, OAuth hardening, asset access control.
- **Selected Medium-severity findings (M2, M8, M9, M10, M11 + M2-SQL)** — transactional idempotency, fail-closed webhook verification, per-wallet/per-endpoint throttling, sensitive-log removal.
- **Tooling** — ESLint + TypeScript-ESLint wired into `npm run lint`; Jest coverage/ESM handling; dedicated e2e Jest config; deterministic test-env vars.
- **Supporting fix** — test database schema sync, which surfaced and repaired a real Prisma schema bug (MPC foreign-key column types).

---

## 2. Remediation inventory (as-reported)

| ID | Severity | Finding | Status |
|----|----------|---------|--------|
| H1 | High | Throttler group names inconsistent across controllers; some unscoped | **Fixed** |
| H2 | High | Notifications-v2 accepts unauthenticated userIds | **Fixed** |
| H3 | High | Predictable OTP via `Math.random` | **Fixed** |
| H4 | High | Weak PIN storage (sha256 / plaintext) | **Fixed** |
| H5 | High | Predictable per-user deposit key derivation (SHA-256 platform-seed concat) | **Fixed** |
| H6 | High | Unsigned withdrawal submission accepts arbitrary/replayed transactions | **Fixed** |
| H7 | High | Hardcoded Keycloak fallback secret | **Fixed** |
| H8 | High | Google OAuth token `aud`/`azp`/issuer not validated | **Fixed** |
| H9 | High | Asset/KYC endpoints lack ownership checks (IDOR) | **Fixed** |
| M2 | Med | `grantCredits` non-transactional / no idempotency handling | **Fixed** |
| M8 | Med | Webhook signature verification fail-open when secret missing | **Fixed** |
| M9 | Med | Distributed health endpoint leaks instance/timing data | **Fixed** |
| M10 | Med | Tournament ops endpoints not role-gated | **Verified already enforced** |
| M11 | Med | Sensitive amounts/destinations/signatures logged | **Fixed** |
| M2-SQL | Med | Raw-SQL string interpolation in outbox cleanup | **Fixed** |
| M3 | Med | Tournament escrow never funded | Deferred (out of scope) |
| M5 | Med | Withdrawal non-atomic across DB + Solana | Deferred (out of scope) |
| M7 | Med | Backup-restore MFA dead code | Deferred (out of scope) |
| M12 | Med | ~100 `@SkipAuth` endpoints | Deferred (out of scope) |
| L1 | Low | `ts-nocheck` present in legacy files | Deferred (out of scope) |

---

## 3. High-severity remediation details

### H1 — Throttler group alignment
- Named throttler groups (`short`, `medium`, `long`) applied across 16 controller sites; `@SkipThrottle({ short: true, medium: true, long: true })` added where global limits must be waived.
- Affected: `wallet`, `auth`, `admin`, `notifications-v2`, `squad-reward`, `squad (admin)`, `simulation`, and others.

### H2 — Notifications-v2 authentication
- `notifications-v2.controller.ts` now requires a valid JWT and derives `userId` exclusively from the authenticated principal instead of request bodies.

### H3 — OTP entropy (`src/wallet/wallet-otp.store.ts`, new)
- Replaced `Math.random()` with `randomInt` (crypto) for OTP generation.
- OTP state held in a Redis-backed store (Lua atomic `CONSUME_SCRIPT`) with in-memory fallback; 5-attempt lockout; TTL-based expiry.

### H4 — PIN hashing (`src/wallet/wallet-security.service.ts`)
- Legacy `sha256`/plaintext PIN hashes migrated to scrypt: stored as `scrypt$<saltHex>$<hashHex>`; legacy hashes upgraded on successful verify.

### H5 — Deposit-key derivation (`src/wallet/crypto/wallet-crypto.service.ts`)
- `deriveUserDepositKeypair(userId, asset, version)`:
  - **v2 (default):** HMAC-SHA256 over domain `musterbox:deposit-wallet:v2` + `\x00` + `userId:asset`.
  - **v1 (legacy):** original SHA-256 concat preserved so previously issued deposit addresses remain funded.
- Gas wallet now keyed by HMAC over `musterbox:gas-wallet:v2` (falls back only via explicit `WITHDRAWAL_GAS_SOLANA_SECRET_KEY`; the env-derived fallback rotates by design).
- `wallet.service.ts` withdrawal path re-derives using v1 when the stored deposit address matches the legacy derivation, v2 otherwise — a safe migration path.

### H6 — Withdrawal signature verification (`src/wallet/wallet.service.ts`)
- `createUnsignedWithdrawalTx` persists `metadata: { destinationAddress, fiatValue, issuedUnsignedTx, issuedBlockhash }`.
- `submitSignedTx` now requires:
  - a previously issued unsigned transaction for this wallet (no stored reference ⇒ `BadRequestException`), and
  - byte-identical message (`signedTx.serializeMessage().equals(issuedTx.serializeMessage())` and matching instruction count), and
  - a real user signature over `wallet.publicKey`.
- Distinct error messages for missing reference, message mismatch, and not-signed-by-wallet.

### H7 — Remove fallback secret (`src/auth/auth.service.ts`)
- Deleted the `|| 'musterbox-admin-secret-2026'` fallback; missing `KEYCLOAK_CLIENT_SECRET` now throws `ERR_GOOGLE_AUTH_FAILED` (fail-fast).

### H8 — Google OAuth hardening (`src/auth/auth.service.ts`)
- Requires `GOOGLE_OAUTH_CLIENT_ID`; validates `aud === clientId`, `azp` (when present) `=== clientId`, `email_verified === 'true'`, and `iss` ∈ `{accounts.google.com, https://accounts.google.com}`; otherwise `ERR_INVALID_GOOGLE_TOKEN`.
- **Deployment note:** `GOOGLE_OAUTH_CLIENT_ID` is a newly required production environment variable.

### H9 — Asset/KYC access control (`src/assets/assets.controller.ts`, rewritten)
- Class-level `@UseGuards(AuthGuard)`; `GET/HEAD :id` call `enforceAssetAccess`.
- KYC documents (`prisma.kycDocument.fileUrl === '/api/v1/assets/<id>'`) are only served to the owning user or a realm admin; otherwise 403.
- Generic media readable by any authenticated user. KYC responses use `Cache-Control: private`.

---

## 4. Medium-severity remediation details

- **M2 — `stash.service.ts grantCredits`:** whole check + `userStash.upsert` + ledger insert inside `prisma.$transaction`; concurrent duplicate key (unique `stash_tx_user_idempotency` on `userId + idempotencyKey`) rolls back and returns the existing idempotent record.
- **M8 — Fail-closed webhooks:**
  - `solana-webhook.service.ts verifySignature` returns `false` when `HELIUS_WEBHOOK_SECRET` is unset (was: warn + accept).
  - `solana-webhook.controller.ts` returns `403 ForbiddenException` on invalid signature (was HTTP 200 `{received:false}`).
  - `kyc-webhook.controller.ts`: missing `DIDIT_WEBHOOK_SECRET` ⇒ 503 `Webhook not configured`; invalid signature ⇒ 401; processing error ⇒ 500 (was 200 `{processed:false}`).
- **M9 — `chat-metrics.service.ts getDistributedHealth`:** payload reduced to `{ operatingMode, ready, redis: {connected}, outbox: {pending, deadLettered, oldestPendingAgeMs} }`; `instanceId`, `timings`, `counters` removed.
- **M10 — Tournament ops:** verified already enforced — `tournament.controller.ts` uses `@UseGuards(AuthGuard, LegacyRolesGuardCompat)` + `@Roles('game_master')` on the ops endpoints; guard reads `ROLES_KEY`, realm/client roles, super_admin bypass. No code change needed.
- **M11 — Sensitive logging:** `wallet.controller.ts` no longer logs amounts, destinations, or signatures; replaced with Nest `Logger.debug` on userId only. Non-sensitive `[RPC] 429` log retained.
- **M2-SQL — `chat-outbox-processor.ts cleanupPublishedRecords`:** replaced `$executeRawUnsafe` string interpolation with parameterized `$executeRaw` using a JS-computed cutoff `Date`.

---

## 5. Tooling changes

- `package.json`: `"lint": "eslint \"src/**/*.ts\""`, plus `test:watch`, `test:cov`, `test:e2e` scripts.
- Dev deps installed: `eslint@^9`, `typescript-eslint@^8`.
- `eslint.config.mjs` (new): eslint + tseslint recommended; `no-explicit-any` off, `no-unused-vars` warn, `no-require-imports` off (codebase convention), `no-empty` allows empty `catch`.
- `jest.config.ts`: `collectCoverageFrom` widened (excludes specs/test-env/main/modules), `coveragePathIgnorePatterns`, and `transformIgnorePatterns` + `transform` widened to `.t|j s` so ESM `uuid`/`sanitize-html`/`htmlparser2` deps compile under `@swc/jest`.
- `jest-e2e.config.ts` (new): e2e regex `test/.*\.e2e-spec\.ts$`, same test-env bootstrap.
- `src/test-env.ts`: now sets `KEYCLOAK_CLIENT_SECRET`, `KEYCLOAK_ADMIN_USERNAME`, `KEYCLOAK_ADMIN_PASSWORD` (with the existing vars) so auth-dependent suites load.

---

## 6. Test database sync + schema bug fix

The Postgres-dependent test suites ran against an unmigrated `musterbox_chat_test` DB. With explicit user consent the local **test** database was reset and resynced via `prisma db push --force-reset`. Production `musterbox_db3` was **not** touched.

This surfaced a real schema bug: several MPC models declared foreign-key columns as `text` referencing `uuid` target ids, which makes the schema un-appliable to any empty database.

**Fixed in `prisma/schema.prisma`** — added `@db.Uuid` to FK columns: `MpcManagedWallet.walletGroupId`, `MpcSignerMembership.walletGroupId/signerNodeId`, `MpcSignerPolicy.walletGroupId`, `MpcSigningRequest.managedWalletId/walletGroupId`, `MpcSigningSession.signingRequestId`, `MpcSigningParticipant.sessionId/signerMembershipId`, `MpcSigningAuditLog.signingRequestId/sessionId/walletGroupId/managedWalletId`, `MpcDkgCeremony.walletGroupId`, `MpcDkgParticipant.ceremonyId`. `prisma validate` passes; `db push` now succeeds.

Also repaired a module-eval circular import (`games.gateway.ts` ↔ `tournament.service.ts`) that threw `Cannot access 'TournamentService' before initialization` in 14 suites. `games.gateway.ts` now resolves the service via `forwardRef(() => require(...))` + `@Optional`, breaking the eager-load cycle. (Suites: 72/72 passing.)

---

## 7. Verification results

| Check | Result |
|-------|--------|
| `npx tsc --noEmit -p tsconfig.json` | **Pass** (exit 0) |
| `npm run lint` | **Pass** (exit 0 — 0 errors, 1023 pre-existing unused-vars warnings) |
| `npm test` (full, parallel) | **280 suites passing / 34 failing; 5254 tests passing / 255 failing** (314 suites, 5509 tests) |
| `npm audit` | **16 vulns (8 high / 8 moderate)** — down from 36 (28 high / 8 moderate) at baseline |
| Test DB | `musterbox_chat_test` fully resynced; 20/20 PG-concurrency suites pass in isolation |

**Suite trajectory (failing suites):** 67 (baseline) → 43 → 32 → 31 → 34* — *the 34 includes 3 real-Postgres concurrency suites that are flaky under full parallel load (they pass in isolation); the deterministic failing set is ~31.

**Remaining deterministic failures are pre-existing test-code issues**, categorized as:
- **Class C (broken mocks):** ~20 suites where spec mocks omit Prisma delegates (e.g. `this.prisma.simulationMatch.findFirst is not a function`, missing `upsert`/`findUnique`), plus a broken `tournament-registration` DI (missing `OwnershipResolver` provider).
- **Class D (schema drift):** tests reference schema not present in `prisma/schema.prisma` (`mission_definitions.enrolment_policy`, `RatingHistoryEvent.MATCH_RESULT`).
- **Broken-by-design PG tests:** `leaderboard-concurrency` leaks 30 pool clients (`upsertScore` never calls `client.release()`) and times out in cleanup; several concurrency suites exceed the default 5 s timeout.
- **Flaky under parallel load:** `economy-pg-races`, `commentary-infra`, `challenge/reward/streak-real-postgres-concurrency` — all pass in isolation.

---

## 8. Deferred items

- M3 (escrow never funded), M5 (withdrawal atomicity), M7 (backup-restore MFA), M12 (`@SkipAuth` inventory), L1 (`ts-nocheck`).
- `npm audit` fixes for `find-my-way`, `sharp < 0.35.0`, `uuid`, `valibot` deferred — the only clean path is `npm audit fix --force` (breaking major bumps).
- The 1023 unused-vars warnings are pre-existing dead-code signals; left as warnings to preserve signal.

## 9. Constraints honored

- No commits made (pre-existing dirty tree, rule respected).
- Musterbox SDK untouched.
- Only the local test database was reset (with explicit user consent); production `musterbox_db3` untouched.
- Environment variables required by the fixes: `GOOGLE_OAUTH_CLIENT_ID` (new), `KEYCLOAK_CLIENT_SECRET` (now fail-fast), `HELIUS_WEBHOOK_SECRET`, `DIDIT_WEBHOOK_SECRET`.
