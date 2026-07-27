# ADR-003 — Backend Remains Authoritative

## Status

Accepted

## Context

Game clients run on user-controlled devices. Any code shipped to a client can be inspected, modified, or bypassed. If the SDK were authoritative for rewards, tournament outcomes, or financial operations, a compromised client could fabricate wins, steal currency, or manipulate rankings.

## Decision

The SDK is a bridge, not the authority. The backend is authoritative for:

- Tournament outcomes and match validation
- Reward, XP, and achievement allocation
- Wallet balances and financial operations
- Anti-cheat decisions
- User permissions and role assignment
- All gameplay truth, financial truth, and identity truth

The SDK may produce local provisional results that the backend must accept or reject.

## Consequences

- Local validation is convenience, not security
- All critical operations require backend acceptance
- The SDK must handle rejection gracefully
- Offline mode provides degraded functionality, not full authority
