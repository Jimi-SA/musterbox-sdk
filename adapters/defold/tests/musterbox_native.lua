-- stub_native.lua — test double for the Defold native C module
-- `musterbox_native` (src/musterbox_defold.cpp).
--
-- Mirrors the exact Lua-visible contract of the bridge:
--   * create/auth/json-buffer calls return (ok, result, err)
--   * void calls return (ok, err)
--   * version calls return single values
-- Behaviors are scriptable so tests can drive success and failure paths.

local json = require("json")

local M = {}
M.calls = {}
M.fail = {}          -- fn_name -> error string ("" forces failure with default msg)
M.session_id = "sess-0001"
M.event_id = "evt-0001"
M.events_queue = {}  -- array of event tables returned by poll_events
M.status = { lifecycle = "started", authenticated = true }
M.diagnostics = { version = "1.0.0" }
M.abi = 0x010200      -- ABI 1.2.0
M.sdk_ver = "1.0.0"
M.protocol_ver = "1.0"

local function record(name, ...)
    M.calls[#M.calls + 1] = { name = name, args = { ... } }
end

local function ok2()
    return true, nil
end

local function fail2(name)
    if M.fail[name] then
        return false, M.fail[name]
    end
    return true, nil
end

local function fail3(name)
    if M.fail[name] then
        return false, nil, M.fail[name]
    end
    return true, nil, nil
end

local function buffer(v)
    return true, json.encode(v), nil
end

function M.create(config)
    record("create", config)
    return fail3("create")
end

function M.start()
    record("start")
    return fail2("start")
end

function M.shutdown(mode)
    record("shutdown", mode)
    return fail2("shutdown")
end

function M.destroy()
    record("destroy")
end

function M.authenticate(auth_json)
    record("authenticate", auth_json)
    if M.fail["authenticate"] then
        return false, nil, M.fail["authenticate"]
    end
    return true, M.session_id, nil
end

function M.logout()
    record("logout")
    return fail2("logout")
end

function M.refresh_session()
    record("refresh_session")
    if M.fail["refresh_session"] then
        return false, nil, M.fail["refresh_session"]
    end
    return true, json.encode({ refreshed = true }), nil
end

function M.get_session_status()
    record("get_session_status")
    if M.fail["get_session_status"] then
        return false, nil, M.fail["get_session_status"]
    end
    return true, json.encode({ authenticated = true, has_valid_token = true,
                               game_id = "game-1", session_id = M.session_id }), nil
end

function M.submit_event(kind, payload)
    record("submit_event", kind, payload)
    if M.fail["submit_event"] then
        return false, nil, M.fail["submit_event"]
    end
    return true, M.event_id, nil
end

function M.poll_events(max_events)
    record("poll_events", max_events)
    if M.fail["poll_events"] then
        return false, nil, M.fail["poll_events"]
    end
    local n = max_events or 64
    local taken = {}
    for i = 1, math.min(n, #M.events_queue) do
        taken[i] = M.events_queue[i]
    end
    for i = 1, #taken do
        table.remove(M.events_queue, 1)
    end
    return true, json.encode(taken), nil
end

function M.tick(max_commands, max_timers, max_elapsed_ms)
    record("tick", max_commands, max_timers, max_elapsed_ms)
    if M.fail["tick"] then
        return false, nil, M.fail["tick"]
    end
    return true, json.encode({ commands = 0, timers = 0 }), nil
end

function M.purchase_request(req_json)
    record("purchase_request", req_json)
    if M.fail["purchase_request"] then
        return false, nil, M.fail["purchase_request"]
    end
    return true, json.encode({ ready = true, session = {
        session_id = "sess-pin-0001", session_token = "tok",
        expires_in_ms = 60000, env_level = "low" } }), nil
end

function M.purchase_verify(req_json)
    record("purchase_verify", req_json)
    if M.fail["purchase_verify"] then
        return false, nil, M.fail["purchase_verify"]
    end
    return true, json.encode({ valid = true, payload = {} }), nil
end

function M.purchase_report(req_json)
    record("purchase_report", req_json)
    if M.fail["purchase_report"] then
        return false, nil, M.fail["purchase_report"]
    end
    return true, json.encode({ reported = true }), nil
end

function M.get_status()
    record("get_status")
    if M.fail["get_status"] then
        return false, nil, M.fail["get_status"]
    end
    return true, json.encode(M.status), nil
end

function M.get_diagnostics()
    record("get_diagnostics")
    if M.fail["get_diagnostics"] then
        return false, nil, M.fail["get_diagnostics"]
    end
    return true, json.encode(M.diagnostics), nil
end

function M.check_environment_integrity()
    record("check_environment_integrity")
    if M.fail["check_environment_integrity"] then
        return false, nil, M.fail["check_environment_integrity"]
    end
    return true, json.encode({ valid = true, checks = 4 }), nil
end

-- abi_version is a side-effect-free getter in the C++ extension; it does not
-- record a call (the adapter queries it during create for ABI checks).
function M.abi_version()
    return M.abi
end

function M.sdk_version()
    record("sdk_version")
    return M.sdk_ver
end

function M.protocol_version()
    record("protocol_version")
    return M.protocol_ver
end

return M
