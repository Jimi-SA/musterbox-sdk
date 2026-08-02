# Wallet Security Policy

## Mandate

> Seed phrases are never generated, stored, or exposed by the MusterBox SDK.
> All wallets are MPC-managed.

This is the operative statement of ADR-078. It is **permanent** and enforced by
static boundary tests in `crates/musterbox-e2e/tests/boundary_enforcement.rs`.

## Scope

- **In scope:** the SDK's public API, wallet-facing modules, and this SDK
  repository. The product SDK (`musterbox-sdk`, `musterbox-client`) exposes **no**
  API for seed phrases, mnemonics, local keypairs, or local transaction signing.
- **Out of scope (by design):** the backend's internal MPC custody and signing
  logic, and the isolated e2e test harness (`musterbox-e2e`), which exercises the
  backend's real withdrawal flow against a throwaway dev validator using a
  dedicated dev-only keypair. The harness is test tooling, not product API.

## Rules

1. **MPC-only.** All wallet creation, management, and signing interactions route
   through the backend's MPC infrastructure.
2. **No secret material in the SDK.** The SDK may surface public identifiers
   (public keys, deposit addresses) relayed from the backend, but never private
   keys, mnemonics, or PINs.
3. **No local signing.** The SDK never constructs or signs a Solana `Transaction`.
   Transaction objects belong exclusively to the backend.
4. **PIN hygiene.** The SDK forwards PIN verification to the backend and never
   validates, stores, or logs PIN material.
5. **Redaction defense-in-depth.** The redaction allowlists in
   `musterbox-config` and `musterbox-diagnostics` continue to scrub legacy
   `seed_phrase`/`mnemonic` key names from logs and diagnostics. These lists are
   security features and must not be removed merely because the SDK no longer
   produces such secrets.

## Violations

Any SDK code, documentation, or test that:

- generates, stores, transmits, or displays a seed phrase / mnemonic, or
- constructs/signs a local Solana transaction, or
- validates a user PIN,

is a **critical security defect** and fails the boundary enforcement test suite.

## Related

- ADR-077: SDK as Facilitator, Backend as Authority
- ADR-078: MPC-Only Wallet Mandate
- `docs/integration/PURCHASE_FLOW_GUIDE.md`
- `docs/security/REDACTION_POLICY.md`
- `docs/security/SECRET_DETECTION.md`
