# ADR-080: Native-Owned Secure Purchase Lifecycle

**Status:** Accepted  
**Date:** 2026-08-02  
**Deciders:** SDK Architecture Team, Security Engineering, Godot Integration  
**Tags:** purchase, secure-modal, pin, mpc, information-boundary, godot

## Context

The SDK exposes an MPC-backed secure purchase flow. Earlier iterations of the
Godot integration leaked the transaction's internals to the game and the game
bridge: session tokens, PIN entry states, attempt counters, and intermediate
verify results were reachable as API surfaces (`start_secure_pin_session`,
`verify_secure_pin`, `secure_purchase_result`), enabling — and in practice
encouraging — game-side orchestration and debugging of the transaction.

That is the wrong boundary. A purchase is a one-way action from the player's
point of view: either the wallet is debited (a completed purchase with its
backend receipt) or it is not (a failure, with a code the UI may surface).
Everything between "tap Buy" and "final outcome" — environment pre-flight,
one-time PIN session mint, PIN verification, MPC execution, retry/lockout
accounting — is SDK-owned transaction internals. Neither the game nor the game
bridge may see, drive, or re-implement any of it.

## Decision

The Godot native extension **owns the entire secure purchase circle**, and the
game + game bridge observe exactly one final outcome per purchase.

- **Owner:** `adapters/godot/rust/src/secure_modal.rs` — the native
  `SecurePinModal` runs the state machine (env pre-flight → one-time backend
  PIN session → Review / PIN / Processing / Result) and performs the mint /
  verify HTTP round-trips. A positive verify both executes the MPC withdrawal
  server-side (the backend settles the tx) and returns the backend's
  verify-response JSON as the completed result.
- **Boundary contract (the only surfaces):**
  - `begin_purchase(...)` — the only entry point.
  - `purchase_completed(payload)` — success; payload is the backend
    verify-response JSON (transaction id, etc.).
  - `purchase_failed(code, message)` — failure; code/message come from the
    backend (e.g. `ERR_VALIDATION_FAILED` + the insufficient-balance message),
    never fabricated client-side.
  - `purchase_cancelled()` — player dismissed the flow.
- **No transaction internals cross the boundary.** PIN digits, session
  tokens/ids, attempt counters, and modal state transitions are never exposed
  on the addon, bridge, or game APIs. The game's bridge returns the same
  `{ok, status, data, error, message}` shape it always did; the game's buying
  surface (`mpc_purchase`) is unchanged.
- **Test seams are gated and headless-only.** `set_test_auto_pin`,
  `set_test_auto_retry`, `set_test_auto_dismiss`, and `set_test_forced_risks`
  drive the real native flow (env pre-flight + server-side verify) so E2E can
  exercise it without a human tapping the pad. They are bridge test seams and
  are never part of the product UI path.
- **Addon is a thin relay.** `addons/musterbox/musterbox.gd` forwards
  `request_secure_purchase(...)` → `begin_purchase(...)`, awaits the single
  final outcome, and parses the success payload. It holds no transaction state.
  The SDK and game copies of this file are kept byte-identical.

### Relationship to ADR-081 / 22A

ADR-081 and the 22A boundary report record that `secure_modal.rs`'s purchase
orchestration and `reqwest` backend client belong in the Rust SDK core, as a
scheduled migration. This ADR does not change that target. It fixes the
*information boundary first*: regardless of which layer eventually owns the
state machine, the game and bridge observe one final outcome and nothing else.
The Rust-core relocation remains the documented follow-up and must preserve
this contract unchanged.

## Consequences

- Removing the intermediate debug surfaces makes it structurally impossible for
  a game-side or bridge-side bug to interfere with a live transaction, and for
  debugging tooling to leak session credentials.
- The game cannot bypass, re-drive, or re-orchestrate a purchase; it can only
  start one and await the outcome.
- Failure UX is driven by backend-authoritative codes/messages surfaced through
  `purchase_failed`; the game never invents failure reasons.
- The addon must stay a relay — any future logic added to `musterbox.gd` beyond
  forwarding/awaiting is a boundary regression and must be reviewed as such.
- Headless E2E now exercises the real lifecycle (wrong-PIN → retry → lock,
  insufficient-balance rejection) through the native extension, closing the gap
  between test and production behavior.

## Related

- ADR-081: SDK Architecture Boundaries
- ADR-078: MPC-Only Wallet Mandate
- ADR-077: SDK as Facilitator, Backend as Authority
- `reports/PROMPT_22A_ARCHITECTURE_BOUNDARY_REPORT.md` (scheduled
  secure_modal → SDK-core migration)
- Backend: `src/security/security.service.ts` (PIN session + `executeMpc`),
  `src/wallet/wallet.service.ts` (`createUnsignedWithdrawalTx` balance checks)
