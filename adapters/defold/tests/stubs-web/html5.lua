-- stub_html5.lua — test double for Defold's `html5` module (HTML5 builds).
--
-- Requires "html5" must resolve to a table with a `run` function. This stub
-- parses the single JS expression strings produced by lua/musterbox.lua and
-- routes them to a Lua fake of the js/musterbox_web.js plugin, returning the
-- serialized result the way html5.run would. Test-only.

local json = require("json")

-- Fake MusterBoxWebPlugin (see adapters/defold/js/musterbox_web.js).
local Plugin = {
    outbox = {},
    create_pending = true,
    auth_session = "web-sess-0001",
}

local function push(op, err, value)
    Plugin.outbox[#Plugin.outbox + 1] = json.encode({
        op = op,
        ok = not err,
        value = err and nil or (value == nil and nil or json.encode(value)),
        error = err or nil,
    })
end

local function jsonstr(v)
    return json.encode(v)
end

-- Ops with the same names as the certified JS facade (ADR-085/086). The real
-- plugin exposes no checkEnvironmentIntegrity (the facade has none), so this
-- fake intentionally omits it too.
local SyncOps = {}
SyncOps.available = function() return "1" end
SyncOps.start = function() return jsonstr({}) end
-- The certified facade returns { accepted = true }; there is no event id on
-- the HTML5 runtime (musterbox-wasm runtime.rs submit_event).
SyncOps.submit_event = function(kind, payload) return jsonstr({ accepted = true }) end
SyncOps.poll_events = function(max_events)
    local q = Plugin.events or {}
    local n = max_events or 64
    local taken = {}
    for i = 1, math.min(n, #q) do
        taken[i] = q[i]
    end
    for i = 1, #taken do
        table.remove(q, 1)
    end
    Plugin.events = q
    return jsonstr(taken)
end
-- Real wasm get_status shape (runtime.rs get_status): version, authenticated,
-- session. No abi_version/sdk_version/protocol_version fields.
SyncOps.get_status = function()
    return jsonstr({
        initialized = true,
        state = "started",
        started = true,
        healthStatus = "healthy",
        environment = "production",
        authenticated = true,
        session = { sessionId = Plugin.auth_session, gameId = "game-1" },
        uptimeMs = 42,
        version = "1.0.0",
        credentialStore = "memory",
    })
end
SyncOps.get_diagnostics = function() return jsonstr({ version = "1.0.0" }) end
SyncOps.shutdown = function() return "" end

local AsyncOps = {}
AsyncOps.create = function(config)
    push("create", nil, { status = "ok" })
end
AsyncOps.authenticate = function(identifier, password)
    push("authenticate", nil, { session_id = Plugin.auth_session })
end
AsyncOps.refresh = function()
    push("refresh", nil, { refreshed = true })
end
AsyncOps.logout = function()
    push("logout", nil, { logged_out = true })
end
AsyncOps.flush = function()
    push("flush", nil, nil)
end

-- Split `(...)` args respecting single-quoted strings and backslash escapes.
local function split_args(args_str)
    local args = {}
    local buf = ""
    local in_str = false
    local depth = 0
    local i = 1
    while i <= #args_str do
        local ch = args_str:sub(i, i)
        if in_str then
            if ch == "\\" then
                local nx = args_str:sub(i + 1, i + 1)
                buf = buf .. (nx == "n" and "\n" or nx)
                i = i + 2
            elseif ch == "'" then
                in_str = false
                i = i + 1
            else
                buf = buf .. ch
                i = i + 1
            end
        elseif ch == "'" then
            in_str = true
            i = i + 1
        elseif ch == "(" then
            depth = depth + 1
            i = i + 1
        elseif ch == ")" then
            depth = depth - 1
            i = i + 1
            if depth == 0 and #buf > 0 then
                args[#args + 1] = buf
                buf = ""
            end
        elseif ch == "," and depth == 1 then
            args[#args + 1] = buf
            buf = ""
            i = i + 1
        else
            buf = buf .. ch
            i = i + 1
        end
    end
    return args
end

-- html5.run: `code` is a JS expression like
--   MusterBoxWebPlugin.submit_event('kind','{"a":1}')
-- Returns the value serialized as a string (html5.run contract).
local html5 = {}

function html5.run(code)
    local fn, args_str = code:match("MusterBoxWebPlugin%.([%w_]+)%((.*)%)$")
    if not fn then
        return "null"
    end
    local args = split_args(args_str)
    if SyncOps[fn] then
        local ok, res = pcall(SyncOps[fn], unpack(args))
        if ok then
            return res or ""
        end
        return "null"
    end
    if AsyncOps[fn] then
        pcall(AsyncOps[fn], unpack(args))
        return ""
    end
    if fn == "poll_result" then
        if #Plugin.outbox == 0 then
            return "null"
        end
        return table.remove(Plugin.outbox, 1)
    end
    return "null"
end

-- Test helpers (not part of the html5 contract).
html5._plugin = Plugin
html5._push = push

return html5
