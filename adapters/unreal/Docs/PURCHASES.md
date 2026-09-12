# MusterBox Unreal — Secure Purchases

The Unreal adapter exposes the secure-PIN purchase flow as three **async**
relays that pass JSON through to the SDK verbatim. The SDK owns pre-flight
checks, the endpoint contract, the one-time PIN session, and the bearer token;
the adapter owns **only** thread marshaling (ADR-080/083). No purchase
endpoint, token, or PIN logic exists in Unreal.

## API surface

| Function | FFI relay | Completes on |
|---|---|---|
| `PurchaseRequest(RequestJson)` | `purchase_request` | `OnPurchaseResult` (async) |
| `PurchaseVerify(VerifyJson)` | `purchase_verify` | `OnPurchaseResult` (async) |
| `PurchaseReport(ReportJson)` | `purchase_report` | `OnPurchaseResult` (async) |

Each returns `FMusterBoxPurchaseResult`:

```cpp
struct FMusterBoxPurchaseResult
{
    bool bOk;                 // relay result (not the business outcome)
    FString Json;             // SDK reply, verbatim (Ready/Blocked/…)
    FMusterBoxError Error;    // honest relay failure, e.g. code 8
};
```

`bOk == true` means the SDK accepted the request and returned a reply JSON —
interpret the reply through the SDK contract. `bOk == false` means the relay
failed honestly (no session → code 8 `SessionNotAuthenticated`, etc.). The SDK
never fabricates success, and neither does the adapter.

## Flow

1. `Initialize(Config)` + `Start()` (see QUICKSTART).
2. `Authenticate(Identifier, Password)` — bind `OnAuthenticated`.
3. `RefreshSession()` — optional; `{"refreshed":false}` is a valid outcome.
4. `PurchaseRequest({item_id, amount, purchase_id, platform})` → SDK replies
   with the PIN-session outcome (`Ready` / `Blocked`).
5. `PurchaseVerify(verify JSON with the one-time session)` → SDK checks the PIN
   against the minted session.
6. `PurchaseReport(report JSON)` → SDK reports the completed/failed purchase to
   the backend.

See `examples/unreal-basic/Source/DemoGame/Private/MusterBoxPurchaseDemoActor.cpp`
for a walk-through (in C++) and `BLUEPRINT_GUIDE.md` for the **Async Purchase**
Blueprint node.

## Boundary guarantees (enforced)

- `scripts/check-sdk-boundaries.sh` asserts the Unreal adapter contains no
  purchase endpoint paths, no HTTP client, and no token persistence
  (`.cpp/.h` scan). All three relays go through the one shared worker
  `RunPurchaseRelay`, which touches plain data only.
- `get_session_status` returns `bAuthenticated / has_valid_token / game_id /
  session_id` — never tokens (ADR-082).
