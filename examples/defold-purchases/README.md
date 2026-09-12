# MusterBox Defold — Purchases Sample (`examples/defold-purchases/`)

Demonstrates the purchase relays: **purchase_request → purchase_verify →
purchase_report**, all forwarded verbatim as JSON to the certified SDK.
Native platforms only — on HTML5 the adapter returns
`"purchases are not available on the HTML5 runtime"` (see
`docs/defold/KNOWN_LIMITATIONS.md`, ADR-089).

## What is here

```
examples/defold-purchases/
└── musterbox_purchases.script    # a Defold game-object script driving the adapter
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxPurchases] purchase_request: status=pending pin_required=true
[MusterBoxPurchases] purchase_verify: status=verified
[MusterBoxPurchases] purchase_report: accepted=true
```

Offline: the SDK rejects the request with a typed error; the sample logs it and
stops, exercising the rejection path exactly like `examples/unreal-purchases/`.
