# ADR-077: SDK as Facilitator, Backend as Authority

**Status:** Accepted  
**Date:** 2026-08-01  
**Deciders:** SDK Architecture Team, Security Engineering  
**Tags:** boundaries, architecture, wallet, tournaments, security

## Context

The MusterBox SDK ships into untrusted game-client environments (Unity, Godot,
native binaries). It also drives gameplay telemetry, session management, and
user-facing flows. If the SDK were permitted to *execute* business logic —
constructing tournaments, resolving match outcomes, or moving funds — every
installed game binary would become an authority that an attacker could tamper
with.

The backend is the only party that holds cryptographic authority, validation
rules, and financial state. To keep this invariant enforceable, the SDK's role
must be codified as **facilitator only**: it transports requests and streams
backend-dictated outcomes, and never decides them.

## Decision

The SDK **facilitates**; the backend **authorizes and executes**.

### What the SDK MAY do

- Translate game-engine calls into well-formed backend requests.
- Emit gameplay *events* (`match_started`, `score_submitted`, `purchase_requested`).
- Surface backend-dictated *outcomes* (`tournament_completed`, `reward_granted`, `purchase_completed`).
- Validate request *shape* locally (schema/format checks only — never business rules).
- Trigger the backend's secure PIN-verification flow (e.g. request an OTP,
  forward a PIN hash) **without** validating or storing the PIN.
- Read status/state surfaced by the backend for display purposes.

### What the SDK MUST NEVER do

- Construct, resolve, or mutate tournaments or matches.
- Decide winners, distribute rewards, or settle prizes.
- Move funds, mutate balances, or approve/deposit/withdraw money.
- Validate a user PIN, or retain a PIN/secret in memory or storage.
- Sign a Solana `Transaction` with a locally-held key, or construct
  transaction bytes for submission.
- Generate, store, or expose seed phrases / mnemonics (see ADR-078).
- Maintain local state machines that resolve game, match, or financial outcomes.

### Enforcement

1. The SDK public API contains **no** functions that construct or sign
   transactions, resolve tournaments, or validate PINs.
2. Static boundary tests in `crates/musterbox-e2e/tests/boundary_enforcement.rs`
   fail the build if forbidden capabilities appear in the SDK's public API.
3. All financial and tournament operations are backend endpoints; the SDK only
   forwards requests and relays responses/events.

## Consequences

- Security-critical logic is confined to the backend where it can be audited,
  rate-limited, and updated without a game release.
- The SDK remains shippable to untrusted environments with a minimal trust
  surface.
- New features that look like "local convenience" (offline match resolution,
  cached balance math) are automatically suspect and require an ADR review.

## Related

- ADR-078: MPC-Only Wallet Mandate
- `docs/architecture/SDK_ARCHITECTURE_CONTRACT.md`
- `docs/security/WALLET_SECURITY_POLICY.md`
