# MusterBox Defold — Authentication Sample (`examples/defold-auth/`)

Demonstrates the auth flow: **create → start → authenticate → session status →
refresh_session → logout → shutdown**, using `on()`/`off()` callbacks for async
outcomes and the `(nil, err)` convention for failures.

## What is here

```
examples/defold-auth/
└── musterbox_auth.script    # a Defold game-object script driving the adapter
```

Source only — copy into a real Defold project (see `docs/defold/INSTALL.md`).

## Expected console output

```
[MusterBoxAuth] session: <session-id>
[MusterBoxAuth] session status: authenticated=true
[MusterBoxAuth] session refreshed
[MusterBoxAuth] logged out
```

On HTML5 the session is created through the certified JS facade and
`authenticated` arrives via the async outbox drained from `update()`.
