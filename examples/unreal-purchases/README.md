# MusterBox Unreal — Purchases Sample (`examples/unreal-purchases/`)

Demonstrates the secure-PIN purchase flow through the three **async** purchase
relays: **PurchaseRequest → PurchaseVerify → PurchaseReport**. The SDK owns
environment pre-flight, the one-time PIN session, and the endpoint contract
(ADR-080); the actor only relays JSON in and forwards outcome JSON out.

## What is here

```
examples/unreal-purchases/
└── Source/DemoGame/
    ├── DemoGame.Build.cs                  # module referencing the MusterBox plugin
    ├── Public/MusterBoxPurchaseDemoActor.h
    └── Private/MusterBoxPurchaseDemoActor.cpp
```

This is source only — copy it into a real Unreal project.

## What it demonstrates

1. **PurchaseRequest({item_id, amount, purchase_id, platform})** → the SDK runs
   the environment integrity pre-flight and replies `Ready` (PIN session) or
   `Blocked` (compromised device).
2. **PurchaseVerify({session_id, pin})** → the SDK checks the PIN against the
   minted one-time session → `Valid` / `WrongPin` / `Failed`.
3. **PurchaseReport({purchase_id, status})** → the SDK reports the
   completed/failed purchase to the backend → `{"reported":true}`.
4. **Honest failure** — without a session the relay fails with FFI code 8
   (`SessionNotAuthenticated`); success is never fabricated.

Each relay completes via `OnPurchaseResult` (`FMusterBoxPurchaseResult`: `bOk`,
`Json` = the SDK's reply verbatim, `Error`). Interpret `Json` through the SDK
contract — the adapter does not classify outcomes.

## Adding to a Unreal project (UE 5.3+)

1. Create a C++ project and copy the **MusterBox** plugin into
   `YourProject/Plugins/MusterBox/` (or the engine's `Plugins/` folder).
2. Copy this `Source/DemoGame/` folder into your project's `Source/`.
3. Add the plugin to your project's `.uproject`:
   ```json
   {
     "FileVersion": 3,
     "Plugins": [ { "Name": "MusterBox", "Enabled": true } ]
   }
   ```
4. Place an `AMusterBoxPurchaseDemoActor` in a level and press Play.

## Blueprint equivalent

Use the **Async Purchase** Blueprint node (select Request/Verify/Report), or
call `PurchaseRequest` / `PurchaseVerify` / `PurchaseReport` and bind
`OnPurchaseResult`. See `docs/unreal/PURCHASES.md` and
`docs/unreal/BLUEPRINT_GUIDE.md`.
