# MusterBox SDK Architecture Contract

## 1. SDK Responsibilities

The SDK is **allowed** to:

- Initialize a game integration
- Establish authenticated user sessions (via backend-issued tokens)
- Submit gameplay events
- Receive platform events
- Maintain network connections (when implemented)
- Buffer events temporarily for offline resilience
- Retry safe operations with backoff
- Expose engine-friendly APIs
- Perform local schema validation for convenience
- Produce diagnostics and health reports
- Support sandbox testing modes
- Package native libraries for game engines

## 2. Backend Responsibilities

The following must remain server-side:

- Tournament outcomes and match validation
- Reward, XP, and achievement allocation
- Streak decisions and gamification logic
- Wallet balances and financial operations
- Withdrawal approval and deposit confirmation
- Entry-fee settlement and prize distribution
- Anti-cheat decisions
- User permissions and role assignment
- Developer, organizer, and game approval
- Server-side rate limiting
- Final gameplay truth, financial truth, and identity truth

## 3. Engine Adapter Responsibilities

Unity, Godot, and future wrappers may:

- Translate engine-native strings and dictionaries
- Handle engine lifecycle events and signals
- Route events between engine main thread and SDK
- Platform-specific file path resolution
- Platform-specific secure storage calls

They must **not** duplicate:

- Authentication workflows
- Retry logic
- Event sequencing
- Protocol parsing
- Session state machines
- Queue management
- Error classification
- Business rules
- Security decisions

## 4. Forbidden Responsibilities

The following must **never** be implemented inside the SDK:

- Tournament outcome decisions
- Match validation logic
- Reward allocation
- XP allocation
- Achievement allocation
- Streak decisions
- Wallet balance management
- Wallet transfers
- Withdrawal approval
- Deposit confirmation
- Entry-fee settlement
- Prize distribution
- Anti-cheat decisions
- User permission management
- Role assignment
- Developer/organizer/game approval
- Server-side rate limiting
- Final gameplay truth
- Financial truth
- Identity truth

## 4.1 Strictly Forbidden Actions

These actions are **permanently forbidden** in the SDK's public API and any
wallet-facing module (see ADR-077 and ADR-078). The static boundary tests in
`crates/musterbox-e2e/tests/boundary_enforcement.rs` fail the build if any of
them appear in the product SDK source.

1. **Local transaction construction or signing.** The SDK MUST NOT build,
   serialize, or sign a Solana `Transaction` (no `Keypair`, no `partial_sign`,
   no transaction bytes). The backend's MPC infrastructure owns all transaction
   objects; the SDK only carries transaction *metadata* and *status*.
2. **Seed phrase / mnemonic handling.** The SDK MUST NOT generate, store,
   transmit, or display a seed phrase, mnemonic, or local keypair. MPC-only.
3. **Tournament / match resolution.** The SDK MUST NOT construct brackets,
   resolve match outcomes, or distribute prizes. It sends gameplay *events* and
   relays backend-dictated *outcomes* only.
4. **PIN validation.** The SDK MUST NOT validate, retain, or log a user PIN.
   It only triggers the backend's secure PIN-verification flow and forwards the
   verification request.
5. **Local financial state machines.** The SDK MUST NOT maintain local state
   that settles, refunds, or pays out anything.

## 5. Trust Boundaries

| Boundary | Trust Level |
|---|---|
| Game client | Untrusted |
| Engine adapter | Untrusted |
| Distributed native SDK binary | Untrusted |
| Device storage | Potentially compromised |
| Network input | Untrusted |
| Backend acceptance | Authoritative |

## 6. Data Classification

| Category | May Pass Through SDK | Notes |
|---|---|---|
| Public configuration | Yes | Game metadata, server lists |
| Player session information | Yes | Session IDs, player display names |
| Sensitive session tokens | Yes (encrypted) | Short-lived, backend-issued |
| Gameplay telemetry | Yes | Events, metrics |
| Financial information | Limited | Wallet balances (read-only display), no operations |
| Administrative information | No | Backend-only |
| Secret material | Never | No keys, no credentials, no seeds |

## 7. Failure Philosophy

The SDK must:

- Fail predictably with stable error codes
- Avoid blocking the game thread
- Avoid silent data loss
- Avoid pretending provisional events are accepted
- Surface stable error codes to engines
- Redact sensitive information in logs
- Recover only where recovery is safe
- Never invent backend success
- Treat all local results as provisional

## 8. Compatibility Philosophy

The following versions are maintained independently:

| Version | Scope |
|---|---|
| SDK semantic version | Crate releases |
| Protocol version | Wire format |
| Configuration schema version | Config files |
| FFI ABI version | Cross-engine interface |
| Unity adapter version | Unity-specific binding |
| Godot adapter version | Godot-specific binding |
| Minimum compatible backend version | Integration compatibility |
