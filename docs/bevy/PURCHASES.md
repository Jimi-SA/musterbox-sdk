# MusterBox Bevy Adapter — Purchases

Secure purchases are a core-owned concern (ADR-080/092). The Bevy adapter
relays business data to the session-backed `PurchaseClient` obtained from
`MusterBoxSdk::purchase_client()`; the client owns the HTTP transport, bearer
authentication, backend endpoint paths, the environment pre-flight, and the
response parsing. The adapter adds **no** purchase logic.

## 1. The flow

```
mint_pin_session(MintRequest)        verify_pin(&PinSession, pin, VerifyRequest)
        │  core pre-flight                     │  core single-shot verify
        ▼                                      ▼
 PreflightReady { session }            VerifyValid { payload }
 PreflightBlocked { level, risks }     VerifyWrongPin { locked, attempts }
   (core reported ENV_COMPROMISED)     VerifyFailed { code, message }
```

1. **Mint** — queue a `mint_pin_session` with business data. The core runs the
   environment integrity check first; a clean environment yields a one-time
   `PinSession`, a risky one yields `PreflightBlocked` (and the core reports
   `ENV_COMPROMISED` to the backend).
2. **Present the PIN** — the game shows the one-time PIN from
   `PreflightReady.session` to the player (out of band).
3. **Verify** — queue a `verify_pin` against the session. The backend consumes
   the session on success and rate-limits failures, so the verify is
   **single-shot** and never retried.

## 2. Queueing from game code

```rust
fn start_purchase(mut purchase: ResMut<MusterBoxPurchaseCommands>) {
    purchase.mint_pin_session(MintRequest::new("sword_01", 4.99, "purchase-42"));
}
```

React to the typed event:

```rust
fn on_purchase(mut events: MessageReader<MusterBoxPurchaseEvent>,
               mut purchase: ResMut<MusterBoxPurchaseCommands>,
               mut spawn: Commands) {
    for event in events.read() {
        match event {
            MusterBoxPurchaseEvent::PreflightReady { session } => {
                // Show the PIN to the player; keep the one-time session on an
                // entity so the purchase UI can drive the verify step.
                spawn.spawn(MusterBoxPinSession(session.clone()));
            }
            MusterBoxPurchaseEvent::PreflightBlocked { level, risks } => {
                warn!("purchase blocked — environment {level}: {risks:?}");
            }
            MusterBoxPurchaseEvent::VerifyValid { payload } => info!("verified: {payload}"),
            MusterBoxPurchaseEvent::VerifyWrongPin { locked, attempts } => {
                warn!("wrong PIN (attempt {attempts}, locked={locked})");
            }
            MusterBoxPurchaseEvent::VerifyFailed { code, message } => {
                warn!("verify failed: {code} — {message}");
            }
            MusterBoxPurchaseEvent::Failed { command, code, message } => {
                warn!("{command} failed ({code}): {message}");
            }
            MusterBoxPurchaseEvent::SecurityEventReported { event_type } => {}
        }
    }
}

fn submit_pin(mut purchase: ResMut<MusterBoxPurchaseCommands>,
              session: Res<MusterBoxPinSession>,
              pin: Res<PinInput>) {
    purchase.verify_pin(&session.0, &pin.0, VerifyRequest::new(4.99, "0xDest", "idem-1"));
}
```

## 3. Authentication requirement

The purchase client reads its bearer token from the **SDK session**. `mint` /
`verify` fail fast with `MBX-SDK-008` (`SessionNotAuthenticated`) until an
`authenticate` succeeds. Authenticate first; then start the purchase flow.

## 4. Threading note

`mint_pin_session` / `verify_pin` / `report_security_event` are **blocking**
calls driven synchronously from `musterbox_purchase_dispatch` (Update schedule).
The `PurchaseClient` contract makes them safe to call from engine worker
threads; a game that must avoid frame stutter around a slow verify may run the
verify from its own worker. The adapter keeps the simple synchronous path for
the user-gated PIN flow.

## 5. Security events

`report_security_event(event_type, details)` is the best-effort audit path
(backend returns 202). The core also reports `ENV_COMPROMISED` automatically
during a blocked pre-flight.

## 6. Boundaries

- The adapter declares no HTTP/WS client, embeds no endpoint paths, and never
  sees a bearer token.
- **No purchase-history surface:** the certified native core exposes no
  purchase-history API, so the adapter does not invent one. Track history in
  your own backend/analytics.
- `MintRequest.forced_risks` is a **test seam** (empty in production). The
  adapter tests use it to exercise the blocked pre-flight without a backend.
