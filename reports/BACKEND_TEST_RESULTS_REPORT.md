# MusterBox Backend — Test Results Report

**Backend:** `/Users/mac/App_Projects/Musterbox_Server/backend` (NestJS 2.0.0)
**Execution Date:** 2026-07-31
**Method:** Actual execution of the project's own test toolchain. No backend files were modified.

---

## 1. Test Commands Available

From `package.json`:

| Script | Command | Present? |
|---|---|---|
| `test` | `jest --forceExit --detectOpenHandles` | ✅ |
| `test:e2e` | — | ❌ **`npm error Missing script: "test:e2e"`** |
| `test:cov` | — | ❌ **`npm error Missing script: "test:cov"`** |
| `lint` | `echo ok` | ⚠️ **no-op** (does not lint anything) |

The revised Prompt 14's verification commands `npm run test:e2e` and `npm run test:cov` **cannot be executed — the scripts do not exist.** Coverage *is* partially possible via `jest --coverage`, but `jest.config.ts` restricts collection to `chain-observation/**/*.ts` only.

---

## 2. Jest Configuration (as-read)

`jest.config.ts`:
- `rootDir: 'src'`, `testRegex: '.*\.spec\.ts$'` → finds the 314 spec files.
- Transformer: `@swc/jest` (TypeScript with decorators).
- `setupFiles: ['<rootDir>/test-env.ts']` — **this file sets only 4 environment variables** (`KEYCLOAK_URL`, `KEYCLOAK_REALM`, `KEYCLOAK_CLIENT_ID`, `TEST_DATABASE_URL` fallback). It does **not** load `.env`.
- `collectCoverageFrom: ['chain-observation/**/*.ts']` — coverage is only collected from one module.
- `passWithNoTests: true`.

Consequence: any module whose import-time code reads a required env var other than those four fails at **module load** under jest. `main.ts` loads `.env` at boot, but jest never runs `main.ts`; it imports modules directly.

---

## 3. Actual Test Execution (`npm test`)

Command: `npm test` (`jest --forceExit --detectOpenHandles`). Full output captured; results below are the runner's own summary:

```
Test Suites: 67 failed, 247 passed, 314 total
Tests:       112 failed, 4404 passed, 4516 total
Snapshots:   0 total
Time:        84.551 s
Ran all test suites.
```

**78.6% of suites pass; 21.4% fail. 97.5% of tests pass; 112 fail.**

### 3.1 Failure taxonomy (all 112 failures attributed to root cause)

**Class A — 66 suites fail to load: missing `KEYCLOAK_ADMIN_PASSWORD` (≈ 66 suites).**
- Error (module-load time): `Missing required environment variable: KEYCLOAK_ADMIN_PASSWORD. Set it in .env or your deployment environment.` — raised by `keycloak/keycloak.service.ts:7` via `requireEnv`.
- Triggered because `test-env.ts` does not define `KEYCLOAK_ADMIN_PASSWORD` (nor the other Keycloak admin credentials) and jest does not load `.env`.
- Impact: entire suites are skipped (not just individual tests), including `admin/admin.service.spec.ts`, `admin/admin.controller.spec.ts`, `auth.guard`-dependents, and anything importing `admin.service` transitively.

**Class B — PostgreSQL-backed concurrency/lifecycle tests fail: schema not applied to the test DB (≈ 45 tests).**
- Error: `error: relation "seasons" does not exist` (same class for `"challenges"`, `"reputations"`, `"ratings"`, `"leaderboards"`, etc.).
- The tests reach the test database at `TEST_DATABASE_URL` (`postgresql://postgres@localhost:5432/musterbox_chat_test`) but the tables are absent — **`prisma migrate`/`db push` has not been run against the test DB.** These are environment-setup failures, not logic failures, but they mean the concurrency-critical PostgreSQL suites (Season lifecycle, Reputation concurrency, Rating concurrency, Leaderboard concurrency, Challenge real-PostgreSQL races) are **currently unverified**.
- Suites observed: `Season Lifecycle PostgreSQL`, `Reputation PostgreSQL Concurrency`, `Rating PostgreSQL Concurrency`, `Leaderboard PostgreSQL Concurrency`, `Challenge Real PostgreSQL Concurrency`, `AdminWalletService › listWallets`.

**Class C — Prompt 9 Canary eligibility tests fail: test-harness mock bug (≈ 26 tests).**
- Error: `TypeError: Cannot redefine property: loadCanaryConfiguration` at `Object.defineProperty` in the spec setup.
- Root cause is a Jest mocking/harness bug (`defineProperty` on a non-configurable property), i.e. a broken test, not a product defect.

### 3.2 Why the numbers should not be treated as "green"
- `--forceExit` masks open-handle issues, so the runner may exit before all async cleanup.
- 66 suites being skipped on a missing env var means large parts of the admin/auth surface have **no passing evidence at all** in this run.
- Coverage is only collected for `chain-observation/**`; no overall coverage number can be produced from the current config.

---

## 4. What Would Make the Suite Runnable

1. Extend `test-env.ts` (or load `.env`) with the Keycloak admin vars used at import time: `KEYCLOAK_ADMIN_PASSWORD` (and any siblings `requireEnv` reads).
2. Apply the Prisma schema to the test database (`prisma db push` / `migrate dev` against `TEST_DATABASE_URL`).
3. Fix the `defineProperty` redefinition in the Canary eligibility spec.

None of these require product code changes — all are test-harness/CI-setup fixes.

---

## 5. Static Tooling Results

### 5.1 ESLint
- `npx eslint .` → **fails to run**: no ESLint configuration exists (no `.eslintrc.*`, no `eslint.config.*`), and the error output directs the project to migrate to flat config.
- `npm run lint` is `echo ok` — a **no-op**.
- Net: the codebase has **no lint enforcement in CI or locally.**

### 5.2 npm audit (executed 2026-07-31)

**36 vulnerabilities: 28 high, 8 moderate. 0 low.**

| Package | Severity | Advisory | Affected |
|---|---|---|---|
| `find-my-way` | **high** | HTTP2 DDoS (`GHSA-c96f-x56v-gq3h`) | via `@prisma/dev` → `prisma` |
| `sharp` | **high** | libvips CVEs `CVE-2026-33327/33328/35590/35591` (`GHSA-f88m-g3jw-g9cj`) | `sharp < 0.35.0` (fix = `0.35.3`, breaking) |
| `uuid` | moderate | missing buffer bounds check in v3/v5/v6 (`GHSA-w5hq-g745-h8pq`) | via `brackets-manager`, `hyperid` (autocannon), `jayson` (`@solana/web3.js`) |
| `valibot` | moderate | `record()` flatten DoS (`GHSA-5qjj-4xww-7phc`) | `valibot <= 1.4.1` (via Prisma) |

- Fixes require either `npm audit fix` (partial) or `npm audit fix --force` (breaking: `sharp@0.35.3`, `brackets-manager@1.5.10`).
- Direct-dependency exposure: the **runtime** `sharp` (image/media pipeline) is high-severity; the `uuid` chain reaches the **runtime** `@solana/web3.js` (via `jayson`) and `brackets-viewer` (bracket engine); `prisma`'s `find-my-way` is dev/runtime CLI tooling.
- No `npm audit fix` was run (read-only audit).

---

## 6. Discrepancy vs. Documentation Claims

- Previous acceptance-style reports describe test/coverage workflows that **do not exist as runnable scripts** (`test:e2e`, `test:cov`) and linting that **does not run** (`lint` = `echo ok`, no ESLint config).
- The `coverage/` directory in the repo is stale (dated before this run) and only reflects the single `chain-observation` collection glob.
- The backend's own unit suite, as executed, does **not** currently provide a green gate: 67/314 suites fail.

---

## 7. Recommendations

1. Add the missing env vars to `test-env.ts` (or load `.env` in jest setup) so all 314 suites can at least load.
2. Migrate the test database schema and re-run — the PostgreSQL concurrency suites are the ones that actually test race conditions and must be green before this backend is called production-ready.
3. Fix the Canary eligibility `defineProperty` mock bug.
4. Add real `test:e2e` and `test:cov` scripts; widen `collectCoverageFrom` to the whole `src/`.
5. Replace `"lint": "echo ok"` with a real ESLint flat-config setup and run it in CI.
6. Remediate the 36 `npm audit` findings, prioritizing the high-severity `sharp` and `find-my-way` chains; re-run `npm audit` after each dependency bump.
7. Re-run this exact procedure (`npm test` + `npm audit` + `eslint`) on every release and publish the results.

---

## 8. Verdict

**FAIL.** The backend's test suite does not pass as executed (67/314 suites failing, 112/4516 tests failing), no e2e/coverage/lint gates exist, and the dependency audit reports 36 vulnerabilities (28 high). The failures are dominated by test-environment setup (missing env var, unmigrated test DB) and one test-harness bug rather than product defects, so they are fixable without product changes — but until fixed, the backend cannot be certified on the evidence of its own test run.
