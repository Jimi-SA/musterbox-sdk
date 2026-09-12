# MusterBox Cocos — Authentication

The certified runtime is the **sole authentication client** (ADR-082): it owns
credentials, tokens, refresh, and the session lifecycle against the NestJS
control plane. The adapter never sees tokens — it only relays
`authenticate` / `refresh` / `logout` across the `window.MusterBoxWeb` facade.

## Flow

```
initialize(config)  ->  start()  ->  getSessionStatus()
                                          │
                    ┌─────────────────────┴─────────────────────┐
                    │ authenticated && session                  │ not authenticated
                    ▼                                           ▼
              refresh()  (rotate)                        authenticate(id, pw)
                    │                                           │
                    ▼                                           ▼
              session-refreshed                        session-opened
```

## Restore-session pattern (relaunch)

Use the typed `getSessionStatus()` projection to decide whether to refresh a
live session or log in fresh:

```ts
await sdk.initialize({ gameId: 'my-game', environment: 'sandbox' });
sdk.start();

const status = sdk.getSessionStatus(); // { authenticated, session, state }
if (status.authenticated && status.session) {
  await sdk.refresh();       // rotate the stored refresh token
} else {
  await sdk.authenticate('player@example.com', 'password');
}
```

`getSessionStatus()` is a pure read-only view of the runtime's status — the
adapter performs no session decision-making.

## Reacting to session events

Subscribe to `'*'` and decode tags with the pure narrowers
(see `EVENTS.md`):

```ts
sdk.on('*', (event) => {
  switch (getSdkEventTag(event)) {
    case 'session-opened':        break; // authenticated
    case 'session-refreshed':     break; // credentials rotated
    case 'session-logout-failed': break; // server-side logout failed
    case 'session-closed':        break; // session ended
  }
});
```

## Session expiry

Expiry is SDK-owned (ADR-082). There is no `session-expired` event today —
refresh expiry surfaces as the `RefreshFailed` error
(`code: 'refresh-failed'`). On a refresh failure, fall back to
`authenticate(...)`. After logout, `getSessionStatus()` reports
`authenticated: false` and `session: null`.

## Offline / rejection behavior

`authenticate` is async and network-backed. When the backend is unreachable
(or credentials are wrong) it rejects with a typed `MusterBoxError` carrying
the runtime's stable code (e.g. `auth`-related backend rejection
`backend-rejected`). Check `isMusterBoxError(err)` to narrow, and never log
credentials.

## Public surface

| Member | Signature | Notes |
|---|---|---|
| `authenticate(identifier, password)` | `async => SessionInfo` | Network-backed |
| `refresh()` | `async => RuntimeStatus` | Rotate via stored refresh token |
| `logout()` | `async => RuntimeStatus` | Server revocation + local cleanup |
| `getSessionStatus()` | `() => SessionStatus` | `{ authenticated, session, state }` |

See `examples/cocos-auth/` for a complete, runnable sample.
