# MusterBox Unreal — Authentication Sample (`examples/unreal-auth/`)

Demonstrates the full session lifecycle: **Initialize → Start →
Authenticate → SessionStatus → RefreshSession → Logout**, driven entirely
through the async delegates (`OnAuthenticated`, `OnSessionRefreshed`,
`OnSessionChanged`, `OnLogoutComplete`, `OnError`).

The SDK owns login, token state, refresh orchestration, and server-side
revocation (ADR-082). The actor only binds delegates and relays calls — it
contains **no authentication logic**.

## What is here

```
examples/unreal-auth/
└── Source/DemoGame/
    ├── DemoGame.Build.cs                  # module referencing the MusterBox plugin
    ├── Public/MusterBoxAuthDemoActor.h
    └── Private/MusterBoxAuthDemoActor.cpp
```

This is source only — copy it into a real Unreal project (creating `.uasset`
maps cannot be done from this repository).

## What it demonstrates

1. **Bind before calling** — every session call is asynchronous; delegates must
   be bound first.
2. **Authenticate** → `OnAuthenticated(bSuccess, SessionId)`. Success returns
   the SDK session id; failure detail arrives on `OnError`.
3. **Session status** → `GetSessionStatus()` returns `bAuthenticated` /
   `bHasValidToken` / `GameId` / `SessionId` — never tokens (ADR-082).
4. **Refresh** → `RefreshSession()`; `OnSessionRefreshed(true)` = token
   refreshed, `false` = expired / nothing to do.
5. **Logout** → asynchronous; completion via `OnLogoutComplete` +
   `OnSessionChanged(false)`. Local session always ends.
6. **Offline honesty** — with the demo backend down, authenticate fails
   honestly and status reports unauthenticated; nothing is fabricated.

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
4. Place an `AMusterBoxAuthDemoActor` in a level and press Play.

## Blueprint equivalent

Use the **Async Authenticate** / **Async Refresh Session** / **Async Logout**
Blueprint nodes (Success/Failure pins) or bind the subsystem's `Assignable`
delegates. See `docs/unreal/AUTHENTICATION.md` and `docs/unreal/BLUEPRINT_GUIDE.md`.
