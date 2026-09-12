# MusterBox Cocos — Purchase Boundary Sample (`examples/cocos-purchases/`)

Demonstrates the **certified web boundary** for purchases.

## The boundary (important)

The web runtime (`@musterbox/sdk-js` over the frozen 13-function wasm surface,
ADR-086) has **no purchase API**. Purchases
(`purchase_request` / `purchase_verify` / `purchase_report`) exist only on the
native C ABI 1.2.0 surface (ADR-089) and are reached from **native** Cocos
builds via the native adapters.

`@musterbox/cocos` is a zero-logic relay (ADR-090): it cannot and must not
fabricate a purchase API. This sample shows the correct use of the web build:

- purchase **intent** and **outcome** are recorded as gameplay events through
  the one certified web path — `submitEvent`;
- the actual transaction is delegated to a **native build + native purchase
  adapter**, which reports back through the same event stream.

## What is here

```
examples/cocos-purchases/
└── assets/scripts/
    └── MusterBoxPurchases.ts      # a Cocos Creator Component
```

Source only — copy into a real Cocos Creator 3.8.x project.

## What it demonstrates

- `purchase(itemId)` records `purchase_requested` (with `native_only: true`)
  and returns `false`, warning that the web runtime has no purchase API.
- `reportPurchase(itemId, receiptId)` — call this from your **native purchase
  adapter** to report `purchase_completed` through the certified stream.
- Shop lifecycle events (`shop_session_started`) flow through `submitEvent`.

## Adding to a Cocos Creator project

1. Install `@musterbox/cocos` or sync-copy the adapter sources into
   `assets/musterbox/` (see `docs/cocos/INSTALL.md`).
2. Copy `assets/scripts/MusterBoxPurchases.ts` into your project's `assets/`.
3. Attach `MusterBoxPurchases` to a persistent node and add the **MusterBox web
   build template** so `window.MusterBoxWeb` is present at runtime.

## API used

```
sdk.submitEvent('purchase_requested' | 'purchase_completed' | ..., payload)
```

See `docs/cocos/API_REFERENCE.md` (events) for the submit-event contract.
