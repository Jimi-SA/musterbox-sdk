# MusterBox Backend — Infrastructure Report

**Backend:** `/Users/mac/App_Projects/Musterbox_Server/backend` (NestJS 2.0.0)
**Audit Date:** 2026-07-31
**Method:** Read-only analysis — actual code reading and tool execution. **No backend files were modified.**
**Analysis basis:** static read of 1571 TS files (~288 k lines), Prisma schema (13 395 lines, 427 models / 175 enums), executed test run, `npm audit`, and targeted security greps.

---

## Executive Summary

The backend is a large (123 controllers), feature-complete NestJS 11 service with genuinely good defensive work in several areas (Keycloak JWT verification, chat gateway validation, XP ledger idempotency, wallet row-locking) — but the audit found **9 high-severity and 11 medium-severity issues**, including a rate-limiting configuration that silently disables its own intended limits, an IDOR in the notification system, unsalted SHA-256 PIN storage, `Math.random()` OTP generation, a master-secret key-derivation scheme for user wallets, arbitrary signed-transaction broadcasting, and a hardcoded Keycloak client secret fallback in source.

**Verdict: NEEDS WORK.** Not production-ready until the high-severity items are remediated. Details below, severity-ranked.

| Severity | Count |
|---|---|
| HIGH | 9 |
| MEDIUM | 11 |
| LOW | 1 (representative set) |

---

## 1. Backend Discovery (B.1)

- 1571 `.ts` files, **287 888** total lines.
- 314 `*.spec.ts` unit-test files; **0** e2e spec files and **no** `test/` e2e directory (see Test Results Report).
- 123 controllers; global prefix `api/v1` with `/games` and `/games/*path` excluded.
- Prisma schema: **427 models, 175 enums** — the largest single file in the repo at 13 395 lines (see §6).
- Node engine `>= 22.0.0`; stack: NestJS 11, Prisma 7 (`@prisma/adapter-pg`), BullMQ 5 + ioredis, Socket.IO 4, `@solana/web3.js` 1.98, `@aws-sdk/client-s3`, `@blnkfinance/blnk-typescript` (ledger), OpenTelemetry, Helmet, `@nestjs/throttler`.
- Build/test scripts: `build` = `tsc`, **`test` = `jest --forceExit --detectOpenHandles`**, `lint` = **`echo ok`** (a no-op). **No `test:e2e`, no `test:cov`, no real `lint` scripts.**

---

## 2. Runtime Bootstrap & Platform Configuration (from `src/main.ts`, `src/app.module.ts`)

- `dotenv` loaded at the very top of `main.ts` (before imports) so module-level `process.env` reads resolve — correctly handles the CommonJS hoisting pitfall.
- **Helmet is enabled but `contentSecurityPolicy: false` and `crossOriginEmbedderPolicy: false`** (CSP disabled).
- **CORS** configured with an explicit origin allow-list (default `localhost:5173/3000/4000`, configurable via `CORS_ORIGINS`), methods allow-listed, `credentials: true`. CORS is correct.
- Body parser: JSON limit **10 MB** with `rawBody: true` (large; webhook raw bodies require it, but 10 MB is generous).
- Global `ValidationPipe` with `whitelist: true, forbidNonWhitelisted: true, transform: true` — good default validation.
- Global logging + BigInt serialization interceptors; global exception filter with a well-designed sensitive-key sanitizer (password/pin/otp/token/client_secret…), bodies truncated to 500 chars.
- **ThrottlerModule is configured (`short` 3 req/s, `medium` 20 req/10 s, `long` 100 req/min) as a global `APP_GUARD` — but see Finding H1: the configuration is mismatched with the decorators that use it.**

---

## 3. Authentication & Authorization (B.7)

**Model (verified in code):**
- `AuthGuard` (`common/guards/auth.guard.ts`) verifies Keycloak Bearer JWTs via `verifyChatJwt` (`common/utils/chat-jwt.util.ts`): RS256/JWKS with a 1 h cache, issuer pinned to `KEYCLOAK_URL/realms/<REALM>`, audience from `KEYCLOAK_BACKEND_AUDIENCE || KEYCLOAK_CLIENT_ID || 'musterbox'`.
- `RolesGuard` maps Keycloak `realm_access.roles` + `resource_access`; `super_admin` bypasses role checks.
- `AdminStatusGuard` blocks disabled/removed/suspended admins; admin controllers use it.
- `AuthorizationGuard` (`common/authorization/`) enforces `@RequirePermission(...)` decorators.

**Findings:**
- **H8 — Google login gap.** `auth/auth.service.ts` handles Google ID tokens without validating `aud`/`azp` and `email_verified`, then auto-provisions an account and mints a session via admin token exchange.
- **H7 — Hardcoded secret fallback.** `auth/auth.service.ts:158` contains a literal fallback Keycloak client secret (`'musterbox-admin-secret-2026'`) used for password grants when the env var is missing. Never ship a secret in source.
- **M4 — Dead service auth.** `InternalServiceGuard` and `MachineIdentityGuard` are defined but referenced by **no** decorator anywhere — service-to-service auth is unused.
- **M10 — `POST tournaments/:id/ops/complete` has no `@Roles`**, while sibling ops endpoints require `game_master`. Any authenticated user can trigger `detectAndProcessCompletion` → status transition → `tournament.completed` → reward grants.
- **M12 — Over-broad `@SkipAuth()`.** ~100 endpoints across ~25 controllers are unauthenticated, including **write/POST compute endpoints**: `tournaments/templates/preview`, `tournaments/validate-setup`, `tournaments/match-count`, `tournaments/:id/simulate-structure` (unauthenticated DB/compute abuse surface).
- **M9 — `chat/health`** exposes Redis connectivity, outbox depth, dead-letter counts, and instance ids to any authenticated user.
- **False-sense-of-authorization pattern:** many controllers use `@UseGuards(AuthGuard, AuthorizationGuard)` with **no** `@RequirePermission` — and `AuthorizationGuard` returns `true` when no permission decorator is present, so those controllers are effectively authn-only.

---

## 4. Rate Limiting (B.7)

**H1 — Throttler configuration does not match its own decorators (verified against `@nestjs/throttler@6.5.0` source):**
- `app.module.ts` registers throttlers named `short`, `medium`, `long` as the global `APP_GUARD`.
- The guard reads `THROTTLER_LIMIT{name}` metadata for exactly those names.
- `@Throttle({ default: {...} })` (used on `wallet`, `squad-reward`, `admin-squad`) writes metadata for name `default` — **which no configured throttler reads** → those per-endpoint overrides are dead code; those endpoints fall back to the global 100/min.
- `@SkipThrottle()` writes `THROTTLER_SKIPdefault` — never checked → **`solana-webhook` and `simulation` endpoints are NOT actually skipped**; the Helius webhook remains bound to the 3 req/s limit (dropped/429'd events under transaction bursts), while the intended OTP abuse limit (3/min) is effectively 100/min.

Net effect: the throttling the team believes it has configured is partially not in force. This is a **single, high-impact configuration bug** worth fixing first.

---

## 5. Wallet & Solana Integration (B.8)

**Legacy server-custody flow (`wallet.service.ts`) — cashout path is defensively written:**
- `SELECT … FOR UPDATE` row lock on the wallet; `idempotencyKey @unique` dedupe; PIN/biometric verification; KYC + daily-limit checks; min/max amounts; large-withdrawal review flag.
- **M5 — non-atomic withdrawal:** the on-chain broadcast (`sendWithdrawalSplit`/`swapUsdcToSol`) sits between the BLNK inflight hold and the DB `COMPLETED` update. A crash mid-sequence leaves the DB at `PROCESSING`/`FAILED` while funds actually moved; the catch marks `FAILED` without on-chain verification. Reconciliation exists, but the window is real.
- **Limit inconsistency:** `cashout` checks the daily USD limit (default $5 000) but **not** the $100/week KYC limit enforced by `createUnsignedWithdrawalTx`, and has no KYC-verified gate of its own.

**Crypto service (`crypto/wallet-crypto.service.ts`):**
- **H5 — single master secret.** Every user deposit wallet is `SHA256(platformSecretKey[0..32] || "userId:asset")`, and the gas wallet is `SHA256(seed || "musterbox:gas-wallet")`. This is a deterministic derivation from **one** `PLATFORM_SOLANA_SECRET_KEY`: a single key leak drains every user wallet. It is a plain SHA-256 concat, not an HMAC/HKDF. `assertWritesAllowed()` + `ENABLE_MAINNET_SOLANA_WRITES` gating is good, but the derivation design is the highest-severity crypto concern.

**Self-custody flow (`createUnsignedWithdrawalTx` / `submitSignedTx`):**
- **H6 — `submitSignedTx` broadcasts arbitrary client-signed transactions.** It deserializes whatever base64 the client sends, co-signs with the gas keypair as fee payer, and broadcasts **without verifying the instructions match the issued unsigned tx** (amount/destination/fee) or blockhash freshness. A malicious client can alter amount/destination or drop the fee transfer; the platform subsidizes gas for arbitrary transactions and its ledger/fee revenue drift.

**`wallet-security.service.ts`:**
- **H4 — PIN stored as unsalted SHA-256** (`SHA256("wd-pin-" + pin)`). 4–6 digit PINs are brute-forceable in milliseconds from a DB dump. Use argon2/bcrypt/scrypt.
- **H3 — OTPs generated with `Math.random()`** instead of a CSPRNG (`crypto.randomInt`), with non-constant-time comparison.
- **M6 — OTP store is an in-memory `Map`**: lost on restart, not shared across instances (multi-instance → spurious "invalid OTP" failures), and spammable to the effective 100/min throttling (see H1).
- **M7 — wallet backup "restore" is not actually MFA-gated:** no OTP/2FA step runs; `restoreFailedAttempts` is never incremented so `restoreLockedUntil` never triggers (dead lockout code). Any bearer-token holder downloads the encrypted blob + salt/nonce/kdf params.

**Webhooks (`solana-webhook.controller.ts`, `kyc-webhook.controller.ts`):**
- **M8 — fail-open webhook secrets.** `verifySignature` returns `true` when `HELIUS_WEBHOOK_SECRET` is unset (only enforced at boot in production); the Didit path warns-and-skips when `DIDIT_WEBHOOK_SECRET` is unset.
- Invalid Helius signatures return HTTP **200** `{received:false}` — ambiguous for Helius retry semantics (should be 4xx).
- Console logging of withdrawal amounts, destinations, and tx signatures in `wallet.controller.ts` (M11).

---

## 6. Data Model Analysis (B.5)

- **427 models / 175 enums** in one 13 395-line `prisma/schema.prisma`. The schema is the de-facto architecture document.
- Models observed: Tournament, CompetitionConfiguration, Stage/Round/Match/MatchGame, Game, Participant, User + GamerProfile, Achievement(+Progress/Reward/Grant/EvaluationReceipt), GroupBadge, UserStash + StashTransaction, XpLedger, Subscription(+Plan/Privilege/Country/Record), Notifications(+V2/Action/Preference/Template/DeliveryLog/PushToken), Chat (Conversation/Participant/JoinRequest), Wallet/ledger-facing tables, escrow tables (TournamentEscrow), queue/outbox tables, KYC, financial-holds, payroll, reward-centre.
- **M3 — escrow accounting gap:** `TournamentEscrow` is off-chain (`STASH_CREDITS`) and `fundEscrow`/`allocatePrizePool` are **never called by any production code** — the table is scaffolding. `settleTournament` only checks `availableEscrow >= 0` and never verifies `confirmedFunding == prizeAllocation + platformFee + organiserShare + reservedRefunds + availableEscrow`.
- Raw SQL is used in 2 files (`chat-outbox-processor.ts`, `chat-metrics.service.ts`); all are parameterized (`$1…$N`) **except** one string interpolation of `retentionDays` into `INTERVAL '${retentionDays} days'` in `cleanupPublishedRecords` (internal-only, but should be parameterized).
- No unbounded N+1 loops found in the reviewed paths; the audited list/summary handlers use Prisma `include`/`select` correctly.

---

## 7. API Endpoint Inventory (B.6)

- **123 controllers** under global prefix `api/v1` (excluding `/games`, `/games/*path`).
- Controllers with **no auth guard at all** (10): `assets` (public proxy — see H9), `wallet/webhook/solana` + `kyc/kyc-webhook` (HMAC-signed — appropriate), `format-detection`, `competition-profile` (public read-only lookups), `commentary/health`, `commentary-metrics`, `reels-metrics`, `reels-health` (health/metrics), plus the non-controller `chat-runtime.bootstrap.ts`.
- Prefix-less controllers (`auth`, `reward-centre`, `follow`, `developer-profile`, `creator-profile`, `achievements`, `subscription`) carry full paths in method decorators; `auth` and `reward-centre` public endpoints are intentional, but the `tournaments` public POSTs and the `assets` proxy warrant attention.
- **H9 — KYC documents through the public asset proxy.** The unauthenticated `assets` controller serves identity documents; KYC doc URLs should be short-lived signed/authorized links, not a public proxy.
- **H2 — IDOR in notifications-v2.** `resolveUserId()` returns the `?userId=` query param verbatim; `GET /v2/notifications`, `unread-count`, `PUT preferences`, and the SSE `stream` all operate on that arbitrary id. Any authenticated user can read any victim's notifications, alter their preferences, and subscribe to their live feed. Mutations additionally need the notification UUID, but reads/stream need nothing.

---

## 8. Tournament Lifecycle (B.9)

- `tournament-operations.service.ts` `transitionTournamentStatus` validates against a legal transition map (`draft→configured→published→registration_open→…→in_progress→completed→archived`) and is `game_master`-gated **except `ops/complete`** (M10).
- `detectAndProcessCompletion` re-checks that all bracket matches are concluded before completing and is idempotent once `completed`.
- `competition-runtime/` is a well-structured state machine (PENDING→READY→…) with policy snapshots and rule-execution audit tables, routable to a competition-engine adapter behind feature flags with fallback.
- **L1 — `tournament-operations.service.ts` starts with `// @ts-nocheck`:** type safety is disabled in the largest lifecycle service.
- Race-condition surface: `ops/complete` being reachable by non-`game_master` roles (M10) is the main lifecycle integrity issue; the transitions themselves are otherwise guarded.

---

## 9. Player Reward System (B.10)

- **XP (`xp.service.grantXp`): done right** — atomic `prisma.$transaction`, `xpLedger` has `@@unique([userId, source, reference])` + unique idempotency key, P2002 handled by rollback. Safe under concurrency.
- `tournament-reward.listener` verifies tournament state before granting on `tournament.completed` / `match.result_posted` / `cancelled`.
- **M2 — `claimReward` + `grantCredits` double-credit race:** `grantCredits` does `findFirst(idempotency)` → `userStash.upsert(increment)` → `stashTransaction.create` (unique `(userId, idempotencyKey)`). Two concurrent claims can both pass `findFirst` and both increment before one `create` throws P2002 → **double stash credit**. The increment must live inside the same transaction as the ledger insert.
- Achievement evaluation creates `userAchievement` outside a transaction; concurrent events can hit P2002 and silently drop a reward (uncaught in the loop).
- Streaks/ranks/leaderboards are data-model driven (Rank, Leaderboard*, SeasonStatus enums present); no correctness defect confirmed in the reviewed paths.

---

## 10. Communication Infrastructure (B.11)

- **Notifications:** NotificationV2 + NotificationPreference/Template/DeliveryLog + PushToken (Expo) — but the read paths are the IDOR in H2.
- **Chat:** most defensively built module. Gateway connection requires a valid JWT (verified per connection); per-event and per-connection rate limits; `sendMessage` validates conversation membership, content length, and type; outbox pattern (chat_outbox + processor) for reliable delivery; Redis adapter for multi-instance sockets.
- **Broadcast:** BullMQ queues/processors + Socket.IO gateways (incl. `games.gateway.ts`); SSE used for wallet events (`wallet-sse.service.ts`).
- **Chat health endpoint** leaks internals (M9).

---

## 11. Security Posture Greps (B.7/B.3)

- Hardcoded secret in source: `auth/auth.service.ts:158` (H7).
- Raw SQL: 2 files, parameterized except the single `retentionDays` interpolation (M1/LOW).
- `console.log`/`console.error` in 22 files; wallet controller logs sensitive transaction details (M11). The global interceptor's sanitizer is effective (no token/PIN logging observed through it).
- No ESLint configuration exists (`.eslintrc*`/`eslint.config.*` absent); `lint` script is `echo ok`. See Test Results Report §5.
- `npm audit`: **36 vulnerabilities — 28 high, 8 moderate** (Test Results Report §6).

---

## 12. Prioritized Remediation

1. **H1** Fix throttler naming (`short`/`medium`/`long` vs `default`) — restores rate limits and webhook reliability.
2. **H2** Derive the notification user from the authenticated token; never trust `?userId=` on reads/streams.
3. **H3/H4** Replace `Math.random()` OTP with `crypto.randomInt`; store PINs with argon2/bcrypt/scrypt.
4. **H5** Replace the master-secret SHA-256 derivation with per-user keys from an HSM/KMS or MPC (the repo already has an MPC signer service).
5. **H6** In `submitSignedTx`, verify deserialized instructions against the issued unsigned tx (amount, destination, fee, fee-payer, blockhash) before broadcast.
6. **H7** Remove the hardcoded secret fallback; fail fast when env is missing.
7. **H8** Validate Google ID token `aud`/`azp` and `email_verified` before provisioning.
8. **H9** Stop serving KYC documents through the public asset proxy.
9. **M2** Make `grantCredits` increment + ledger insert a single transaction.
10. **M10** Require `game_master` on `POST tournaments/:id/ops/complete`.
11. **M8** Fail closed on missing webhook secrets in all environments; return 4xx on invalid signatures.
12. **M3** Fund escrow or reconcile settlement totals against `confirmedFunding`.
13. **M7** Implement real MFA on backup restore or remove the dead lockout code.
14. Add `test:e2e`, `test:cov`, and a real lint script + ESLint config (see Test Results Report).

---

## 13. Verdict

**NEEDS WORK.** The backend has a solid core (authN, chat, XP ledger, wallet row-locking) but the confirmed high-severity issues — throttler misconfiguration, notifications IDOR, SHA-256 PINs, `Math.random()` OTPs, master-secret wallet derivation, unvalidated signed-tx broadcast, hardcoded secret fallback, Google-token validation gap, and public KYC asset proxy — preclude a production certification. The 36 npm audit vulnerabilities and the broken test bootstrap (see the Test Results Report) reinforce this verdict.

*Read-only audit. No backend files were modified. No secrets are reproduced in this report.*
