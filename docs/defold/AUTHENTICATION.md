# MusterBox Defold — Authentication

Authentication is delegated verbatim to the certified SDK. The adapter only
relays the `identifier`/`password` pair as JSON; session state, tokens, refresh
scheduling, and logout all live in the SDK runtime.

## Authenticate

```lua
local musterbox = require("musterbox")

function init(self)
    musterbox.create({ schema_version = 1, game = { game_id = "your-game-id" } })
    musterbox.start()

    local session_id, err = musterbox.authenticate("player-1", "password")
    if session_id then
        print("session: " .. session_id)
    else
        print("auth rejected: " .. tostring(err))
    end
end
```

- Returns the **session id** (string) on success, or **nil + err**.
- `authenticate_or_throw(identifier, password)` raises on failure.

## Async outcomes via the registry

The SDK surfaces auth outcomes through the event queue. Register before
calling `authenticate`:

```lua
musterbox.on("authenticated", function(ev)
    print("authenticated:", tostring(ev.payload.session_id))
end)
musterbox.on("auth-failed", function(ev)
    print("auth failed:", tostring(ev.payload.error))
end)
```

- **Native:** these events drain from the SDK event queue automatically
  (extension `Update` hook).
- **HTML5:** `authenticate` is async; `poll_and_dispatch()` in your `update()`
  drains both the SDK event queue and the web async outbox, resolving the
  result into the same `authenticated` / `auth-failed` events.

## Session status

```lua
local status, err = musterbox.get_session_status()
-- native: { authenticated = bool, has_valid_token = bool, game_id = string,
--          session_id = string }
-- html5:  { authenticated = bool, game_id = string, session_id = string }
--         (has_valid_token is native-only)
```

## Refresh

```lua
local refreshed, err = musterbox.refresh_session()
if refreshed and refreshed.refreshed then
    print("session refreshed")
end
```

The adapter relays the request; the SDK decides whether refresh is due. On
HTML5 `refresh_session` is async — returns `nil` immediately and resolves via
the `refreshed` event:

## Logout

```lua
local ok, err = musterbox.logout()
if ok then
    print("logged out")
end
```

## Notes

- Never store passwords in game code; feed them from your own secure input path
  (see `docs/security/CREDENTIAL_SECURITY.md`).
- The web facade (ADR-085/086) authenticates through the same certified runtime
  over the network; the adapter does not add networking of its own.

See `docs/defold/EVENTS.md` for the event contract.
