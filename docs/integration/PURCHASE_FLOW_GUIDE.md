# In-Game Purchase Flow Guide

This guide documents the **only** supported sequence for an in-game purchase
(e.g. buying the "Eclipse" skin) and makes explicit where the SDK's
responsibility ends.

## Roles

| Party | Role |
|---|---|
| Game engine | Initiates the purchase, renders the native PIN pad, shows the result |
| MusterBox SDK | Facilitator only: forwards requests, relays backend events, emits UI signals |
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

    G->>S: sdk.request_purchase(asset_id="eclipse", amount=19.99)
    Note over S: validates request *shape* only
    S->>B: POST /purchases {assetId, amount}
    B-->>S: PurchasePending {purchaseId}
    S-->>G: event PurchasePending
    S-->>G: event PinRequired {purchaseId}
    G->>G: show secure native PIN pad
    G->>S: sdk.submit_pin_verification(purchaseId, pin_hash)
    Note over S: forwards pin_hash; does NOT inspect it
    S->>B: POST /purchases/:id/pin {pinHash}
    B->>B: validate PIN (backend)
    B->>B: MPC signing + transaction execution
    B-->>S: PurchaseCompleted {receipt}
    S-->>G: event PurchaseCompleted {receipt}
```

## Step-by-step

1. **Request** — the game calls `sdk.request_purchase(asset_id, amount)`. The
   SDK validates the request format (types, non-empty id, positive amount) and
   sends it to the backend.
2. **Pending** — the backend validates entitlement/balance and answers with a
   `PurchasePending` state carrying a `purchaseId`. The SDK relays this to the
   game.
3. **PIN required** — the SDK emits `PinRequired`. The game engine renders a
   **secure, native PIN pad** (never an SDK-rendered one).
4. **PIN submission** — the game calls `sdk.submit_pin_verification(purchaseId,
   pin_hash)`. The SDK forwards the hash to the backend unchanged. **The SDK does
   not validate the PIN, and never retains it.**
5. **Backend authority** — the backend verifies the PIN, orchestrates MPC
   signing, executes the transaction, and returns `PurchaseCompleted`.
6. **Result** — the SDK emits `PurchaseCompleted` with the receipt to the game.

## Explicitly NOT the SDK's job

- Checking whether the wallet has funds.
- Deciding the price or the entitlement rules.
- Building or signing the Solana transaction.
- Marking a purchase complete before the backend does.
- Caching the PIN or the purchase result as authoritative state.

## Related

- ADR-077: SDK as Facilitator, Backend as Authority
- ADR-078: MPC-Only Wallet Mandate
- `docs/security/WALLET_SECURITY_POLICY.md`
