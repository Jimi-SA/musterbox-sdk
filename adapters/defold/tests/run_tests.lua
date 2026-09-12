-- run_tests.lua — Lua-layer test harness for the MusterBox Defold adapter.
--
-- Validates lua/musterbox.lua against stub backends:
--   * native run  (default): tests/stubs on package.path WITHOUT html5 → the
--     C ABI relay path (stub musters the `musterbox_native` contract).
--   * web run  (--web): adds tests/stubs-web/ so `html5` resolves → the
--     js/musterbox_web.js bridge path (stub html5.run + fake plugin).
--
-- Covers: lifecycle state machine, event ordering/dedupe/off, scheduler
-- (interval, frame budget, pause, stats), web outbox draining + guards, and
-- the full `*_or_throw` surface. Both backends share the same module.
--
-- Usage:
--   luajit tests/run_tests.lua            # native backend
--   luajit tests/run_tests.lua --web      # html5 backend
-- Exit code 0 on success, 1 on any failure.

local web_mode = arg and arg[1] == "--web" or false

local tests_dir = (arg and arg[0] and arg[0]:match("^(.*)/") or ".") .. "/"
local lua_dir = tests_dir .. "../lua/?.lua"

package.path = lua_dir .. ";" .. tests_dir .. "?.lua" .. ";" .. package.path
if web_mode then
    package.path = tests_dir .. "stubs-web/?.lua;" .. package.path
end

local musterbox = require("musterbox")

-- ── tiny assert framework ─────────────────────────────────────────────────

local passed, failed = 0, 0
local current = ""

local function test(name, fn)
    current = name
    local ok, err = pcall(fn)
    if ok then
        passed = passed + 1
        print("  PASS  " .. name)
    else
        failed = failed + 1
        print("  FAIL  " .. name .. "\n        " .. tostring(err))
    end
end

local function eq(a, b, what)
    if a ~= b then
        error((what or "value") .. ": expected " .. tostring(b) .. ", got "
              .. tostring(a), 2)
    end
end

local function deep_eq(a, b, what)
    if type(a) ~= type(b) then
        error((what or "value") .. ": type mismatch " .. type(a) .. " vs "
              .. type(b), 2)
    end
    if type(a) == "table" then
        local ka, kb = {}, {}
        for k in pairs(a) do ka[#ka + 1] = k end
        for k in pairs(b) do kb[#kb + 1] = k end
        eq(#ka, #kb, (what or "value") .. " key count")
        for k, v in pairs(a) do
            if b[k] == nil then
                error((what or "value") .. ": missing key " .. tostring(k), 2)
            end
            deep_eq(v, b[k], (what or "value") .. "." .. tostring(k))
        end
    else
        eq(a, b, what)
    end
end

local function throws(fn)
    local ok, err = pcall(fn)
    if ok then
        error("expected an error, got none", 2)
    end
    -- error(msg, 2) prefixes the message with the call-site location.
    return (tostring(err):gsub("^[^:]*:%d+: ", ""))
end

-- Reset the module state between test groups (reload with fresh require).
local function reload()
    package.loaded["musterbox"] = nil
    package.loaded["json"] = nil
    package.loaded["musterbox_native"] = nil
    package.loaded["html5"] = nil
    musterbox = require("musterbox")
end

-- Certified config shape used by the tests (schema_version 1 + game.game_id).
local function cfg(game_id)
    return { schema_version = 1, game = { game_id = game_id } }
end

print(web_mode and "=== Defold adapter tests: HTML5 backend ===" or
      "=== Defold adapter tests: native backend ===")

-- ── backend selection ─────────────────────────────────────────────────────

test("backend: module loads and exposes the full API", function()
    for _, fn in ipairs({ "create", "start", "shutdown", "destroy",
                          "authenticate", "logout", "refresh_session",
                          "get_session_status", "submit_event", "on", "off",
                          "poll_and_dispatch", "_drain", "_dispatch_event",
                          "purchase_request", "purchase_verify",
                          "purchase_report", "get_status", "get_diagnostics",
                          "check_environment_integrity", "tick", "abi_version",
                          "sdk_version", "protocol_version",
                          "get_lifecycle", "set_poll_interval_ms",
                          "set_max_events_per_frame", "set_scheduler_paused",
                          "_set_scheduler_paused", "get_scheduler_stats",
                          "check_abi_compatibility", "validate_config",
                          "_poll_web_outbox", "on_error", "off_error",
                          "get_error_count", "_log",
                          "create_or_throw", "start_or_throw",
                          "shutdown_or_throw", "authenticate_or_throw",
                          "logout_or_throw", "submit_event_or_throw",
                          "refresh_session_or_throw",
                          "get_session_status_or_throw", "get_status_or_throw",
                          "get_diagnostics_or_throw",
                          "check_environment_integrity_or_throw",
                          "tick_or_throw", "purchase_request_or_throw",
                          "purchase_verify_or_throw",
                          "purchase_report_or_throw",
                          "on_app_event", "off_app_event",
                          "get_app_event_count", "reset",
                          "defer", "cancel_deferred", "get_pending_deferred",
                          "set_adaptive_polling", "set_idle_backoff",
                          "set_priority_tags", "set_event_coalescing",
                          "set_callback_timing", "adapter_version",
                          "get_snapshot", "_set_timebase",
                          "_notify_lifecycle", "_on_focus_lost",
                          "_on_focus_gained" }) do
        eq(type(musterbox[fn]), "function", "API function " .. fn)
    end
end)

if not web_mode then

-- ── lifecycle ─────────────────────────────────────────────────────────────

test("create: accepts a table config and encodes it to JSON", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    local ok, err = musterbox.create({
        schema_version = 1,
        game = { game_id = "g1", display_name = "Test Game" },
    })
    eq(ok, true, "create ok")
    eq(err, nil, "create err")
    local call = native.calls[1]
    eq(call.name, "create", "create recorded")
    local decoded = require("json").decode(call.args[1])
    eq(decoded.schema_version, 1, "config.schema_version")
    eq(decoded.game.game_id, "g1", "config.game.game_id")
    eq(decoded.game.display_name, "Test Game", "config.game.display_name")
end)

test("create: accepts a certified JSON string config and canonicalizes it", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    local ok, err = musterbox.create('{"schema_version":1,"game":{"game_id":"g1"}}')
    eq(ok, true, "json create ok")
    eq(err, nil, "json create err")
    local decoded = require("json").decode(native.calls[1].args[1])
    eq(decoded.schema_version, 1, "json config.schema_version")
    eq(decoded.game.game_id, "g1", "json config.game.game_id")
end)

test("create: rejects the legacy top-level game_id layout (DX)", function()
    reload()
    local ok, err = musterbox.create({ game_id = "g1" })
    eq(ok, false, "legacy layout rejected")
    eq(err, "musterbox.create: top-level 'game_id' is not accepted; use the "
         .. "certified shape { schema_version = 1, game = { game_id = <id> } }",
       "legacy layout error")
    eq(musterbox.get_lifecycle(), "none", "state stays none")
    local ok2 = musterbox.create('{"game_id":"g1"}')
    eq(ok2, false, "legacy JSON layout rejected")
end)

test("create: rejects malformed certified configs with actionable errors (DX)", function()
    local cases = {
        { {}, "config.game is required; use the certified shape "
              .. "{ schema_version = 1, game = { game_id = <id> } }" },
        { { schema_version = 2, game = { game_id = "g1" } },
          "config.schema_version must be 1 (found 2)" },
        { { schema_version = 1, game = {} },
          "config.game.game_id is required and must be a non-empty string" },
        { { schema_version = 1, game = { game_id = "" } },
          "config.game.game_id is required and must be a non-empty string" },
        { { game = { game_id = "g1" } },
          "config.schema_version is required (must be 1)" },
        { "not json", "config JSON is not a valid object" },
    }
    for _, c in ipairs(cases) do
        local ok, err = musterbox.create(c[1])
        eq(ok, false, "rejected: " .. tostring(c[1]))
        eq(err, "musterbox.create: " .. c[2], "rejection error message")
    end
end)

test("create: surfaces SDK errors as (false, err)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.fail.create = "config rejected"
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, false, "create failed ok")
    eq(err, "config rejected", "create failed err")
    eq(musterbox.get_lifecycle(), "none", "state stays none on failure")
end)

test("start / shutdown / destroy: void calls return ok", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    musterbox.create(cfg("g1"))
    local ok_start, err_start = musterbox.start()
    eq(ok_start, true, "start ok")
    eq(err_start, nil, "start err")
    local ok_shut, err_shut = musterbox.shutdown(1)
    eq(ok_shut, true, "shutdown ok")
    eq(err_shut, nil, "shutdown err")
    eq(native.calls[3].args[1], 1, "shutdown mode passed through")
    musterbox.destroy()
    eq(native.calls[4].name, "destroy", "destroy recorded")
end)

test("start: surfaces SDK errors", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.fail.start = "not started"
    musterbox.create(cfg("g1"))
    local ok, err = musterbox.start()
    eq(ok, false, "start failed")
    eq(err, "not started", "start error message")
    eq(musterbox.get_lifecycle(), "created", "state stays created on failure")
end)

test("create_or_throw: raises on failure, passes on success", function()
    reload()
    musterbox.create_or_throw(cfg("g1"))
    reload()
    local native = require("musterbox_native")
    native.fail.create = "nope"
    local msg = throws(function() musterbox.create_or_throw(cfg("g1")) end)
    eq(msg, "nope", "create_or_throw error")
end)

test("lifecycle: state machine transitions", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    eq(musterbox.get_lifecycle(), "none", "initial state")
    musterbox.create(cfg("g1"))
    eq(musterbox.get_lifecycle(), "created", "after create")
    musterbox.start()
    eq(musterbox.get_lifecycle(), "started", "after start")
    musterbox.shutdown()
    eq(musterbox.get_lifecycle(), "stopped", "after shutdown")
    musterbox.destroy()
    eq(musterbox.get_lifecycle(), "destroyed", "after destroy")
end)

test("lifecycle: duplicate create is rejected", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, false, "duplicate create rejected")
    eq(err, "musterbox.create: already created (state created)", "dup create err")
end)

test("lifecycle: operations before create are rejected", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    local ok, err = musterbox.start()
    eq(ok, false, "start before create")
    eq(err, "musterbox.start: runtime not created (call musterbox.create first)",
       "start err")
    local okd, _ = musterbox.destroy()
    eq(okd, false, "destroy before create")
    local oks, _ = musterbox.shutdown()
    eq(oks, false, "shutdown before create")
    local okp, errp = musterbox.submit_event("k", {})
    eq(okp, nil, "submit before create")
    eq(errp, "musterbox.submit_event: runtime not created "
             .. "(call musterbox.create first)", "submit err")
    local oka, _ = musterbox.authenticate("u", "p")
    eq(oka, nil, "authenticate before create")
end)

test("lifecycle: double start / shutdown after stop / double destroy", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.start()
    local ok2, err2 = musterbox.start()
    eq(ok2, false, "double start")
    eq(err2, "musterbox.start: already started", "double start err")
    musterbox.shutdown()
    local oks2, errs2 = musterbox.shutdown()
    eq(oks2, false, "shutdown after stop")
    eq(errs2, "musterbox.shutdown: already stopped", "shutdown after stop err")
    musterbox.destroy()
    local okd, errd = musterbox.destroy()
    eq(okd, false, "double destroy")
    eq(errd, "musterbox.destroy: already destroyed", "double destroy err")
    local oks3, _ = musterbox.start()
    eq(oks3, false, "start after destroy")
end)

-- ── authentication ─────────────────────────────────────────────────────────

test("authenticate: returns session_id and forwards identifier/password", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    musterbox.create(cfg("g1"))
    local sid, err = musterbox.authenticate("player-1", "hunter2")
    eq(sid, "sess-0001", "session_id")
    eq(err, nil, "auth err")
    local decoded = require("json").decode(native.calls[2].args[1])
    eq(decoded.identifier, "player-1", "auth identifier")
    eq(decoded.password, "hunter2", "auth password")
end)

test("authenticate: surfaces failures as (nil, err)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.authenticate = "invalid credentials"
    local sid, err = musterbox.authenticate("player-1", "wrong")
    eq(sid, nil, "auth nil on failure")
    eq(err, "invalid credentials", "auth error message")
end)

test("authenticate_or_throw: raises on failure", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.authenticate = "rejected"
    local msg = throws(function() musterbox.authenticate_or_throw("u", "p") end)
    eq(msg, "rejected", "authenticate_or_throw error")
end)

test("refresh_session / get_session_status: decode to tables", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local refreshed = musterbox.refresh_session()
    eq(refreshed.refreshed, true, "refresh.refreshed")
    local status = musterbox.get_session_status()
    eq(status.authenticated, true, "session status authenticated")
    eq(status.session_id, "sess-0001", "session status id")
end)

test("logout: void call", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local ok, err = musterbox.logout()
    eq(ok, true, "logout ok")
    eq(err, nil, "logout err")
end)

-- ── events ─────────────────────────────────────────────────────────────────

test("on/off + poll_and_dispatch: callbacks receive verbatim events", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = {
        { type = "sdk-started", timestamp_ms = 1000, payload = { build = "1.0.0" } },
        { type = "player-level-up", timestamp_ms = 2000, payload = { level = 7 } },
    }
    local seen = {}
    musterbox.on("sdk-started", function(ev) seen[#seen + 1] = ev end)
    musterbox.on("player-level-up", function(ev) seen[#seen + 1] = ev end)
    musterbox.poll_and_dispatch()
    eq(#seen, 2, "two events dispatched")
    deep_eq(seen[1], { type = "sdk-started", timestamp_ms = 1000,
                       payload = { build = "1.0.0" } }, "event 1 verbatim")
    deep_eq(seen[2], { type = "player-level-up", timestamp_ms = 2000,
                       payload = { level = 7 } }, "event 2 verbatim")
end)

test("poll_and_dispatch: native external-tagged events are flattened (FFI shape)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    -- Real musterbox_poll_events output: serde external-tagged SdkEvent array.
    native.events_queue = {
        { Lifecycle = { state = "started", message = "ok", timestamp_ms = 123 } },
        { Session = { kind = "authenticated", message = "hi", timestamp_ms = 456 } },
        { Pipeline = { kind = "flush", events_processed = 5, errors = {},
                       timestamp_ms = 789 } },
        { Protocol = { op = "hello", v = 1 } },
    }
    local seen = {}
    musterbox.on("Lifecycle", function(ev) seen[#seen + 1] = ev end)
    musterbox.on("Session", function(ev) seen[#seen + 1] = ev end)
    musterbox.on("Pipeline", function(ev) seen[#seen + 1] = ev end)
    musterbox.on("Protocol", function(ev) seen[#seen + 1] = ev end)
    musterbox.poll_and_dispatch()
    eq(#seen, 4, "four tagged events dispatched")
    deep_eq(seen[1], { type = "Lifecycle", timestamp_ms = 123,
                       payload = { state = "started", message = "ok" } },
            "Lifecycle flattened")
    deep_eq(seen[2], { type = "Session", timestamp_ms = 456,
                       payload = { kind = "authenticated", message = "hi" } },
            "Session flattened")
    deep_eq(seen[3], { type = "Pipeline", timestamp_ms = 789,
                       payload = { kind = "flush", events_processed = 5,
                                   errors = {} } }, "Pipeline flattened")
    deep_eq(seen[4], { type = "Protocol", timestamp_ms = 0,
                       payload = { op = "hello", v = 1 } },
            "Protocol flattened with default timestamp")
end)

test("poll_and_dispatch: priority + coalescing still honor flattened tags", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = {
        { Lifecycle = { state = "event", message = "x", timestamp_ms = 1 } },
        { Lifecycle = { state = "event", message = "y", timestamp_ms = 2 } },
    }
    local seen = {}
    musterbox.on("Lifecycle", function(ev) seen[#seen + 1] = ev.payload.message end)
    musterbox.set_priority_tags({ "Lifecycle" })
    musterbox.poll_and_dispatch()
    deep_eq(seen, { "x", "y" }, "priority dispatch of flattened events")
end)

test("on/off: off() stops dispatch for that tag only", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = {
        { type = "tag-a", timestamp_ms = 1, payload = {} },
        { type = "tag-b", timestamp_ms = 2, payload = {} },
    }
    local seen = {}
    local cb_a = function(ev) seen[#seen + 1] = ev.type end
    local cb_b = function(ev) seen[#seen + 1] = ev.type end
    musterbox.on("tag-a", cb_a)
    musterbox.on("tag-b", cb_b)
    musterbox.off("tag-a", cb_a)
    musterbox.poll_and_dispatch()
    deep_eq(seen, { "tag-b" }, "only tag-b dispatched")
end)

test("on: rejects non-string tag / non-function callback", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    local ok, err = musterbox.on(123, function() end)
    eq(ok, nil, "bad tag ok")
    eq(err, "on(tag, callback): invalid arguments", "bad tag err")
    local ok2, err2 = musterbox.on("tag", "notafunction")
    eq(ok2, nil, "bad callback ok")
    eq(err2, "on(tag, callback): invalid arguments", "bad callback err")
end)

test("events: a throwing callback does not propagate", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = { { type = "boom", timestamp_ms = 1, payload = {} } }
    local ok_throw, result = pcall(function()
        musterbox.on("boom", function() error("cb exploded") end)
        musterbox.poll_and_dispatch()
        return true
    end)
    eq(ok_throw, true, "poll_and_dispatch did not throw")
    eq(result, true, "poll_and_dispatch returned")
end)

test("events: poll_events failure is swallowed silently", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.poll_events = "queue down"
    local ok, result = pcall(function()
        musterbox.poll_and_dispatch()
        return true
    end)
    eq(ok, true, "no throw on poll failure")
    eq(result, true, "returns")
end)

test("events: callbacks for one tag fire in registration order", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = {
        { type = "player-level-up", timestamp_ms = 1, payload = {} },
    }
    local order = {}
    musterbox.on("player-level-up", function() order[#order + 1] = "first" end)
    musterbox.on("player-level-up", function() order[#order + 1] = "second" end)
    musterbox.on("player-level-up", function() order[#order + 1] = "third" end)
    musterbox.poll_and_dispatch()
    deep_eq(order, { "first", "second", "third" }, "registration order")
end)

test("events: registering the same callback twice fires once", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = { { type = "t", timestamp_ms = 1, payload = {} } }
    local seen = {}
    local cb = function() seen[#seen + 1] = true end
    musterbox.on("t", cb)
    musterbox.on("t", cb)
    musterbox.poll_and_dispatch()
    eq(#seen, 1, "dedupe single fire")
end)

test("events: off() removes a middle callback preserving order", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = { { type = "t", timestamp_ms = 1, payload = {} } }
    local order = {}
    local cb1 = function() order[#order + 1] = "a" end
    local cb2 = function() order[#order + 1] = "b" end
    local cb3 = function() order[#order + 1] = "c" end
    musterbox.on("t", cb1)
    musterbox.on("t", cb2)
    musterbox.on("t", cb3)
    musterbox.off("t", cb2)
    musterbox.poll_and_dispatch()
    deep_eq(order, { "a", "c" }, "off middle callback")
end)

test("submit_event: returns event_id; table payload encoded", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    musterbox.create(cfg("g1"))
    local eid, err = musterbox.submit_event("player-level-up", { level = 5 })
    eq(eid, "evt-0001", "event id")
    eq(err, nil, "submit err")
    eq(native.calls[2].args[1], "player-level-up", "event kind")
    local payload = require("json").decode(native.calls[2].args[2])
    eq(payload.level, 5, "event payload")
end)

test("submit_event: failure -> (nil, err); or_throw raises", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.submit_event = "event rejected"
    local eid, err = musterbox.submit_event("k", "p")
    eq(eid, nil, "submit nil on failure")
    eq(err, "event rejected", "submit error message")
    local msg = throws(function() musterbox.submit_event_or_throw("k", "p") end)
    eq(msg, "event rejected", "submit_event_or_throw error")
end)

test("_drain is wired to poll_and_dispatch (native Update hook contract)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    eq(musterbox._drain, musterbox.poll_and_dispatch, "_drain alias")
end)

-- ── scheduler ──────────────────────────────────────────────────────────────

test("scheduler: max_events_per_frame caps dispatch (lossless)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_max_events_per_frame(2)
    native.events_queue = {
        { type = "e1", timestamp_ms = 1, payload = {} },
        { type = "e2", timestamp_ms = 2, payload = {} },
        { type = "e3", timestamp_ms = 3, payload = {} },
        { type = "e4", timestamp_ms = 4, payload = {} },
        { type = "e5", timestamp_ms = 5, payload = {} },
    }
    local seen = {}
    for _, t in ipairs({ "e1", "e2", "e3", "e4", "e5" }) do
        musterbox.on(t, function(ev) seen[#seen + 1] = ev.type end)
    end
    local n1 = musterbox.poll_and_dispatch()
    eq(n1, 2, "first frame dispatches 2")
    local n2 = musterbox.poll_and_dispatch()
    eq(n2, 2, "second frame dispatches 2")
    local n3 = musterbox.poll_and_dispatch()
    eq(n3, 1, "third frame dispatches 1")
    deep_eq(seen, { "e1", "e2", "e3", "e4", "e5" }, "all events lossless")
end)

test("scheduler: poll interval throttles via the Update hook (_drain)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_poll_interval_ms(100)
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    local seen = {}
    musterbox.on("a", function(ev) seen[#seen + 1] = ev.type end)
    local n1 = musterbox._drain(1000)
    eq(n1, 1, "first drain dispatches")
    local n2 = musterbox._drain(1050)
    eq(n2, 0, "within interval throttled")
    eq(#seen, 1, "single dispatch")
    local n3 = musterbox._drain(1200)
    eq(n3, 0, "third drain no events")
    eq(musterbox.get_scheduler_stats().last_poll_delta_ms, 200,
       "poll delta recorded")
end)

test("scheduler: pause suspends draining without losing events", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_scheduler_paused(true)
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    local seen = {}
    musterbox.on("a", function(ev) seen[#seen + 1] = ev.type end)
    local n = musterbox.poll_and_dispatch()
    eq(n, 0, "paused returns 0")
    eq(#seen, 0, "no dispatch while paused")
    eq(musterbox.get_scheduler_stats().paused, true, "stats reflect pause")
    musterbox._set_scheduler_paused(false)
    local n2 = musterbox.poll_and_dispatch()
    eq(n2, 1, "drained after resume")
    eq(#seen, 1, "event delivered after resume")
end)

test("scheduler: set_poll_interval_ms / set_max_events_per_frame validate", function()
    reload()
    local ok, err = musterbox.set_poll_interval_ms(-1)
    eq(ok, false, "negative interval rejected")
    eq(err, "set_poll_interval_ms(ms): ms must be a number >= 0", "interval err")
    eq(musterbox.set_poll_interval_ms(50), true, "interval accepted")
    local ok2, err2 = musterbox.set_max_events_per_frame(0)
    eq(ok2, false, "zero budget rejected")
    eq(err2, "set_max_events_per_frame(n): n must be a number >= 1", "budget err")
    eq(musterbox.set_max_events_per_frame(16), true, "budget accepted")
end)

test("scheduler: stats track polls, dispatched, and callback errors", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = {
        { type = "ok", timestamp_ms = 1, payload = {} },
        { type = "boom", timestamp_ms = 2, payload = {} },
    }
    musterbox.on("ok", function() end)
    musterbox.on("boom", function() error("explode") end)
    musterbox.poll_and_dispatch()
    local stats = musterbox.get_scheduler_stats()
    eq(stats.polls, 1, "one poll")
    eq(stats.dispatched, 2, "two dispatched")
    eq(stats.callback_errors, 1, "one callback error")
    eq(stats.poll_interval_ms, 0, "default interval")
    eq(stats.max_events_per_frame, 64, "default budget")
    eq(stats.paused, false, "not paused")
end)

-- ── native hook wiring & error observability ───────────────────────────────

test("F1: module is reachable as a global for the native lifecycle hooks", function()
    reload()
    eq(_G.musterbox, musterbox, "global assigned at require time")
    local bound = require("musterbox")
    eq(_G.musterbox, bound, "re-require keeps global in sync")
end)

test("on_error: fires for a throwing callback with context", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = { { type = "boom", timestamp_ms = 1, payload = {} } }
    local seen
    musterbox.on_error(function(msg, ctx) seen = { msg, ctx } end)
    musterbox.on("boom", function() error("cb exploded") end)
    musterbox.poll_and_dispatch()
    eq(type(seen), "table", "error handler fired")
    eq(seen[1]:match("cb exploded$") ~= nil, true, "error message contains cause")
    eq(seen[2].source, "callback", "error context source")
    eq(seen[2].event_type, "boom", "error context event type")
    eq(musterbox.get_error_count(), 1, "error count incremented")
end)

test("on_error/off_error: off removes the handler", function()
    reload()
    local hits = 0
    local h = function() hits = hits + 1 end
    musterbox.on_error(h)
    musterbox.off_error(h)
    eq(musterbox.on_error(42), nil, "on_error rejects non-function")
end)

test("on_error: a failing handler does not propagate", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.events_queue = { { type = "boom", timestamp_ms = 1, payload = {} } }
    musterbox.on_error(function() error("handler exploded") end)
    musterbox.on("boom", function() error("cb exploded") end)
    local ok, result = pcall(function()
        musterbox.poll_and_dispatch()
        return true
    end)
    eq(ok, true, "poll_and_dispatch does not throw")
    eq(result, true, "returns")
    eq(musterbox.get_error_count(), 1, "error still counted")
end)

-- ── stress / reliability (P7) ──────────────────────────────────────────────

test("stress: 1000 create/start/shutdown/destroy cycles", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    for i = 1, 1000 do
        reload()
        native = require("musterbox_native")
        local ok, err = musterbox.create(cfg("g" .. (i % 100)))
        if not ok then error("create failed at cycle " .. i .. ": " .. tostring(err)) end
        local ok2, err2 = musterbox.start()
        if not ok2 then error("start failed at cycle " .. i .. ": " .. tostring(err2)) end
        local ok3, err3 = musterbox.shutdown()
        if not ok3 then error("shutdown failed at cycle " .. i .. ": " .. tostring(err3)) end
        local ok4 = musterbox.destroy()
        if not ok4 then error("destroy failed at cycle " .. i) end
        eq(musterbox.get_lifecycle(), "destroyed", "cycle " .. i .. " state")
    end
end)

test("stress: 10000-event burst dispatches losslessly in frame budgets", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_max_events_per_frame(64)
    local q = {}
    for i = 1, 10000 do
        q[i] = { type = "burst", timestamp_ms = i, payload = { n = i } }
    end
    native.events_queue = q
    local seen = 0
    musterbox.on("burst", function() seen = seen + 1 end)
    local total = 0
    for _ = 1, 1000 do
        total = total + musterbox.poll_and_dispatch()
        if total >= 10000 then break end
    end
    eq(total, 10000, "all 10000 events dispatched")
    eq(seen, 10000, "callbacks fired 10000 times")
end)

test("stress: malformed configs and payloads never throw", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    local invalid_configs = {
        nil, 42, "[]", "null", '"str"', {},
        { schema_version = 1, game = { game_id = "x" }, game_id = "shadow" },
    }
    for _, c in ipairs(invalid_configs) do
        local ok, result = pcall(function()
            local ok2, _ = musterbox.create(c)
            return ok2
        end)
        eq(ok, true, "no throw for config " .. tostring(c))
        eq(result, false, "config rejected: " .. tostring(c))
    end
    local ok_extra = musterbox.create({
        schema_version = 1,
        game = { game_id = "x" },
        extra = { deep = true },
    })
    eq(ok_extra, true, "extra unknown fields are tolerated (serde ignores them)")
    local bad_payloads = { nil, 7, {}, { a = "x" }, "not-json", "\0\1\2" }
    for _, p in ipairs(bad_payloads) do
        local ok, _ = pcall(function()
            musterbox.submit_event("k", p)
            return true
        end)
        eq(ok, true, "no throw for payload " .. tostring(p))
    end
end)

-- ── resilience / recovery (27D) ────────────────────────────────────────────

test("resilience: reset storms never leak state or throw", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    for i = 1, 500 do
        local ok, err = musterbox.create(cfg("g" .. (i % 50)))
        if not ok then error("create failed at cycle " .. i) end
        musterbox.on("a", function() end)
        musterbox.on_app_event(function() end)
        musterbox.defer(function() end, 0)
        if i % 10 == 0 then
            musterbox.start()
        end
        eq(musterbox.reset(), true, "reset at cycle " .. i)
        eq(musterbox.get_lifecycle(), "none", "state none at cycle " .. i)
        eq(musterbox.get_pending_deferred(), 0, "no deferred at cycle " .. i)
        native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
        eq(musterbox.poll_and_dispatch(), 0, "cleared listeners at cycle " .. i)
    end
end)

test("resilience: defer flood drains losslessly within the frame budget", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_max_events_per_frame(64)
    local t = 0
    local restore = musterbox._set_timebase(function() return t end)
    local ran = 0
    for i = 1, 5000 do
        musterbox.defer(function() ran = ran + 1 end, 0)
    end
    eq(musterbox.get_pending_deferred(), 5000, "all 5000 queued")
    local polls = 0
    while musterbox.get_pending_deferred() > 0 and polls < 200 do
        musterbox.poll_and_dispatch()
        polls = polls + 1
    end
    musterbox._set_timebase(restore)
    eq(polls, 79, "ceil(5000/64) frames required")
    eq(ran, 5000, "all 5000 ran losslessly")
    eq(musterbox.get_pending_deferred(), 0, "queue empty")
end)

test("resilience: focus storms pause/resume without losing events", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local seen = {}
    musterbox.on_app_event(function(ev) seen[#seen + 1] = ev.type end)
    for i = 1, 200 do
        musterbox._on_focus_lost()
        musterbox._on_focus_gained()
    end
    eq(#seen, 400, "400 focus transitions observed")
    local snap = musterbox.get_snapshot()
    eq(snap.focus_lost_count, 200, "200 focus-lost")
    eq(snap.focus_gained_count, 200, "200 focus-gained")
    eq(snap.app_events, 400, "counter matches")
    -- Events pushed during a focus-lost are delivered on the next focus-gained.
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    local fired = 0
    musterbox.on("a", function() fired = fired + 1 end)
    musterbox._on_focus_lost()
    eq(musterbox.poll_and_dispatch(), 0, "no drain while unfocused")
    eq(fired, 0, "no callback while unfocused")
    eq(musterbox._on_focus_gained(), 1, "drained on focus gain")
    eq(fired, 1, "event delivered")
end)

test("resilience: all advanced features on stays lossless and deterministic", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_priority_tags({ "urgent" })
    musterbox.set_event_coalescing(true, 1000)
    musterbox.set_adaptive_polling(true, 4)
    musterbox.set_idle_backoff(true, 200)
    musterbox.set_callback_timing(true)
    local q = {}
    for i = 1, 1000 do
        q[i] = { type = (i % 3 == 0) and "urgent" or "t", timestamp_ms = i,
                 payload = { i = i } }
    end
    native.events_queue = q
    local order = {}
    musterbox.on("t", function(ev) order[#order + 1] = { "t", ev.timestamp_ms } end)
    musterbox.on("urgent", function(ev) order[#order + 1] = { "u", ev.timestamp_ms } end)
    local total = 0
    for _ = 1, 200 do
        total = total + musterbox.poll_and_dispatch()
        if total >= 1000 then break end
    end
    eq(total, 1000, "all events dispatched (coalesce cap high enough)")
    eq(#order, 1000, "all callbacks fired")
    local seen_urgent, seen_t = 0, 0
    for i = 1, 1000 do
        if order[i][1] == "u" then seen_urgent = seen_urgent + 1 else seen_t = seen_t + 1 end
    end
    eq(seen_urgent, 333, "333 urgent events")
    eq(seen_t, 667, "667 normal events")
    -- Determinism: priority re-sorts *per poll batch* (stable within groups),
    -- so the observed order must equal the batch-by-batch expected order.
    local expected = {}
    local batch_size = 64
    local total_batches = math.ceil(1000 / batch_size)
    for b = 1, total_batches do
        local lo, hi = (b - 1) * batch_size + 1, math.min(b * batch_size, 1000)
        for i = lo, hi do
            if i % 3 == 0 then
                expected[#expected + 1] = "u"
            end
        end
        for i = lo, hi do
            if i % 3 ~= 0 then
                expected[#expected + 1] = "t"
            end
        end
    end
    eq(#expected, 1000, "expected sequence length")
    for i = 1, 1000 do
        eq(order[i][1], expected[i], "deterministic order at index " .. i)
    end
end)

-- ── purchases ──────────────────────────────────────────────────────────────

test("purchase_request/verify/report: JSON relays decode to tables", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local req = musterbox.purchase_request({ item_id = "gem_pack", amount = 9.99,
                                            purchase_id = "p1" })
    eq(req.ready, true, "purchase_request.ready")
    eq(req.session.session_id, "sess-pin-0001", "purchase_request.session_id")
    local ver = musterbox.purchase_verify({ session_id = "s", session_token = "t",
                                           pin = "1234", amount = 9.99,
                                           destination_address = "0x1",
                                           idempotency_key = "k" })
    eq(ver.valid, true, "purchase_verify.valid")
    local rep = musterbox.purchase_report({ event_type = "pin_failed" })
    eq(rep.reported, true, "purchase_report.reported")
end)

test("purchase_request: forwards failure as (nil, err)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.purchase_request = "purchase service unavailable"
    local out, err = musterbox.purchase_request({ item_id = "gem_pack",
                                                  amount = 1, purchase_id = "p1" })
    eq(out, nil, "purchase nil on failure")
    eq(err, "purchase service unavailable", "purchase error message")
end)

-- ── status & diagnostics ───────────────────────────────────────────────────

test("get_status / get_diagnostics / check_environment_integrity", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local status = musterbox.get_status()
    eq(status.lifecycle, "started", "status.lifecycle")
    local diag = musterbox.get_diagnostics()
    eq(diag.version, "1.0.0", "diagnostics.version")
    local integrity = musterbox.check_environment_integrity()
    eq(integrity.valid, true, "integrity.valid")
    eq(integrity.checks, 4, "integrity.checks")
end)

test("check_environment_integrity: rejected before create", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    local out, err = musterbox.check_environment_integrity()
    eq(out, nil, "integrity nil before create")
    eq(err, "musterbox.check_environment_integrity: runtime not created "
             .. "(call musterbox.create first)", "integrity err before create")
end)

-- ── versions & tick ────────────────────────────────────────────────────────

test("abi_version / sdk_version / protocol_version", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    eq(musterbox.abi_version(), 0x010200, "abi_version")
    eq(musterbox.sdk_version(), "1.0.0", "sdk_version")
    eq(musterbox.protocol_version(), "1.0", "protocol_version")
end)

test("check_abi_compatibility: matching ABI reports compatible", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.abi = 0x010200
    local info = musterbox.check_abi_compatibility()
    eq(info.compatible, true, "abi compatible")
    eq(info.adapter_abi, "1.2.0", "adapter_abi")
    eq(info.sdk_abi, 0x010200, "sdk_abi")
    eq(type(info.message), "string", "message is a string")
    eq(string.find(info.message, "matches") ~= nil, true, "message mentions match")
end)

test("check_abi_compatibility: mismatched ABI warns on create, never blocks", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.abi = 0x010100
    local info = musterbox.check_abi_compatibility()
    eq(info.compatible, false, "abi incompatible")
    eq(info.sdk_abi, 0x010100, "sdk_abi")
    local captured
    musterbox._log = function(sev, msg) captured = sev .. "|" .. msg end
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, true, "create succeeds despite ABI mismatch")
    eq(err, nil, "no create error")
    eq(type(captured), "string", "warning logged")
    eq(string.find(captured, "warning") == 1, true, "warning severity")
    eq(string.find(captured, "1.1.0") ~= nil, true, "message names SDK ABI")
    native.abi = 0x010200
end)

test("validate_config: certifies the certified shape without SDK calls", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    eq(musterbox.validate_config(cfg("g1")), true, "valid config passes")
    eq(musterbox.validate_config('{"schema_version":1,"game":{"game_id":"g1"}}'),
       true, "valid JSON string passes")
    local ok, msg = musterbox.validate_config({ game_id = "g1" })
    eq(ok, nil, "legacy top-level game_id rejected")
    eq(string.find(msg, "certified shape") ~= nil, true, "actionable error")
    ok, msg = musterbox.validate_config({})
    eq(ok, nil, "empty config rejected")
    ok, msg = musterbox.validate_config({ schema_version = 1, game = {} })
    eq(ok, nil, "missing game_id rejected")
    eq(#native.calls, 0, "no native calls made")
end)

test("validate_config: rejects schema_version drift and non-tables", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    local ok, msg = musterbox.validate_config({ schema_version = 2,
                                                game = { game_id = "g1" } })
    eq(ok, nil, "schema_version 2 rejected")
    eq(string.find(msg, "must be 1") ~= nil, true, "schema error mentions must be 1")
    ok = musterbox.validate_config("not-a-table")
    eq(ok, nil, "non-table rejected")
    ok = musterbox.validate_config(nil)
    eq(ok, nil, "nil rejected")
end)

test("tick: passes max_commands/timers/elapsed through", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    native.calls = {}
    musterbox.create(cfg("g1"))
    local res = musterbox.tick(10, 5, 100)
    eq(res.commands, 0, "tick result commands")
    eq(native.calls[2].args[1], 10, "tick max_commands")
    eq(native.calls[2].args[2], 5, "tick max_timers")
    eq(native.calls[2].args[3], 100, "tick max_elapsed_ms")
end)

-- ── or_throw surface (native) ──────────────────────────────────────────────

test("or_throw variants: return on success", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.start_or_throw()
    eq(musterbox.get_lifecycle(), "started", "start_or_throw ok")
    local sid = musterbox.authenticate_or_throw("u", "p")
    eq(sid, "sess-0001", "authenticate_or_throw ok")
    eq(musterbox.submit_event_or_throw("k", {}), "evt-0001",
       "submit_event_or_throw ok")
    eq(musterbox.refresh_session_or_throw().refreshed, true,
       "refresh_session_or_throw ok")
    eq(musterbox.get_session_status_or_throw().authenticated, true,
       "get_session_status_or_throw ok")
    eq(musterbox.get_status_or_throw().lifecycle, "started",
       "get_status_or_throw ok")
    eq(musterbox.get_diagnostics_or_throw().version, "1.0.0",
       "get_diagnostics_or_throw ok")
    eq(musterbox.check_environment_integrity_or_throw().valid, true,
       "check_environment_integrity_or_throw ok")
    eq(musterbox.tick_or_throw(1, 1, 1).commands, 0, "tick_or_throw ok")
    eq(musterbox.purchase_request_or_throw({}).ready, true,
       "purchase_request_or_throw ok")
    eq(musterbox.purchase_verify_or_throw({}).valid, true,
       "purchase_verify_or_throw ok")
    eq(musterbox.purchase_report_or_throw({}).reported, true,
       "purchase_report_or_throw ok")
    musterbox.logout_or_throw()
    musterbox.shutdown_or_throw()
    eq(musterbox.get_lifecycle(), "stopped", "shutdown_or_throw ok")
    musterbox.destroy()
end)

test("or_throw variants: raise on SDK failure", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.submit_event = "rejected"
    local msg = throws(function() musterbox.submit_event_or_throw("k", {}) end)
    eq(msg, "rejected", "submit_event_or_throw raises")
    native.fail.tick = "tick failed"
    local msg2 = throws(function() musterbox.tick_or_throw(1, 1, 1) end)
    eq(msg2, "tick failed", "tick_or_throw raises")
    native.fail.check_environment_integrity = "integrity failed"
    local msg3 = throws(function() musterbox.check_environment_integrity_or_throw() end)
    eq(msg3, "integrity failed", "integrity_or_throw raises")
    native.fail.get_status = "status down"
    local msg4 = throws(function() musterbox.get_status_or_throw() end)
    eq(msg4, "status down", "get_status_or_throw raises")
    native.fail.purchase_request = "store down"
    local msg5 = throws(function() musterbox.purchase_request_or_throw({}) end)
    eq(msg5, "store down", "purchase_request_or_throw raises")
end)

-- ── lifecycle observability & reset (27D) ─────────────────────────────────

test("lifecycle: on_app_event/off_app_event register and remove listeners", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local seen = {}
    local a = musterbox.on_app_event(function(ev) seen[#seen + 1] = ev.type end)
    eq(type(a), "function", "on_app_event returns the callback")
    musterbox._notify_lifecycle("suspended")
    musterbox._notify_lifecycle("resumed")
    deep_eq(seen, { "suspended", "resumed" }, "both transitions observed")
    musterbox.off_app_event(a)
    musterbox._notify_lifecycle("suspended")
    deep_eq(seen, { "suspended", "resumed" }, "off removes the listener")
end)

test("lifecycle: counters track distinct transitions", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.get_app_event_count(), 0, "starts at zero")
    musterbox._notify_lifecycle("suspended")
    musterbox._notify_lifecycle("suspended")
    musterbox._notify_lifecycle("resumed")
    musterbox._notify_lifecycle("focus-lost")
    musterbox._notify_lifecycle("focus-gained")
    eq(musterbox.get_app_event_count(), 5, "five transitions")
    local snap = musterbox.get_snapshot()
    eq(snap.suspend_count, 2, "two suspends")
    eq(snap.resume_count, 1, "one resume")
    eq(snap.focus_lost_count, 1, "one focus lost")
    eq(snap.focus_gained_count, 1, "one focus gained")
end)

test("lifecycle: unknown kinds are ignored", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local seen = {}
    musterbox.on_app_event(function(ev) seen[#seen + 1] = ev.type end)
    musterbox._notify_lifecycle("bogus")
    eq(#seen, 0, "unknown kind ignored")
    eq(musterbox.get_app_event_count(), 0, "no counter increment")
end)

test("lifecycle: focus helpers pause/resume the scheduler", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local seen = {}
    musterbox.on_app_event(function(ev) seen[#seen + 1] = ev.type end)
    musterbox._on_focus_lost()
    eq(musterbox.get_scheduler_stats().paused, true, "paused on focus loss")
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    musterbox.on("a", function() end)
    eq(musterbox.poll_and_dispatch(), 0, "no drain while unfocused")
    musterbox._on_focus_gained()
    eq(musterbox.get_scheduler_stats().paused, false, "resumed on focus gain")
    deep_eq(seen, { "focus-lost", "focus-gained" }, "focus transitions observed")
end)

test("reset: tears down a created runtime and clears session state", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.start()
    local fired = 0
    musterbox.on("a", function() fired = fired + 1 end)
    musterbox.on_app_event(function() end)
    musterbox.set_adaptive_polling(true, 2)
    musterbox.defer(function() end, 0)
    musterbox.on_error(function() end)
    eq(musterbox.reset(), true, "reset succeeds")
    eq(musterbox.get_lifecycle(), "none", "lifecycle back to none")
    eq(musterbox.get_scheduler_stats().deferred_pending, 0, "no deferred")
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    musterbox.poll_and_dispatch()
    eq(fired, 0, "old event listeners cleared")
    eq(musterbox.get_scheduler_stats().adaptive_enabled, false,
       "scheduler settings cleared")
    eq(musterbox.get_app_event_count(), 0, "lifecycle counters cleared")
    -- Recreate after reset must work (collection reload path).
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, true, "recreate after reset")
    eq(err, nil, "recreate err")
    eq(musterbox.start(), true, "restart after reset")
    -- on_error handlers are config, not session state: still registered.
    native.events_queue = { { type = "boom", timestamp_ms = 2, payload = {} } }
    musterbox.on("boom", function() error("x") end)
    musterbox.poll_and_dispatch()
    eq(musterbox.get_error_count(), 1, "error handler still wired after reset")
end)

test("reset: idempotent and safe before create", function()
    reload()
    eq(musterbox.reset(), true, "reset before create succeeds")
    eq(musterbox.get_lifecycle(), "none", "still none")
    eq(musterbox.reset(), true, "reset twice succeeds")
end)

-- ── advanced scheduling (27D) ──────────────────────────────────────────────

test("scheduling: defer runs due callbacks in registration order", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local order = {}
    local h1 = musterbox.defer(function() order[#order + 1] = "first" end, 0)
    local h2 = musterbox.defer(function() order[#order + 1] = "second" end, 0)
    eq(type(h1), "number", "handle returned")
    eq(type(h2), "number", "handle returned")
    eq(musterbox.get_pending_deferred(), 2, "two pending")
    local n = musterbox.poll_and_dispatch()
    eq(n, 2, "both deferred ran this frame")
    deep_eq(order, { "first", "second" }, "FIFO order")
    eq(musterbox.get_pending_deferred(), 0, "none pending")
    eq(musterbox.get_scheduler_stats().deferred_runs, 2, "runs counted")
end)

test("scheduling: defer delay is honored and cancel removes work", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    local t = 0
    local restore = musterbox._set_timebase(function() return t end)
    local ran = 0
    local h = musterbox.defer(function() ran = ran + 1 end, 500)
    eq(musterbox.poll_and_dispatch(), 0, "not due yet")
    eq(ran, 0, "no run before due")
    eq(musterbox.get_pending_deferred(), 1, "still pending")
    t = 600
    eq(musterbox.poll_and_dispatch(), 1, "due after the cut-off")
    eq(ran, 1, "ran once")
    local h2 = musterbox.defer(function() end, 0)
    eq(musterbox.cancel_deferred(h2), true, "cancel removes pending")
    eq(musterbox.get_pending_deferred(), 0, "nothing pending")
    eq(musterbox.cancel_deferred(h2), false, "cancel twice is false")
    musterbox._set_timebase(restore)
end)

test("scheduling: deferred shares the per-frame budget", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    musterbox.set_max_events_per_frame(1)
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    local order = {}
    musterbox.on("a", function() order[#order + 1] = "event" end)
    musterbox.defer(function() order[#order + 1] = "d1" end, 0)
    musterbox.defer(function() order[#order + 1] = "d2" end, 0)
    eq(musterbox.poll_and_dispatch(), 1, "frame 1: event only")
    eq(musterbox.poll_and_dispatch(), 1, "frame 2: d1")
    eq(musterbox.poll_and_dispatch(), 1, "frame 3: d2")
    deep_eq(order, { "event", "d1", "d2" }, "budgeted across frames")
end)

test("scheduling: priority tags dispatch priority types first", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.set_priority_tags({ "urgent" }), true, "tags set")
    native.events_queue = {
        { type = "low", timestamp_ms = 1, payload = {} },
        { type = "urgent", timestamp_ms = 2, payload = {} },
        { type = "mid", timestamp_ms = 3, payload = {} },
        { type = "urgent", timestamp_ms = 4, payload = {} },
    }
    local seen = {}
    for _, t in ipairs({ "low", "urgent", "mid" }) do
        musterbox.on(t, function(ev) seen[#seen + 1] = ev.type end)
    end
    musterbox.poll_and_dispatch()
    deep_eq(seen, { "urgent", "urgent", "low", "mid" },
            "priority group first, stable order within groups")
    eq(musterbox.set_priority_tags({}), true, "clear tags")
end)

test("scheduling: coalescing keeps the last N of a type per batch", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.set_event_coalescing(true, 2), true, "coalesce on")
    native.events_queue = {
        { type = "a", timestamp_ms = 1, payload = {} },
        { type = "a", timestamp_ms = 2, payload = {} },
        { type = "a", timestamp_ms = 3, payload = {} },
        { type = "b", timestamp_ms = 4, payload = {} },
        { type = "a", timestamp_ms = 5, payload = {} },
    }
    local seen = {}
    musterbox.on("a", function(ev) seen[#seen + 1] = ev.timestamp_ms end)
    musterbox.on("b", function(ev) seen[#seen + 1] = ev.timestamp_ms end)
    eq(musterbox.poll_and_dispatch(), 3, "two a's coalesced away")
    deep_eq(seen, { 3, 4, 5 }, "last two a's + b kept, batch order kept")
    eq(musterbox.get_scheduler_stats().coalesced, 2, "dropped counted")
end)

test("scheduling: adaptive polling configures and drains normally", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.set_adaptive_polling(true, 4), true, "adaptive on")
    local stats = musterbox.get_scheduler_stats()
    eq(stats.adaptive_enabled, true, "flag reflected")
    eq(stats.adaptive_budget_ms, 4, "budget reflected")
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    musterbox.on("a", function() end)
    eq(musterbox.poll_and_dispatch(), 1, "drain works while adaptive")
    eq(musterbox.set_adaptive_polling(true, 0), false, "bad budget rejected")
    eq(musterbox.set_adaptive_polling("yes"), false, "bad flag rejected")
end)

test("scheduling: idle backoff raises the interval after empty polls", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.set_idle_backoff(true, 500), true, "idle backoff on")
    eq(musterbox._drain(100), 0, "poll 1 empty")
    eq(musterbox._drain(200), 0, "poll 2 empty")
    eq(musterbox._drain(300), 0, "poll 3 empty")
    eq(musterbox.get_scheduler_stats().effective_interval_ms, 500,
       "interval raised after 3 empty polls")
    eq(musterbox._drain(400), 0, "throttled by the raised interval")
    native.events_queue = { { type = "a", timestamp_ms = 1, payload = {} } }
    musterbox.on("a", function() end)
    eq(musterbox._drain(900), 1, "drain happens once interval elapses")
    eq(musterbox.get_scheduler_stats().effective_interval_ms, 0,
       "interval resets after a busy poll")
    eq(musterbox.set_idle_backoff(false), true, "disabled cleanly")
end)

test("scheduling: advanced setters validate their arguments", function()
    reload()
    local ok1 = musterbox.defer("not a function", 0)
    eq(ok1, nil, "defer rejects non-function")
    local ok2 = musterbox.defer(function() end, -1)
    eq(ok2, nil, "defer rejects negative delay")
    local ok3, err3 = musterbox.set_priority_tags({ 42 })
    eq(ok3, false, "priority tags rejects non-strings")
    eq(err3, "set_priority_tags(tags): all entries must be strings", "tags err")
    local ok4, err4 = musterbox.set_event_coalescing(true, 0)
    eq(ok4, false, "coalesce rejects max < 1")
    eq(err4, "set_event_coalescing: max_per_batch must be >= 1", "coalesce err")
    local ok5, err5 = musterbox.set_idle_backoff(true, -5)
    eq(ok5, false, "idle backoff rejects negative")
    eq(err5, "set_idle_backoff: max_idle_ms must be a number > 0", "idle err")
    local ok6, err6 = musterbox.set_callback_timing("yes")
    eq(ok6, false, "callback timing rejects non-boolean")
    eq(err6, "set_callback_timing(enabled): invalid arguments", "timing err")
end)

test("scheduling: callback timing accumulates only when enabled", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    eq(musterbox.set_callback_timing(true), true, "timing on")
    native.events_queue = {
        { type = "a", timestamp_ms = 1, payload = {} },
        { type = "a", timestamp_ms = 2, payload = {} },
    }
    local spins = 0
    musterbox.on("a", function()
        for _ = 1, 1000 do spins = spins + 1 end
    end)
    musterbox.poll_and_dispatch()
    local stats = musterbox.get_scheduler_stats()
    eq(type(stats.callback_time_total_ms), "number", "total is a number")
    eq(stats.callback_time_total_ms >= 0, true, "total non-negative")
    eq(stats.callback_time_max_ms >= 0, true, "max non-negative")
end)

-- ── runtime diagnostics (27D) ──────────────────────────────────────────────

test("diagnostics: adapter_version and snapshot shape", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    eq(musterbox.adapter_version(), "1.0.0", "adapter version")
    eq(musterbox.get_snapshot().runtime, false, "no runtime yet")
    musterbox.create(cfg("g1"))
    local snap = musterbox.get_snapshot()
    eq(snap.runtime, true, "runtime created")
    eq(snap.lifecycle, "created", "lifecycle in snapshot")
    eq(snap.uptime_ms >= 0, true, "uptime is a number")
    eq(snap.deferred_pending, 0, "deferred pending in snapshot")
    eq(type(snap.scheduler), "table", "scheduler stats in snapshot")
end)

test("diagnostics: snapshot never leaks SDK secrets (redaction)", function()
    local native = require("musterbox_native")
    reload()
    native = require("musterbox_native")
    musterbox.create(cfg("g1"))
    native.fail.submit_event = nil
    musterbox._notify_lifecycle("resumed")
    musterbox.set_callback_timing(true)
    local snap = musterbox.get_snapshot()
    local sensitive = { "token", "secret", "password", "credential",
                        "session_token", "auth" }
    local function walk(v)
        if type(v) ~= "table" then
            return
        end
        for k, val in pairs(v) do
            local ks = tostring(k):lower()
            for _, s in ipairs(sensitive) do
                if ks:find(s, 1, true) then
                    error("snapshot leaks key: " .. tostring(k), 2)
                end
            end
            walk(val)
        end
    end
    walk(snap)
end)

else -- web_mode

-- ── HTML5 backend ──────────────────────────────────────────────────────────

test("web: backend selected (html5 module present)", function()
    local html5 = require("html5")
    eq(type(html5.run), "function", "html5.run present")
end)

test("web: create -> async outbox -> poll marks created", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, true, "web create returns true")
    eq(err, nil, "web create err")
    eq(musterbox.get_lifecycle(), "created", "web lifecycle created")
    local entry = musterbox._poll_web_outbox()
    eq(entry.op, "create", "outbox create entry")
    eq(entry.ok, true, "outbox create ok")
end)

test("web: authenticate dispatches 'authenticated' event with session", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain create
    local seen
    musterbox.on("authenticated", function(ev) seen = ev end)
    local sid, err = musterbox.authenticate("u", "p")
    eq(sid, nil, "web auth is async (nil now)")
    eq(err, nil, "web auth err")
    local entry = musterbox._poll_web_outbox()
    eq(entry.op, "authenticate", "auth outbox entry")
    eq(seen.type, "authenticated", "authenticated event type")
    local payload = seen.payload
    eq(payload.session_id, "web-sess-0001", "authenticated event payload")
end)

test("web: logout dispatches 'logged-out' event", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain create
    local seen
    musterbox.on("logged-out", function(ev) seen = ev end)
    musterbox.logout()
    local entry = musterbox._poll_web_outbox()
    eq(entry.op, "logout", "logout outbox entry")
    eq(seen.type, "logged-out", "logged-out event type")
end)

test("web: purchases are unavailable", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    local out, err = musterbox.purchase_request({ item_id = "x", amount = 1,
                                                  purchase_id = "p" })
    eq(out, nil, "web purchase nil")
    eq(err, "purchases are not available on the HTML5 runtime", "web purchase err")
    local v, v_err = musterbox.purchase_verify({})
    eq(v_err, "purchases are not available on the HTML5 runtime", "web verify err")
    local r, r_err = musterbox.purchase_report({})
    eq(r_err, "purchases are not available on the HTML5 runtime", "web report err")
end)

test("web: submit_event is synchronous and returns { accepted = true }", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    local res, err = musterbox.submit_event("k", '{"a":1}')
    eq(err, nil, "web submit err")
    eq(type(res), "table", "web submit result is a table")
    eq(res.accepted, true, "web submit accepted")
end)

test("web: version metadata is honest (no C ABI on HTML5)", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    eq(musterbox.abi_version(), nil, "web abi_version is nil (no C ABI)")
    eq(musterbox.sdk_version(), "1.0.0", "web sdk_version from runtime version")
    eq(musterbox.protocol_version(), "", "web protocol_version is empty")
end)

test("web: check_abi_compatibility reports web facade, no ABI boundary", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    local info = musterbox.check_abi_compatibility()
    eq(info.web, true, "web mode reported")
    eq(info.compatible, nil, "no compatibility claim on web")
    local captured
    musterbox._log = function(sev, msg) captured = sev .. "|" .. msg end
    local ok = musterbox.create(cfg("g1"))
    eq(ok, true, "web create unaffected")
    eq(captured, nil, "no ABI warning on web")
end)

test("web: get_session_status projects the flat shape from get_status", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    local status = musterbox.get_session_status()
    eq(type(status), "table", "web session status is a table")
    eq(status.authenticated, true, "web session authenticated (boolean)")
    eq(status.session_id, "web-sess-0001", "web session id")
    eq(status.game_id, "game-1", "web session game id")
    eq(status.has_valid_token, nil, "web has_valid_token is native-only")
end)

test("web: refresh_session is async and dispatches 'refreshed'", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain create
    local seen
    musterbox.on("refreshed", function(ev) seen = ev end)
    local res, err = musterbox.refresh_session()
    eq(res, nil, "web refresh is async (nil now)")
    eq(err, nil, "web refresh err")
    local entry = musterbox._poll_web_outbox()
    eq(entry.op, "refresh", "refresh outbox entry")
    eq(seen.type, "refreshed", "refreshed event type")
    eq(seen.payload.refreshed, true, "refreshed event payload")
    -- refresh_session_or_throw must not raise on web (async convention).
    local ok, result = pcall(function()
        musterbox.refresh_session_or_throw()
        return true
    end)
    eq(ok, true, "refresh_session_or_throw does not raise on web")
    eq(result, true, "returns")
end)

test("web: on_error fires for failed async ops", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain create
    local seen
    musterbox.on_error(function(msg, ctx) seen = { msg, ctx } end)
    html5._push("authenticate", "rejected", nil)
    local entry = musterbox._poll_web_outbox()
    eq(entry.op, "authenticate", "failed auth entry")
    eq(type(seen), "table", "on_error fired for failed web op")
    eq(seen[2].source, "web", "error context source")
    eq(seen[2].op, "authenticate", "error context op")
    eq(musterbox.get_error_count(), 1, "web error counted")
end)

test("web: stress 500 create/start/shutdown/destroy cycles", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    for i = 1, 500 do
        reload()
        html5 = require("html5")
        local ok, err = musterbox.create(cfg("g" .. (i % 100)))
        if not ok then error("web create failed at cycle " .. i .. ": " .. tostring(err)) end
        local ok2, err2 = musterbox.start()
        if not ok2 then error("web start failed at cycle " .. i .. ": " .. tostring(err2)) end
        musterbox._poll_web_outbox() -- drain create
        local ok3 = musterbox.shutdown()
        if not ok3 then error("web shutdown failed at cycle " .. i) end
        local ok4 = musterbox.destroy()
        if not ok4 then error("web destroy failed at cycle " .. i) end
        eq(musterbox.get_lifecycle(), "destroyed", "web cycle " .. i .. " state")
    end
end)

test("web: tick reports manual mode not used", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    local out, err = musterbox.tick(1, 1, 1)
    eq(out, nil, "web tick nil")
    eq(err, "tick is not used on the HTML5 runtime (threaded facade)", "web tick err")
end)

test("web: poll_and_dispatch runs without a live facade (pcall guard)", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    -- Simulate a missing facade: force the sync op to throw.
    local orig = html5._plugin
    html5._plugin = nil
    local ok, result = pcall(function()
        musterbox.poll_and_dispatch()
        return true
    end)
    eq(ok, true, "poll_and_dispatch guarded")
    eq(result, true, "returns")
    html5._plugin = orig
end)

test("web: _drain alias present (parity with native)", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    eq(type(musterbox._drain), "function", "_drain present")
end)

test("web: check_environment_integrity is not available", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    local out, err = musterbox.check_environment_integrity()
    eq(out, nil, "web integrity nil")
    eq(err, "check_environment_integrity is not available on the HTML5 runtime",
       "web integrity err")
end)

test("web: outbox drains every pending entry in one call", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain create
    local seen = {}
    musterbox.on("authenticated", function(ev) seen[#seen + 1] = ev.type end)
    musterbox.on("logged-out", function(ev) seen[#seen + 1] = ev.type end)
    musterbox.authenticate("u", "p")
    musterbox.logout()
    local first = musterbox._poll_web_outbox()
    eq(first.op, "authenticate", "first entry is authenticate")
    deep_eq(seen, { "authenticated", "logged-out" }, "both dispatched")
end)

test("web: create failure reverts lifecycle to none", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._poll_web_outbox() -- drain ok create
    html5._push("create", "config rejected", nil)
    local entry = musterbox._poll_web_outbox()
    eq(entry.ok, false, "create entry failed")
    eq(entry.error, "config rejected", "create error surfaced")
    eq(musterbox.get_lifecycle(), "none", "lifecycle reverted")
    local ok, err = musterbox.start()
    eq(ok, false, "start rejected after failed create")
    eq(err, "musterbox.start: runtime not created (call musterbox.create first)",
       "start err")
end)

test("web: poll_and_dispatch drains outbox and events together", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    local plugin = html5._plugin
    plugin.events = { { type = "sdk-started", timestamp_ms = 1, payload = {} } }
    local seen = {}
    musterbox.on("sdk-started", function(ev) seen[#seen + 1] = ev.type end)
    musterbox.poll_and_dispatch()
    eq(#seen, 1, "event dispatched via poll_and_dispatch")
    eq(#plugin.outbox, 0, "outbox drained by poll_and_dispatch")
end)

test("web: lifecycle guards apply (duplicate create rejected)", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    local ok, err = musterbox.create(cfg("g1"))
    eq(ok, false, "duplicate web create rejected")
    eq(err, "musterbox.create: already created (state created)", "dup create err")
end)

test("web: focus helpers pause/resume drain and emit focus transitions", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    local plugin = html5._plugin
    local seen = {}
    musterbox.on_app_event(function(ev) seen[#seen + 1] = ev.type end)
    musterbox._on_focus_lost()
    eq(musterbox.get_scheduler_stats().paused, true, "paused on focus loss")
    plugin.events = { { type = "a", timestamp_ms = 1, payload = {} } }
    musterbox.on("a", function() end)
    eq(musterbox.poll_and_dispatch(), 0, "no drain while unfocused")
    eq(musterbox._on_focus_gained(), 1, "focus gain drains queued events")
    deep_eq(seen, { "focus-lost", "focus-gained" }, "focus transitions observed")
end)

test("web: app lifecycle telemetry survives across poll cycles", function()
    local html5 = require("html5")
    reload()
    html5 = require("html5")
    musterbox.create(cfg("g1"))
    musterbox._notify_lifecycle("suspended")
    musterbox._notify_lifecycle("resumed")
    local snap = musterbox.get_snapshot()
    eq(snap.app_events, 2, "two app events observed")
    eq(snap.suspend_count, 1, "one suspend")
    eq(snap.resume_count, 1, "one resume")
    eq(snap.runtime, true, "runtime reported")
    eq(musterbox.adapter_version(), "1.0.0", "version constant in web mode")
end)

end

-- ── report ─────────────────────────────────────────────────────────────────

print()
print(string.format("passed=%d failed=%d (%s)", passed, failed,
                    web_mode and "html5" or "native"))
if failed > 0 then
    os.exit(1)
end
os.exit(0)
