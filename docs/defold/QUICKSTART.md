# MusterBox Defold — Quick Start

Five minutes from empty project to a running SDK lifecycle.

## 1. Install

Follow `docs/defold/INSTALL.md`: copy `adapters/defold/` into the project,
copy `lua/musterbox.lua` to `main/`, and attach a script to a game object.

## 2. Bootstrap (game script `init`)

```lua
local musterbox = require("musterbox")

function init(self)
    local ok, err = musterbox.create({
        schema_version = 1,
        game = { game_id = "your-game-id" },
    })
    if not ok then
        print("create failed: " .. tostring(err))
        return
    end

    musterbox.on("sdk-started", function(ev)
        print("sdk started")
    end)

    if not musterbox.start() then
        print("start failed")
        return
    end
end
```

## 3. Authenticate

```lua
local session_id, err = musterbox.authenticate("player-1", "password")
if session_id then
    print("session: " .. session_id)
else
    print("auth rejected: " .. tostring(err))   -- offline: expect this
end
```

## 4. Submit an event and receive SDK events

```lua
musterbox.submit_event("player-level-up", { level = 7 })

musterbox.on("player-level-up", function(ev)
    print(ev.type, ev.timestamp_ms, ev.payload and ev.payload.level)
end)
```

Events arrive via the per-frame drain. Native builds drain automatically in the
extension `Update` hook; on HTML5 call it yourself in `update(self, dt)`:

```lua
function update(self, dt)
    musterbox.poll_and_dispatch()
end
```

## 5. Shut down

```lua
function final(self)
    musterbox.logout()
    musterbox.shutdown(0)   -- 0 = Graceful, 1 = Immediate
    musterbox.destroy()
end
```

## Error conventions

- Plain calls return **the result** (`session_id`, decoded table) or **nil +
  err**.
- `create_or_throw`, `authenticate_or_throw`, `submit_event_or_throw` raise on
  failure.

See `docs/defold/API_REFERENCE.md` for the complete surface and
`examples/defold-basic/` for a full lifecycle sample.
