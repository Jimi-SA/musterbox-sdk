# MusterBox Defold — Purchases

Purchase flows are relayed **verbatim** to the certified SDK. The adapter does
not orchestrate payments; it forwards `request` → `verify` → `report` JSON and
returns the SDK's decoded responses.

The request shapes below are the **certified** purchase contract (see
`crates/musterbox-ffi/src/lib.rs` and `docs/decisions/ADR-089`). The adapter
adds no business logic.

## Native platforms (desktop, Android, iOS)

```lua
local musterbox = require("musterbox")

-- 1. Pre-flight request (PIN session mint)
local preflight, err = musterbox.purchase_request({
    item_id = "gem_pack",       -- non-empty string
    amount = 9.99,              -- number
    purchase_id = "p-0001",     -- non-empty string (store-side id)
    platform = "desktop",       -- optional
})
if not preflight then
    print("purchase_request rejected: " .. tostring(err))
    return
end
if not preflight.ready then
    print("blocked:", preflight.level)   -- preflight.blocked, risks[]
    return
end
local session = preflight.session          -- { session_id, session_token,
                                           --   expires_in_ms, env_level }
print(session.session_id, session.env_level)

-- 2. Single-shot server-side PIN verification
local verify, v_err = musterbox.purchase_verify({
    session_id = session.session_id,
    session_token = session.session_token,
    pin = "1234",
    amount = 9.99,
    destination_address = "0x…",
    idempotency_key = "idem-0001",
})
if not verify then
    print("purchase_verify rejected: " .. tostring(v_err))
    return
end
if verify.valid then
    print("verified:", verify.payload)
elseif verify.wrong_pin then
    print("wrong pin, locked:", verify.locked, "attempts:", verify.attempts)
else
    print("failed:", verify.code, verify.message)
end

-- 3. Best-effort security-event audit report
local report, r_err = musterbox.purchase_report({
    event_type = "pin_verified",
    details = { purchase_id = "p-0001" },
})
if not report then
    print("purchase_report rejected: " .. tostring(r_err))
else
    print("report accepted:", report.reported)
end
```

Each function accepts a table or a JSON string and returns the SDK's decoded
response table, or `nil + err`.

## Contract summary

| Call | Request fields | Response (success) |
|---|---|---|
| `purchase_request` | `item_id`, `amount`, `purchase_id`, `platform`?, `details`? | `{ ready, session{ session_id, session_token, expires_in_ms, env_level } }` or `{ ready:false, blocked, level, risks }` |
| `purchase_verify` | `session_id`, `session_token`, `pin`, `amount`, `destination_address`, `idempotency_key` | `{ valid, payload }` / `{ valid:false, wrong_pin, locked, attempts }` / `{ valid:false, failed, code, message }` |
| `purchase_report` | `event_type`, `details`? | `{ reported: true }` |

There is no `getPurchaseStatus` op in the certified ABI (27A config rework
removed the pre-27A `confirm`/`checkout`/`cancel` operations). The secure-PIN
flow above is the supported purchase surface.

## HTML5

Purchases and secure-PIN flows are **not available on the HTML5 runtime**
(ADR-089 posture, matches the Cocos adapter):

```lua
local out, err = musterbox.purchase_request({ item_id = "x", amount = 1, purchase_id = "p" })
-- out == nil, err == "purchases are not available on the HTML5 runtime"
```

Ship purchase builds as native binaries; the web facade (ADR-085/086) supports
core session/event flows only.

## Contract

The JSON shapes, error codes and PIN semantics are the SDK's purchase contract
— see `crates/musterbox-ffi/src/lib.rs` (purchase section) and
`docs/decisions/ADR-089`. The adapter adds no business logic.

See `examples/defold-purchases/` for a working sample.
