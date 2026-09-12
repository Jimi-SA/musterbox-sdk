# In-Game Purchase Flow Guide

This guide documents the **only** supported sequence for an in-game purchase
(e.g. buying the "Eclipse" skin) and makes explicit where the SDK's
responsibility ends.

## Roles

| Party | Role |
|---|---|
| Game engine | Initiates the purchase, renders the native PIN pad, shows the result |
| MusterBox SDK | Facilitator only: runs environment preflight, mints a one-time PIN session, forwards the PIN hash for backend verification, reports security events |
| MusterBox backend | Authority: validates PIN, runs MPC signing, executes the transaction, records the outcome |

## Principles

- The SDK **never** validates the PIN.
- The SDK **never** sees, holds, or signs a transaction.
- The backend **never** reveals a secret or private key to the SDK.
- A purchase is only ever "completed" when the backend says so.

## Sequence

```mermaid
sequenceDiagram
    participant G as Game engine
    participant S as MusterBox SDK
    participant B as MusterBox backend (MPC)

    G->>S: purchase_client().mint_pin_session(MintRequest)
    S->>S: environment preflight (integrity risks)
    S->>B: POST /api/v1/security/pin-session (mint)
    B-->>S: one-time PinSession {sessionId, sessionToken, TTL}
    S-->>G: PurchasePreflight::Ready { session }
    G->>G: show secure native PIN pad
    G->>S: verify_pin(sessionId, sessionToken, pin, VerifyRequest)
    Note over S: forwards pin hash; does NOT inspect it
    S->>B: POST /api/v1/security/pin-session/:id/verify
    B->>B: validate PIN (backend) + MPC signing + transaction
    B-->>S: valid / wrongPin / failed
    S-->>G: PinVerifyOutcome
```

## Real API

```rust
use musterbox_sdk::purchase::{
    PurchaseClient, PinSession, PinVerifyOutcome, PurchasePreflight,
    MintRequest, VerifyRequest,
};
```

`PurchaseClient` is obtained from the SDK:

```rust
let client = sdk.purchase_client();   // Arc<PurchaseClient>

impl PurchaseClient {
    pub fn new(base_url: &str, access_token: Option<&str>) -> Result<Self, SdkError>;
    pub fn from_session(base_url: &str, session: Arc<SessionManager>) -> Result<Self, SdkError>;
    pub fn set_access_token(&self, access_token: Option<&str>);

    pub fn mint_pin_session(&self, request: &MintRequest) -> Result<PurchasePreflight, SdkError>;
    pub async fn mint_pin_session_async(&self, request: &MintRequest) -> Result<PurchasePreflight, SdkError>;

    pub fn verify_pin(
        &self, session_id: &str, session_token: &str, pin: &str,
        request: &VerifyRequest,
    ) -> Result<PinVerifyOutcome, SdkError>;
    pub async fn verify_pin_async(
        &self, session_id: &str, session_token: &str, pin: &str,
        request: &VerifyRequest,
    ) -> Result<PinVerifyOutcome, SdkError>;

    pub fn report_security_event(&self, event_type: &str, details: serde_json::Value) -> Result<(), SdkError>;
    pub async fn report_security_event_async(&self, event_type: &str, details: serde_json::Value) -> Result<(), SdkError>;
}
```

### Request and Result Types

```rust
pub struct MintRequest {
    pub item_id: String,        // item being purchased
    pub amount: f64,            // fiat amount
    pub purchase_id: String,    // idempotent purchase reference
    pub platform: String,       // default: host platform
    pub details: serde_json::Value,   // device detail object
    pub forced_risks: Vec<String>,    // test seam; empty in production
}

pub enum PurchasePreflight {
    Ready { session: PinSession },              // environment clean; minted session
    Blocked { level: String, risks: Vec<String> }, // environment integrity blocked
}

pub struct PinSession {
    pub session_id: String,     // one-time session identifier
    pub session_token: String,  // x-secure-session token
    pub expires_in_ms: i64,     // TTL
    pub env_level: String,
}

pub struct VerifyRequest {
    pub amount: f64,
    pub destination_address: String,
    pub idempotency_key: String,
}

pub enum PinVerifyOutcome {
    Valid { payload: serde_json::Value },   // backend accepted; full response
    WrongPin { locked: bool, attempts: i32 },
    Failed { code: String, message: String },
}
```

## Step-by-step

1. **Preflight + mint** — the game calls
   `client.mint_pin_session(&MintRequest::new(item_id, amount, purchase_id))`.
   The SDK runs an environment-integrity preflight; if risks are detected it
   returns `PurchasePreflight::Blocked { level, risks }` and the purchase stops.
   Otherwise the backend mints a one-time PIN session and the SDK returns
   `PurchasePreflight::Ready { session }`.
2. **PIN pad** — the game renders a **secure, native PIN pad** (never an
   SDK-rendered one). The Godot adapter's `SecurePinModal` owns this phase.
3. **Verification** — the game calls `client.verify_pin(session_id,
   session_token, pin, &VerifyRequest::new(amount, destination_address,
   idempotency_key))`. The SDK forwards the PIN hash to the backend unchanged.
   **The SDK does not validate the PIN and never retains it.** The call is
   single-shot: sessions are consumed on success and failures are rate-limited,
   so it is never retried.
4. **Backend authority** — the backend verifies the PIN, orchestrates MPC
   signing, executes the transaction, and returns a verification outcome.
5. **Result** — `PinVerifyOutcome::Valid { payload }` carries the backend
   receipt; `WrongPin { locked, attempts }` reports rejection and lockout
   state; `Failed { code, message }` reports transport/session errors.
6. **Security events** — the SDK can report audit events best-effort via
   `report_security_event` (backend returns 202).

## Explicitly NOT the SDK's job

- Checking whether the wallet has funds.
- Deciding the price or the entitlement rules.
- Building or signing the Solana transaction.
- Marking a purchase complete before the backend does.
- Caching the PIN or the purchase result as authoritative state.

## Related

- ADR-077: SDK as Facilitator, Backend as Authority
- ADR-078: MPC-Only Wallet Mandate
- ADR-080: Native-Owned Secure Purchase Lifecycle
- `docs/security/WALLET_SECURITY_POLICY.md`
