# ADR-078: MPC-Only Wallet Mandate

**Status:** Accepted  
**Date:** 2026-08-01  
**Deciders:** SDK Architecture Team, Security Engineering, Platform Engineering  
**Tags:** wallet, mpc, security, secret-handling

## Context

Historically, wallets were provisioned by generating a BIP-39 mnemonic
("seed phrase") that the client held, backed up, and used to sign transactions.
In an untrusted game-client environment this pattern is a standing liability:
the seed material exists in device storage, can be exfiltrated by a compromised
binary, and can never be rotated without a full wallet migration.

The backend operates a Multi-Party Computation (MPC) wallet infrastructure that
splits signing authority across parties, so no single device ever holds a
complete private key and no recoverable seed ever exists client-side.

## Decision

The MusterBox SDK **retires seed-phrase generation, storage, and exposure permanently**.

- All wallet creation, management, and signing interactions MUST route through
  the backend's MPC infrastructure.
- The SDK MUST NOT generate, store, transmit, or display a mnemonic / seed phrase.
- The SDK MUST NOT hold or manipulate a full private key, and MUST NOT construct
  or sign Solana `Transaction` objects locally.
- Wallet identifiers (public keys, deposit addresses) MAY be surfaced by the
  backend and displayed, but their associated secret material never reaches the SDK.
- Any SDK API that appears to expose "my backup phrase", "my private key", or
  "local keypair" is a critical security defect and MUST be rejected in review
  and by the static boundary tests.

### Scope

- **In scope (this mandate):** the SDK's public API, its wallet-facing modules,
  documentation, and the static boundary tests.
- **Out of scope:** the backend's own internal key custody and MPC signing
  logic, and the isolated e2e test harness (`musterbox-e2e`), which intentionally
  exercises the backend's real withdrawal flow against a throwaway dev validator
  with a dedicated dev-only keypair. The harness is test tooling, not product API.

## Consequences

- No recoverable seed material ever exists on a game device, shrinking the
  attack surface for key exfiltration.
- Wallet recovery/rotation becomes an MPC policy decision handled by the backend
  rather than a client-side "backup phrase" ritual.
- Some legacy tooling and documentation referencing seed phrases must be
  corrected or explicitly scoped as retired.
- Redaction allowlists that protect legacy `seed_phrase`/`mnemonic` config keys
  remain in place as defense-in-depth for log hygiene.

## Related

- ADR-077: SDK as Facilitator, Backend as Authority
- `docs/security/WALLET_SECURITY_POLICY.md`
- `docs/integration/PURCHASE_FLOW_GUIDE.md`
