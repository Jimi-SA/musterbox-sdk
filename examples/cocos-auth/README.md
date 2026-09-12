# MusterBox Cocos — Authentication Sample (`examples/cocos-auth/`)

Demonstrates the production authentication flow with the typed session status
projection: **Authenticate → watch `session-*` events → restore/refresh on
relaunch → logout**.

## What is here

```
examples/cocos-auth/
└── assets/scripts/
    └── MusterBoxAuth.ts      # a Cocos Creator Component driving the adapter
```

Source only — copy into a real Cocos Creator 3.8.x project. The certified
runtime is the sole authentication client (ADR-082): the adapter relays
`authenticate` / `refresh` / `logout` across the facade and never sees tokens.

## What it demonstrates

- **Restore-session pattern** — `getSessionStatus()` (a typed read-only
  projection of `authenticated` / `session` / `state`) decides whether to
  `refresh()` a live session or `authenticate()` fresh on relaunch.
- **Typed session events** — `getSdkEventTag` + `isKnownTag` decode the
  runtime's `session-opened` / `session-refreshed` / `session-logout-failed` /
  `session-closed` tags without any adapter-side state logic.
- **Graceful logout** — `logout()` is server-revoking; failures surface the
  runtime's `session-logout-failed` event.
- **Typed rejection handling** — auth failures reject with `MusterBoxError`
  (e.g. `AUTH_REJECTED`), and the sample records the attempt as a gameplay
  event through the certified pipeline.

## Adding to a Cocos Creator project

1. Install `@musterbox/cocos` or sync-copy the adapter sources into
   `assets/musterbox/` (see `docs/cocos/INSTALL.md`).
2. Copy `assets/scripts/MusterBoxAuth.ts` into your project's `assets/`.
3. Attach `MusterBoxAuth` to a persistent node and add the **MusterBox web
   build template** so `window.MusterBoxWeb` is present at runtime.

## API used

```
sdk.initialize(config)  -> await
sdk.start()             -> sync
sdk.getSessionStatus()  -> SessionStatus (authenticated | session | state)
sdk.authenticate(id, pw) -> SessionInfo
sdk.refresh()           -> RuntimeStatus
sdk.logout()            -> RuntimeStatus
sdk.on('*', ...)        -> SdkEvent stream (getSdkEventTag / isKnownTag)
sdk.submitEvent(kind, payload)
sdk.shutdown()
```

See `docs/cocos/AUTHENTICATION.md` for the full auth guide.
