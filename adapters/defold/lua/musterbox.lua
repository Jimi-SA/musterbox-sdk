-- musterbox.lua — MusterBox SDK Defold adapter, Lua module (Lua 5.1).
--
-- Thin adapter (ADR-094): wraps the certified SDK behind an idiomatic Defold
-- API. This file may contain ONLY:
--   * lifecycle/bootstrap wiring
--   * type conversion (FFI JSON strings <-> Lua tables)
--   * event forwarding (poll + decode + callback dispatch)
--   * callback bridging (on/off registry)
--   * adapter-owned event scheduling (poll interval / frame budget / adaptive
--     polling / idle backoff / deferred callbacks / priority / coalescing)
--   * adapter-owned lifecycle observability (app-event listeners)
--   * read-only diagnostics/telemetry (adapter-level, redacted)
--
-- It must NOT contain business logic, networking, authentication decisions,
-- session management, purchases, or serialization of event meaning. Every
-- operational request is forwarded verbatim to the certified SDK.
--
-- Backends:
--   * Native (desktop/mobile): `musterbox_native` C module -> 23-symbol C ABI.
--   * HTML5: Defold's `html5` module -> js/musterbox_web.js -> the certified
--     window.MusterBoxWeb facade (ADR-085/086). Identical Lua API.
--
-- Lifecycle state machine (adapter-owned, mirrors the certified lifecycle):
--   none -> created -> started -> stopped -> destroyed
-- Duplicate create, double destroy, and invalid transitions are rejected.
-- `reset()` returns the adapter to `none` for collection-reload / restart.
--
-- Usage:
--   local musterbox = require("musterbox")
--   musterbox.create({ schema_version = 1, game = { game_id = "game-1" } })
--   musterbox.start()
--   musterbox.on("sdk-started", function(ev) print(ev.type) end)
--   musterbox.authenticate("id", "pw")
--   musterbox.destroy()

local M = {}

-- ── Backend selection ──────────────────────────────────────────────────────
-- On HTML5 builds Defold provides the `html5` module (html5.run executes JS in
-- the browser). Its absence means we are on a native build and use the C ABI
-- relay module.

local native
local use_web = false
local ok_html5, html5mod = pcall(function() return require("html5") end)
if ok_html5 and type(html5mod) == "table" and type(html5mod.run) == "function" then
    use_web = true
else
    native = require("musterbox_native")
end

local function web_run(code)
    return html5mod.run(code)
end

-- ── Internal state ─────────────────────────────────────────────────────────

local events = {}     -- tag -> { list = {cb, ...}, present = { [cb] = true } }
local lifecycle = "none"  -- none | created | started | stopped | destroyed

local scheduler = {
    poll_interval_ms = 0,  -- 0 = poll on every call
    max_events_per_frame = 64,
    paused = false,
    last_poll_ms = 0,
}

local scheduler_stats = {
    polls = 0,
    dispatched = 0,
    poll_failures = 0,
    callback_errors = 0,
    last_poll_delta_ms = nil,
    deferred_runs = 0,
    coalesced = 0,
    idle_empty_polls = 0,
    callback_time_total_ms = 0,
    callback_time_max_ms = 0,
}

-- Advanced scheduling options (all opt-in; defaults preserve the certified
-- lossless FIFO drain). Adapter-owned only — no SDK involvement (ADR-095).
local scheduling = {
    adaptive_enabled = false,
    adaptive_budget_ms = 2,     -- per-frame drain budget before backing off
    drain_cost_ms = 0,          -- last poll cost (os.clock), ms
    effective_interval_ms = nil,-- adaptive/idle-adjusted poll interval
    idle_backoff_enabled = false,
    idle_backoff_ms = 0,        -- interval raised to this when idle
    idle_empty_polls = 0,       -- consecutive empty polls
    priority_tags = {},         -- set: tag -> true
    coalesce_enabled = false,
    coalesce_max = 1,
}

-- Adapter-observed application-lifecycle counters (read-only telemetry).
local runtime = {
    created_ts = nil,           -- os.clock at create (uptime base)
    app_events = 0,
    suspend_count = 0,
    resume_count = 0,
    focus_lost_count = 0,
    focus_gained_count = 0,
}

local deferred = {}             -- { id, cb, due_ms } in registration order
local deferred_seq = 0
local callback_timing = false   -- opt-in per-callback os.clock measurement

local ADAPTER_VERSION = "1.0.0"

-- Millisecond timebase for deferred scheduling (os.clock is monotonic and
-- cheap). `_set_timebase` is an internal seam so deterministic tests can drive
-- the clock; game code never touches it.
local timebase_clock = os.clock
local function mono_now()
    return timebase_clock() * 1000
end

--- Internal: override the monotonic clock used for deferred scheduling
--- (deterministic tests only). Returns the previous clock function.
function M._set_timebase(clock_fn)
    if type(clock_fn) ~= "function" then
        return nil
    end
    local prev = timebase_clock
    timebase_clock = clock_fn
    return prev
end

-- ── JSON helpers (Lua 5.1-safe) ────────────────────────────────────────────

local function encode(value)
    local json = require("json")
    return json.encode(value)
end

local function decode(json)
    local json_mod = require("json")
    return json_mod.decode(json)
end

local function safe_decode(json)
    if json == nil or json == "" then
        return nil
    end
    local ok, value = pcall(decode, json)
    if not ok then
        return nil
    end
    return value
end

-- Normalize core-polled events into the adapter's documented event model
-- { type = tag, timestamp_ms = n, payload = {...} }. The native FFI returns
-- serde external-tagged objects ({"Lifecycle":{...}}); the HTML5 facade and
-- every other source already deliver flattened events. A single-tag object is
-- flattened once; anything else passes through unchanged so no event is ever
-- dropped or reshaped twice.
local function normalize_event(ev)
    if type(ev) ~= "table" then
        return ev
    end
    local tags = { "Lifecycle", "Session", "Pipeline", "Protocol" }
    for _, tag in ipairs(tags) do
        local inner = ev[tag]
        if type(inner) == "table" then
            local normalized = { type = tag, timestamp_ms = 0, payload = {} }
            for k, v in pairs(inner) do
                if k == "timestamp_ms" then
                    normalized.timestamp_ms = v
                else
                    normalized.payload[k] = v
                end
            end
            return normalized
        end
    end
    return ev
end

-- ── Web backend: bridge to the JS plugin ───────────────────────────────────

-- Escape a Lua string for safe interpolation inside a single-quoted JS
-- string literal passed through html5.run.
local function js_escape(value)
    local s = tostring(value)
    s = string.gsub(s, "\\", "\\\\")
    s = string.gsub(s, "'", "\\'")
    s = string.gsub(s, "\n", "\\n")
    s = string.gsub(s, "\r", "\\r")
    return s
end

-- Run one JS plugin expression. Returns (true, raw) on success or
-- (nil, err) when html5.run itself fails (missing plugin, JS exception).
local function web_call(fn_name, ...)
    local parts = { "MusterBoxWebPlugin." .. fn_name .. "(" }
    local n = select("#", ...)
    for i = 1, n do
        if i > 1 then
            parts[#parts + 1] = ","
        end
        parts[#parts + 1] = "'" .. js_escape((select(i, ...))) .. "'"
    end
    parts[#parts + 1] = ")"
    local ok, raw = pcall(web_run, table.concat(parts))
    if not ok then
        return nil, tostring(raw)
    end
    return true, raw
end

-- Synchronous facade call: decodes the JSON result, treating a JS-level
-- `{ "error": ... }` as a failure. Returns (value, err).
local function web_sync(fn_name, ...)
    local ok, raw = web_call(fn_name, ...)
    if not ok then
        return nil, raw
    end
    if raw == nil or raw == "" then
        return nil, nil
    end
    local value = safe_decode(raw)
    if type(value) == "table" and value.error ~= nil then
        return nil, tostring(value.error)
    end
    return value
end

-- Async facade call (create/authenticate/logout/refresh/flush). Results land
-- in the JS outbox and are drained by _poll_web_outbox. Returns (true) or
-- (nil, err) when the bridge call itself fails.
local function web_async(fn_name, ...)
    local ok, raw = web_call(fn_name, ...)
    if not ok then
        return nil, raw
    end
    return true
end

-- ── Error conventions ──────────────────────────────────────────────────────
-- Raw native calls return (ok, result, err). The public API returns a plain
-- result or nil + err (Lua idiom); a `_or_throw` variant raises on failure.

local function err_str(err)
    return tostring(err)
end

-- ── Error observability (P3) ───────────────────────────────────────────────
-- Global error handlers receive (message, context) for every adapter-observed
-- failure: web async-op failures and throwing callbacks. Context is a table
-- with { source = "web" | "callback", op = <op>, event_type = <tag> }.

local error_handlers = {}
local error_count = 0

--- Register a global error handler called with (message, context) whenever the
--- adapter observes a backend or callback failure. Returns the handler.
function M.on_error(handler)
    if type(handler) ~= "function" then
        return nil, "on_error(handler): invalid arguments"
    end
    error_handlers[#error_handlers + 1] = handler
    return handler
end

--- Remove a global error handler registered with on_error.
function M.off_error(handler)
    for i = #error_handlers, 1, -1 do
        if error_handlers[i] == handler then
            table.remove(error_handlers, i)
            return
        end
    end
end

--- Total adapter-observed errors (web op failures + callback errors).
function M.get_error_count()
    return error_count
end

local function notify_error(message, context)
    error_count = error_count + 1
    if #error_handlers == 0 then
        return
    end
    local snapshot = {}
    for i = 1, #error_handlers do
        snapshot[i] = error_handlers[i]
    end
    for i = 1, #snapshot do
        local ok_cb, cb_err = pcall(snapshot[i], message, context)
        if not ok_cb then
            print("[MusterBox] error handler failed: " .. tostring(cb_err))
        end
    end
end

-- Internal logger. Uses Defold's `log` module when available (info/warning/
-- error severity), otherwise falls back to print with a [MusterBox] prefix.
local log_mod
local function resolve_log()
    if log_mod == nil then
        local ok, mod = pcall(function() return require("log") end)
        log_mod = (ok and type(mod) == "table") and mod or false
    end
    return log_mod
end

--- Internal log helper: M._log("error"|"warning"|"info", message).
function M._log(severity, message)
    local msg = "[MusterBox] " .. tostring(message)
    local mod = resolve_log()
    local fn = (type(mod) == "table") and mod[tostring(severity)]
    if type(fn) == "function" then
        local ok = pcall(fn, msg)
        if ok then
            return
        end
    end
    print(msg)
end

-- ── Application lifecycle observability (27D) ───────────────────────────────
-- Adapter-owned lifecycle channel, distinct from the SDK event registry:
-- listeners observe suspend/resume/focus transitions so game code can react
-- (flush UI state, gate matchmaking, etc.) without touching SDK state. This is
-- pure wiring — the SDK runtime is never paused by the adapter (ADR-094).

local app_listeners = {}

--- Register a listener for application-lifecycle transitions. The callback
--- receives { type = "suspended"|"resumed"|"focus-lost"|"focus-gained",
--- timestamp_ms = n, lifecycle = <adapter state> }. Returns the callback.
function M.on_app_event(callback)
    if type(callback) ~= "function" then
        return nil, "on_app_event(callback): invalid arguments"
    end
    app_listeners[#app_listeners + 1] = callback
    return callback
end

--- Remove a lifecycle listener registered with on_app_event.
function M.off_app_event(callback)
    for i = #app_listeners, 1, -1 do
        if app_listeners[i] == callback then
            table.remove(app_listeners, i)
            return
        end
    end
end

--- Total lifecycle transitions observed by the adapter (read-only).
function M.get_app_event_count()
    return runtime.app_events
end

--- Adapter hook: dispatch a lifecycle transition to app-event listeners.
--- Called by the native extension OnEvent hook ("suspended"/"resumed") and by
--- the HTML5 focus helpers ("focus-lost"/"focus-gained").
function M._notify_lifecycle(kind)
    if kind ~= "suspended" and kind ~= "resumed"
       and kind ~= "focus-lost" and kind ~= "focus-gained" then
        return
    end
    runtime.app_events = runtime.app_events + 1
    if kind == "suspended" then
        runtime.suspend_count = runtime.suspend_count + 1
    elseif kind == "resumed" then
        runtime.resume_count = runtime.resume_count + 1
    elseif kind == "focus-lost" then
        runtime.focus_lost_count = runtime.focus_lost_count + 1
    else
        runtime.focus_gained_count = runtime.focus_gained_count + 1
    end
    if #app_listeners == 0 then
        return
    end
    local snapshot = {}
    for i = 1, #app_listeners do
        snapshot[i] = app_listeners[i]
    end
    local ev = {
        type = kind,
        timestamp_ms = os.time() * 1000,
        lifecycle = lifecycle,
    }
    for i = 1, #snapshot do
        local ok_cb, cb_err = pcall(snapshot[i], ev)
        if not ok_cb then
            scheduler_stats.callback_errors =
                scheduler_stats.callback_errors + 1
            M._log("error", "app-event listener error: " .. tostring(cb_err))
            notify_error(tostring(cb_err), {
                source = "callback",
                event_type = "app-lifecycle",
            })
        end
    end
end

--- HTML5: call from the game's window.set_listener handler on
--- WINDOW_EVENT_FOCUS_LOST. Pauses the drain and dispatches "focus-lost".
function M._on_focus_lost()
    M.set_scheduler_paused(true)
    M._notify_lifecycle("focus-lost")
end

--- HTML5: call from the game's window.set_listener handler on
--- WINDOW_EVENT_FOCUS_GAINED. Resumes the drain, dispatches "focus-gained",
--- and drains once so events queued while unfocused are delivered immediately.
function M._on_focus_gained()
    M.set_scheduler_paused(false)
    M._notify_lifecycle("focus-gained")
    return M.poll_and_dispatch()
end

-- ── Lifecycle state machine ────────────────────────────────────────────────

local function guard_created(op)
    if lifecycle == "none" then
        return nil, "musterbox." .. op
               .. ": runtime not created (call musterbox.create first)"
    end
    if lifecycle == "destroyed" then
        return nil, "musterbox." .. op .. ": runtime destroyed"
    end
    return true
end

--- Current adapter lifecycle state: "none" | "created" | "started" |
--- "stopped" | "destroyed".
function M.get_lifecycle()
    return lifecycle
end

-- Validate the certified config shape (schema_version 1, game.game_id) before
-- forwarding. Rejects the legacy top-level `game_id` layout with an actionable
-- error. Thin relay: this only checks shape; no business logic.
local function validate_config_shape(cfg)
    if type(cfg) ~= "table" then
        return nil, "config must be a table or a JSON object"
    end
    if cfg.game_id ~= nil then
        return nil, "top-level 'game_id' is not accepted; use the certified "
                    .. "shape { schema_version = 1, game = { game_id = <id> } }"
    end
    if type(cfg.game) ~= "table" then
        return nil, "config.game is required; use the certified shape "
                    .. "{ schema_version = 1, game = { game_id = <id> } }"
    end
    if type(cfg.game.game_id) ~= "string" or cfg.game.game_id == "" then
        return nil, "config.game.game_id is required and must be a non-empty "
                    .. "string"
    end
    if cfg.schema_version ~= 1 then
        if cfg.schema_version == nil then
            return nil, "config.schema_version is required (must be 1)"
        end
        return nil, "config.schema_version must be 1 (found "
                    .. tostring(cfg.schema_version) .. ")"
    end
    return true
end

--- Public config-validation tool (developer tooling, no SDK calls). Accepts
--- a config table or a JSON string (decoded like `create`), returns `true`
--- when it matches the certified shape
--- (`{ schema_version = 1, game = { game_id = "..." } }`), or `nil, err`.
--- Unlike `create`, this never touches the runtime or the SDK, so it can be
--- used in editors, CI, or build-time tooling to pre-check a config.
function M.validate_config(config)
    local cfg = config
    if type(config) == "string" then
        cfg = safe_decode(config)
        if cfg == nil then
            return nil, "config JSON is not a valid object"
        end
    end
    return validate_config_shape(cfg)
end

--- Create the SDK from a config JSON string or a config table. The config must
--- use the certified shape: `{ schema_version = 1, game = { game_id = "..." } }`.
--- The legacy top-level `game_id` layout is rejected with an actionable error.
function M.create(config)
    if lifecycle ~= "none" then
        return false, "musterbox.create: already created (state "
                      .. lifecycle .. ")"
    end
    local cfg = config
    if type(config) == "string" then
        cfg = safe_decode(config)
        if cfg == nil then
            return false, "musterbox.create: config JSON is not a valid object"
        end
    end
    local valid, vmsg = validate_config_shape(cfg)
    if not valid then
        return false, "musterbox.create: " .. vmsg
    end
    local json = encode(cfg)
    if use_web then
        local ok_w, err_w = web_async("create", json)
        if not ok_w then
            return false, err_w
        end
        runtime.created_ts = os.clock()
        lifecycle = "created"
        return true
    end
    local ok, _, err = native.create(json)
    if ok then
        runtime.created_ts = os.clock()
        lifecycle = "created"
        local abi = M.check_abi_compatibility()
        if abi and not abi.web and not abi.compatible then
            M._log("warning", "create: " .. abi.message)
        end
    end
    return ok, err
end

--- Start the SDK background runtime.
function M.start()
    if lifecycle == "none" then
        return false, "musterbox.start: runtime not created "
                      .. "(call musterbox.create first)"
    end
    if lifecycle == "destroyed" then
        return false, "musterbox.start: runtime destroyed"
    end
    if lifecycle == "started" then
        return false, "musterbox.start: already started"
    end
    if use_web then
        local result, err_w = web_sync("start")
        if result == nil then
            return false, err_w or "musterbox.start: web start failed"
        end
        lifecycle = "started"
        return true
    end
    local ok, err = native.start()
    if ok then
        lifecycle = "started"
    end
    return ok, err
end

--- Shutdown the SDK runtime. mode: 0 = Graceful (default), 1 = Immediate.
function M.shutdown(mode)
    if lifecycle == "none" then
        return false, "musterbox.shutdown: runtime not created "
                      .. "(call musterbox.create first)"
    end
    if lifecycle == "destroyed" then
        return false, "musterbox.shutdown: runtime destroyed"
    end
    if lifecycle == "stopped" then
        return false, "musterbox.shutdown: already stopped"
    end
    if use_web then
        web_sync("shutdown")
        lifecycle = "stopped"
        return true
    end
    local ok, err = native.shutdown(mode or 0)
    if ok then
        lifecycle = "stopped"
    end
    return ok, err
end

--- Destroy the SDK handle and free owned memory.
function M.destroy()
    if lifecycle == "none" then
        return false, "musterbox.destroy: runtime not created "
                      .. "(call musterbox.create first)"
    end
    if lifecycle == "destroyed" then
        return false, "musterbox.destroy: already destroyed"
    end
    if use_web then
        web_sync("shutdown")
    else
        native.destroy()
    end
    lifecycle = "destroyed"
    return true
end

--- Reset the adapter to a pristine `none` state for collection reload /
--- runtime restart paths. Tears down the SDK runtime if created (existing ABI
--- calls only), clears the event + app-event registries, scheduler state,
--- deferred work, and diagnostics counters. Registered on_error handlers are
--- kept (they are configuration, not session state).
function M.reset()
    if lifecycle == "created" or lifecycle == "started"
       or lifecycle == "stopped" then
        if use_web then
            web_sync("shutdown")
        else
            native.shutdown(0)
            native.destroy()
        end
    end
    lifecycle = "none"
    events = {}
    app_listeners = {}
    scheduler.paused = false
    scheduler.poll_interval_ms = 0
    scheduler.last_poll_ms = 0
    scheduler.now_ms = nil
    scheduler_stats = {
        polls = 0, dispatched = 0, poll_failures = 0, callback_errors = 0,
        last_poll_delta_ms = nil, deferred_runs = 0, coalesced = 0,
        idle_empty_polls = 0, callback_time_total_ms = 0,
        callback_time_max_ms = 0,
    }
    scheduling.drain_cost_ms = 0
    scheduling.idle_empty_polls = 0
    scheduling.effective_interval_ms = nil
    scheduling.adaptive_enabled = false
    scheduling.adaptive_budget_ms = 2
    scheduling.idle_backoff_enabled = false
    scheduling.idle_backoff_ms = 0
    scheduling.priority_tags = {}
    scheduling.coalesce_enabled = false
    scheduling.coalesce_max = 1
    callback_timing = false
    deferred = {}
    deferred_seq = 0
    runtime.created_ts = nil
    runtime.app_events = 0
    runtime.suspend_count = 0
    runtime.resume_count = 0
    runtime.focus_lost_count = 0
    runtime.focus_gained_count = 0
    error_count = 0
    return true
end

-- ── Authentication ─────────────────────────────────────────────────────────

--- Authenticate. Returns session_id (string) or nil + err.
function M.authenticate(identifier, password)
    local g, gerr = guard_created("authenticate")
    if not g then
        return nil, gerr
    end
    if use_web then
        local ok_w, err_w = web_async("authenticate", identifier, password)
        if not ok_w then
            return nil, err_w
        end
        return nil -- result arrives via the async outbox / on("authenticated")
    end
    local auth = encode({ identifier = identifier, password = password })
    local ok, session_id, err = native.authenticate(auth)
    if ok then
        return session_id
    end
    return nil, err
end

--- Log out and clear session/auth state.
function M.logout()
    local g, gerr = guard_created("logout")
    if not g then
        return nil, gerr
    end
    if use_web then
        local ok_w, err_w = web_async("logout")
        if not ok_w then
            return nil, err_w
        end
        return nil
    end
    return native.logout()
end

--- Refresh the stored session near expiry. Returns a table with
--- { refreshed = boolean } or nil + err. On HTML5 the certified facade is
--- asynchronous: this returns nil immediately and the outcome arrives via the
--- "refreshed" event (see on("refreshed")).
function M.refresh_session()
    local g, gerr = guard_created("refresh_session")
    if not g then
        return nil, gerr
    end
    if use_web then
        local ok_w, err_w = web_async("refresh")
        if not ok_w then
            return nil, err_w
        end
        return nil
    end
    local ok, json, err = native.refresh_session()
    if ok then
        return safe_decode(json)
    end
    return nil, err
end

--- Current session status as a table:
--- { authenticated = bool, has_valid_token = bool, game_id = string,
---   session_id = string } or nil + err.
--- On HTML5 the certified facade exposes no session-status query, so the
--- adapter projects the flat shape from the runtime status: `authenticated`
--- (boolean), `session_id` and `game_id` (from the active session). The
--- `has_valid_token` field is native-only and is nil on HTML5.
function M.get_session_status()
    local g, gerr = guard_created("get_session_status")
    if not g then
        return nil, gerr
    end
    if use_web then
        local status = web_sync("get_status")
        if status == nil then
            return nil, "get_session_status: web runtime status unavailable"
        end
        local session = status.session
        return {
            authenticated = status.authenticated == true,
            game_id = (session and session.gameId) or nil,
            session_id = (session and session.sessionId) or nil,
        }
    end
    local ok, json, err = native.get_session_status()
    if ok then
        return safe_decode(json)
    end
    return nil, err
end

-- ── Events ─────────────────────────────────────────────────────────────────

--- Submit a telemetry/game event. Returns event_id (string) or nil + err.
function M.submit_event(kind, payload)
    local g, gerr = guard_created("submit_event")
    if not g then
        return nil, gerr
    end
    local body = payload
    if type(payload) == "table" then
        body = encode(payload)
    end
    if use_web then
        local res, err_w = web_sync("submit_event", kind, body or "")
        if res == nil then
            return nil, err_w
        end
        return res
    end
    local ok, event_id, err = native.submit_event(kind, body or "")
    if ok then
        return event_id
    end
    return nil, err
end

--- Register a callback for an SDK event tag. Callbacks for a tag fire in
--- registration order; a callback registered twice fires once. Returns the
--- callback for convenient chaining / off(). Callbacks receive the event
--- table: { type = tag, timestamp_ms = n, payload = {...} }. Events polled
--- from the native FFI arrive as serde external-tagged objects
--- ({"Lifecycle":{...}}) and are normalized to this flattened model by
--- normalize_event before dispatch.
function M.on(tag, callback)
    if type(tag) ~= "string" or type(callback) ~= "function" then
        return nil, "on(tag, callback): invalid arguments"
    end
    local reg = events[tag]
    if reg == nil then
        reg = { list = {}, present = {} }
        events[tag] = reg
    end
    if not reg.present[callback] then
        reg.present[callback] = true
        reg.list[#reg.list + 1] = callback
    end
    return callback
end

--- Remove a callback for an event tag.
function M.off(tag, callback)
    local reg = events[tag]
    if reg ~= nil then
        for i = 1, #reg.list do
            if reg.list[i] == callback then
                table.remove(reg.list, i)
                reg.present[callback] = nil
                break
            end
        end
    end
end

--- Dispatch a decoded event table to its registered callbacks, in
--- registration order. A throwing callback is isolated and counted.
function M._dispatch_event(event)
    if type(event) ~= "table" then
        return
    end
    local reg = events[event.type]
    if reg == nil then
        return
    end
    local snapshot = {}
    for i = 1, #reg.list do
        snapshot[i] = reg.list[i]
    end
    for i = 1, #snapshot do
        local t0 = callback_timing and os.clock() or 0
        local ok_cb, cb_err = pcall(snapshot[i], event)
        if callback_timing then
            local cost = (os.clock() - t0) * 1000
            scheduler_stats.callback_time_total_ms =
                scheduler_stats.callback_time_total_ms + cost
            if cost > scheduler_stats.callback_time_max_ms then
                scheduler_stats.callback_time_max_ms = cost
            end
        end
        if not ok_cb then
            scheduler_stats.callback_errors =
                scheduler_stats.callback_errors + 1
            M._log("error", "callback error for '" .. tostring(event.type)
                   .. "': " .. tostring(cb_err))
            notify_error(tostring(cb_err), {
                source = "callback",
                event_type = event.type,
            })
        end
    end
end

-- ── Per-frame drain & scheduler ────────────────────────────────────────────
-- Polls the SDK event queue and forwards every event verbatim to registered
-- callbacks. Event payloads are passed through untouched. On native builds the
-- dmExtension::Update hook calls this automatically once per frame; on HTML5
-- builds the game's update() should call musterbox.poll_and_dispatch(). The
-- scheduler never blocks the frame loop: it honors a configurable poll
-- interval, a per-frame event budget, and a pause flag (app suspend/resume).

--- Poll interval in milliseconds; 0 = poll on every call (default).
function M.set_poll_interval_ms(ms)
    if type(ms) ~= "number" or ms < 0 then
        return false, "set_poll_interval_ms(ms): ms must be a number >= 0"
    end
    scheduler.poll_interval_ms = ms
    return true
end

--- Maximum events dispatched per frame (default 64). The rest stay in the
--- SDK queue and are drained on the next frame (lossless).
function M.set_max_events_per_frame(n)
    if type(n) ~= "number" or n < 1 then
        return false, "set_max_events_per_frame(n): n must be a number >= 1"
    end
    scheduler.max_events_per_frame = n
    return true
end

--- Pause/resume the event-drain scheduler. Paused scheduling drops no events;
--- they are drained on resume.
function M.set_scheduler_paused(paused)
    scheduler.paused = paused == true
    return true
end

-- Alias invoked by the native extension's app-lifecycle OnEvent hook.
M._set_scheduler_paused = M.set_scheduler_paused

--- Scheduler observability: polls, dispatched, poll_failures,
--- callback_errors, last_poll_delta_ms (when a monotonic clock and a poll
--- interval are active), deferred/callback/coalescing counters, plus the
--- active scheduler settings.
function M.get_scheduler_stats()
    return {
        polls = scheduler_stats.polls,
        dispatched = scheduler_stats.dispatched,
        poll_failures = scheduler_stats.poll_failures,
        callback_errors = scheduler_stats.callback_errors,
        last_poll_delta_ms = scheduler_stats.last_poll_delta_ms,
        poll_interval_ms = scheduler.poll_interval_ms,
        max_events_per_frame = scheduler.max_events_per_frame,
        paused = scheduler.paused,
        deferred_runs = scheduler_stats.deferred_runs,
        deferred_pending = #deferred,
        coalesced = scheduler_stats.coalesced,
        drain_cost_ms = scheduling.drain_cost_ms,
        effective_interval_ms = scheduling.effective_interval_ms,
        adaptive_enabled = scheduling.adaptive_enabled,
        adaptive_budget_ms = scheduling.adaptive_budget_ms,
        idle_backoff_enabled = scheduling.idle_backoff_enabled,
        idle_backoff_ms = scheduling.idle_backoff_ms,
        idle_empty_polls = scheduling.idle_empty_polls,
        callback_time_total_ms = scheduler_stats.callback_time_total_ms,
        callback_time_max_ms = scheduler_stats.callback_time_max_ms,
    }
end

--- Deferred scheduling: run `callback` on the main thread no earlier than
--- `delay_ms` from now, at the next poll that is due. Deferred callbacks are
--- FIFO (registration order) and share the per-frame event budget, so a single
--- frame can never be flooded. Requires an active runtime and an unpaused
--- scheduler (same gate as event draining). Returns a handle for
--- cancel_deferred.
function M.defer(callback, delay_ms)
    if type(callback) ~= "function" then
        return nil, "defer(callback, delay_ms): invalid arguments"
    end
    delay_ms = delay_ms or 0
    if type(delay_ms) ~= "number" or delay_ms < 0 then
        return nil, "defer(callback, delay_ms): delay_ms must be a number >= 0"
    end
    deferred_seq = deferred_seq + 1
    deferred[#deferred + 1] = {
        id = deferred_seq,
        cb = callback,
        due_ms = mono_now() + delay_ms,
    }
    return deferred_seq
end

--- Cancel a pending deferred callback by its handle (from defer). Returns
--- true if it was still pending.
function M.cancel_deferred(handle)
    for i = #deferred, 1, -1 do
        if deferred[i].id == handle then
            table.remove(deferred, i)
            return true
        end
    end
    return false
end

--- Number of pending deferred callbacks (read-only).
function M.get_pending_deferred()
    return #deferred
end

--- Adaptive polling: when enabled, the adapter measures the real per-poll cost
--- and adjusts the poll interval automatically to stay within `budget_ms` per
--- frame (backing off when the drain exceeds the budget, stepping back down
--- when it comfortably fits). `budget_ms` defaults to 2. Opt-in; takes over the
--- poll interval while enabled.
function M.set_adaptive_polling(enabled, budget_ms)
    if type(enabled) ~= "boolean" then
        return false, "set_adaptive_polling(enabled, budget_ms): "
                      .. "invalid arguments"
    end
    if budget_ms ~= nil then
        if type(budget_ms) ~= "number" or budget_ms <= 0 then
            return false, "set_adaptive_polling: budget_ms must be a number > 0"
        end
        scheduling.adaptive_budget_ms = budget_ms
    end
    scheduling.adaptive_enabled = enabled
    return true
end

--- Idle backoff: after several consecutive polls that returned zero events,
--- raise the effective poll interval to `max_idle_ms` to save CPU on idle
--- frames (mobile/HTML5 battery). Events are never dropped — a poll returns
--- less frequently while the queue is empty. Reset automatically the moment a
--- poll returns events. Opt-in; native Update-hook draining only.
function M.set_idle_backoff(enabled, max_idle_ms)
    if type(enabled) ~= "boolean" then
        return false, "set_idle_backoff(enabled, max_idle_ms): invalid arguments"
    end
    if max_idle_ms ~= nil then
        if type(max_idle_ms) ~= "number" or max_idle_ms <= 0 then
            return false, "set_idle_backoff: max_idle_ms must be a number > 0"
        end
        scheduling.idle_backoff_ms = max_idle_ms
    end
    scheduling.idle_backoff_enabled = enabled
    return true
end

--- Event prioritization: events whose `type` is in `tags` dispatch before all
--- others in a poll batch. Order within each group stays deterministic
--- (batch order). Pass an empty list to clear. Opt-in.
function M.set_priority_tags(tags)
    if type(tags) ~= "table" then
        return false, "set_priority_tags(tags): tags must be a list of strings"
    end
    local t = {}
    for i = 1, #tags do
        if type(tags[i]) ~= "string" then
            return false, "set_priority_tags(tags): all entries must be strings"
        end
        t[tags[i]] = true
    end
    scheduling.priority_tags = t
    return true
end

--- Event coalescing: when enabled, at most `max_per_batch` events of the same
--- type are dispatched per poll batch — the last ones are kept, earlier
--- duplicates are dropped and counted. Deterministic (batch order preserved);
--- opt-in; default off preserves the lossless FIFO guarantee.
function M.set_event_coalescing(enabled, max_per_batch)
    if type(enabled) ~= "boolean" then
        return false, "set_event_coalescing(enabled, max_per_batch): "
                      .. "invalid arguments"
    end
    if max_per_batch ~= nil then
        if type(max_per_batch) ~= "number" or max_per_batch < 1 then
            return false, "set_event_coalescing: max_per_batch must be >= 1"
        end
        scheduling.coalesce_max = max_per_batch
    end
    scheduling.coalesce_enabled = enabled
    return true
end

--- Per-callback timing: when enabled, every callback dispatch is measured with
--- os.clock and accumulated in get_scheduler_stats().callback_time_*. Default
--- off so the hot path pays no timing cost.
function M.set_callback_timing(enabled)
    if type(enabled) ~= "boolean" then
        return false, "set_callback_timing(enabled): invalid arguments"
    end
    callback_timing = enabled
    return true
end

--- Drain pending SDK events and dispatch them to callbacks, honoring the
--- active scheduler settings: poll interval (or adaptive/idle-adjusted
--- interval), priority tags, coalescing, the per-frame budget, and the pause
--- flag. Also runs due deferred callbacks within the same per-frame budget.
--- Returns the number of items dispatched this call (events + deferred
--- callbacks). `now_ms` (monotonic, optional) is supplied by the native Update
--- hook for poll-interval throttling.
function M.poll_and_dispatch(now_ms)
    if lifecycle == "none" or lifecycle == "destroyed" then
        return 0
    end
    if scheduler.paused then
        return 0
    end
    now_ms = now_ms or 0
    local effective_interval = scheduler.poll_interval_ms
    if scheduling.adaptive_enabled or scheduling.idle_backoff_enabled then
        effective_interval = scheduling.effective_interval_ms
                             or scheduler.poll_interval_ms
    end
    if now_ms > 0 and effective_interval > 0 then
        if scheduler.last_poll_ms > 0
           and (now_ms - scheduler.last_poll_ms) < effective_interval then
            return 0
        end
        if scheduler.last_poll_ms > 0 then
            scheduler_stats.last_poll_delta_ms =
                now_ms - scheduler.last_poll_ms
        end
        scheduler.last_poll_ms = now_ms
    end
    local t0 = os.clock()
    local events_json
    local polled = false
    if use_web then
        M._poll_web_outbox()
        local ok_poll, raw = pcall(web_run,
            "MusterBoxWebPlugin.poll_events("
            .. scheduler.max_events_per_frame .. ")")
        if ok_poll and raw ~= nil then
            events_json = raw
            polled = true
        end
    else
        local ok, json, err = native.poll_events(scheduler.max_events_per_frame)
        if ok then
            events_json = json
            polled = true
        end
    end
    scheduler_stats.polls = scheduler_stats.polls + 1
    if not polled then
        scheduler_stats.poll_failures = scheduler_stats.poll_failures + 1
        return 0
    end
    local decoded = safe_decode(events_json)
    if type(decoded) ~= "table" then
        scheduler_stats.poll_failures = scheduler_stats.poll_failures + 1
        return 0
    end
    -- Normalize external-tagged core events (native FFI) into the documented
    -- flattened model before prioritization/dispatch. Already-flattened events
    -- pass through unchanged.
    for i = 1, #decoded do
        decoded[i] = normalize_event(decoded[i])
    end
    local dispatched = 0
    -- Prioritization: dispatch priority-tagged event types before the rest,
    -- preserving deterministic order within each group.
    local priority, rest = decoded, nil
    if next(scheduling.priority_tags) ~= nil then
        priority = {}
        rest = {}
        for i = 1, #decoded do
            local ev = decoded[i]
            if scheduling.priority_tags[ev.type] then
                priority[#priority + 1] = ev
            else
                rest[#rest + 1] = ev
            end
        end
    end
    -- Coalescing: at most coalesce_max of the same type per batch, keeping the
    -- last occurrences (batch order preserved). Opt-in; default off keeps the
    -- lossless FIFO guarantee.
    if scheduling.coalesce_enabled then
        local total = {}
        for i = 1, #priority do
            total[priority[i].type] = (total[priority[i].type] or 0) + 1
        end
        local passed = {}
        local out = {}
        for i = 1, #priority do
            local ev = priority[i]
            local p = (passed[ev.type] or 0) + 1
            passed[ev.type] = p
            if p > total[ev.type] - scheduling.coalesce_max then
                out[#out + 1] = ev
            else
                scheduler_stats.coalesced =
                    scheduler_stats.coalesced + 1
            end
        end
        priority = out
    end
    local function drain(list)
        for i = 1, #list do
            if dispatched >= scheduler.max_events_per_frame then
                return
            end
            M._dispatch_event(list[i])
            dispatched = dispatched + 1
        end
    end
    drain(priority)
    if rest ~= nil then
        drain(rest)
    end
    -- Deferred callbacks share the same per-frame budget, registration order.
    -- Same timebase as defer() so delays are honored exactly.
    if #deferred > 0 then
        local cutoff = mono_now()
        local i = 1
        while i <= #deferred do
            if dispatched >= scheduler.max_events_per_frame then
                break
            end
            if deferred[i].due_ms <= cutoff then
                local item = table.remove(deferred, i)
                scheduler_stats.deferred_runs =
                    scheduler_stats.deferred_runs + 1
                local ok_cb, cb_err = pcall(item.cb)
                if not ok_cb then
                    scheduler_stats.callback_errors =
                        scheduler_stats.callback_errors + 1
                    M._log("error", "deferred callback error: "
                           .. tostring(cb_err))
                    notify_error(tostring(cb_err), {
                        source = "callback",
                        event_type = "deferred",
                    })
                end
                dispatched = dispatched + 1
            else
                i = i + 1
            end
        end
    end
    scheduler_stats.dispatched = scheduler_stats.dispatched + dispatched
    -- Adaptive / idle polling bookkeeping (effective poll interval).
    if scheduling.adaptive_enabled or scheduling.idle_backoff_enabled then
        local cost_ms = (os.clock() - t0) * 1000
        scheduling.drain_cost_ms = cost_ms
        local base = scheduler.poll_interval_ms
        local eff = scheduling.effective_interval_ms or base
        if scheduling.idle_backoff_enabled and dispatched == 0 then
            scheduling.idle_empty_polls =
                scheduling.idle_empty_polls + 1
            if scheduling.idle_empty_polls >= 3 then
                eff = math.max(eff, scheduling.idle_backoff_ms or base)
            end
        else
            scheduling.idle_empty_polls = 0
            eff = base
        end
        if scheduling.adaptive_enabled then
            local budget = scheduling.adaptive_budget_ms
            if cost_ms > budget then
                eff = math.min(eff * 2, 1000)
            elseif eff > base and cost_ms < budget * 0.5 then
                eff = math.max(base, eff * 0.5)
            end
        end
        scheduling.effective_interval_ms = eff
    end
    return dispatched
end

-- Alias kept for the native Update hook contract (called with a now_ms arg).
M._drain = M.poll_and_dispatch

-- Handle one outbox entry: synthesize authenticated/auth-failed/logged-out/
-- refreshed events for async ops and keep the lifecycle state in sync.
local function handle_outbox_entry(entry)
    if not entry.ok then
        local msg = "web op '" .. tostring(entry.op) .. "' failed: "
                    .. tostring(entry.error)
        M._log("error", msg)
        notify_error(msg, { source = "web", op = entry.op })
        if entry.op == "authenticate" then
            M._dispatch_event({
                type = "auth-failed",
                timestamp_ms = os.time() * 1000,
                payload = { error = entry.error },
            })
        elseif entry.op == "create" then
            lifecycle = "none"
        end
        return
    end
    local value = entry.value
    if type(value) == "string" then
        value = safe_decode(value)
    end
    if entry.op == "create" then
        lifecycle = "created"
    elseif entry.op == "authenticate" then
        M._dispatch_event({
            type = "authenticated",
            timestamp_ms = os.time() * 1000,
            payload = value or {},
        })
    elseif entry.op == "logout" then
        M._dispatch_event({
            type = "logged-out",
            timestamp_ms = os.time() * 1000,
            payload = {},
        })
    elseif entry.op == "refresh" then
        M._dispatch_event({
            type = "refreshed",
            timestamp_ms = os.time() * 1000,
            payload = value or {},
        })
    end
end

--- Poll the web backend's async outbox (HTML5 only) and dispatch every
--- pending result. Returns the first drained entry, or nil when empty.
function M._poll_web_outbox()
    if not use_web then
        return nil
    end
    local first
    while true do
        local ok, raw = web_call("poll_result")
        if not ok or raw == nil or raw == "" then
            break
        end
        local entry = safe_decode(raw)
        if entry == nil or type(entry) ~= "table" then
            break
        end
        if first == nil then
            first = entry
        end
        handle_outbox_entry(entry)
    end
    return first
end

-- ── Purchases (JSON relays; native-only on web) ────────────────────────────

--- Purchase pre-flight. request is a table or JSON string.
function M.purchase_request(request)
    if use_web then
        return nil, "purchases are not available on the HTML5 runtime"
    end
    local g, gerr = guard_created("purchase_request")
    if not g then
        return nil, gerr
    end
    local json = request
    if type(request) == "table" then
        json = encode(request)
    end
    local ok, out, err = native.purchase_request(json)
    if ok then
        return safe_decode(out)
    end
    return nil, err
end

--- Single-shot server-side PIN verification. verify is a table or JSON string.
function M.purchase_verify(verify)
    if use_web then
        return nil, "purchases are not available on the HTML5 runtime"
    end
    local g, gerr = guard_created("purchase_verify")
    if not g then
        return nil, gerr
    end
    local json = verify
    if type(verify) == "table" then
        json = encode(verify)
    end
    local ok, out, err = native.purchase_verify(json)
    if ok then
        return safe_decode(out)
    end
    return nil, err
end

--- Best-effort security-event audit report. report is a table or JSON string.
function M.purchase_report(report)
    if use_web then
        return nil, "purchases are not available on the HTML5 runtime"
    end
    local g, gerr = guard_created("purchase_report")
    if not g then
        return nil, gerr
    end
    local json = report
    if type(report) == "table" then
        json = encode(report)
    end
    local ok, out, err = native.purchase_report(json)
    if ok then
        return safe_decode(out)
    end
    return nil, err
end

-- ── Runtime status & diagnostics ───────────────────────────────────────────

--- Current SDK status as a table (lifecycle, session state, queue depths).
function M.get_status()
    if use_web then
        return web_sync("get_status")
    end
    local ok, json, err = native.get_status()
    if ok then
        return safe_decode(json)
    end
    return nil, err
end

--- SDK diagnostics (redacted) as a table.
function M.get_diagnostics()
    if use_web then
        return web_sync("get_diagnostics")
    end
    local ok, json, err = native.get_diagnostics()
    if ok then
        return safe_decode(json)
    end
    return nil, err
end

--- Adapter version string (SemVer).
function M.adapter_version()
    return ADAPTER_VERSION
end

--- Adapter-owned runtime snapshot: lifecycle state, app-event counters,
--- scheduler statistics, pending deferred work, error count, and uptime.
--- This is adapter telemetry only — it never contains SDK-internal data, and
--- is safe to surface in support logs (read-only + redacted, ADR-095).
function M.get_snapshot()
    local now = os.clock()
    local uptime_ms = 0
    if runtime.created_ts ~= nil then
        uptime_ms = (now - runtime.created_ts) * 1000
    end
    return {
        adapter_version = ADAPTER_VERSION,
        runtime = runtime.created_ts ~= nil,
        lifecycle = lifecycle,
        uptime_ms = uptime_ms,
        app_events = runtime.app_events,
        suspend_count = runtime.suspend_count,
        resume_count = runtime.resume_count,
        focus_lost_count = runtime.focus_lost_count,
        focus_gained_count = runtime.focus_gained_count,
        error_count = error_count,
        scheduler = M.get_scheduler_stats(),
        deferred_pending = #deferred,
    }
end

--- Environment integrity check (secure-PIN pre-flight) as a table.
--- Not available on the HTML5 runtime (the certified facade has no
--- checkEnvironmentIntegrity); native builds forward to the C ABI verbatim.
function M.check_environment_integrity()
    if use_web then
        return nil, "check_environment_integrity is not available "
                    .. "on the HTML5 runtime"
    end
    local g, gerr = guard_created("check_environment_integrity")
    if not g then
        return nil, gerr
    end
    local ok, json, err = native.check_environment_integrity()
    if ok then
        return safe_decode(json)
    end
    return nil, err
end

--- Advance the runtime for manual (host-driven) mode. Reserved; the adapter
--- uses threaded mode, so this is exposed for parity only. Returns a result
--- table or nil + err.
function M.tick(max_commands, max_timers, max_elapsed_ms)
    if use_web then
        return nil, "tick is not used on the HTML5 runtime (threaded facade)"
    end
    local g, gerr = guard_created("tick")
    if not g then
        return nil, gerr
    end
    local ok, out, err = native.tick(max_commands or 0, max_timers or 0,
                                     max_elapsed_ms or 0)
    if ok then
        return safe_decode(out)
    end
    return nil, err
end

-- ── Version metadata ───────────────────────────────────────────────────────

-- ABI this adapter was built against: 1.2.0, matching
-- MBX_ABI_VERSION_MAJOR/MINOR/PATCH in include/musterbox_ffi.h.
local EXPECTED_ABI_PACKED = 0x00010200
local EXPECTED_ABI_STRING = "1.2.0"

local function format_abi(packed)
    if type(packed) ~= "number" then
        return tostring(packed)
    end
    local major = math.floor(packed / 0x10000)
    local minor = math.floor((packed % 0x10000) / 0x100)
    local patch = packed % 0x100
    return string.format("%d.%d.%d", major, minor, patch)
end

--- Packed ABI version: (major << 16) | (minor << 8) | patch. Native builds
--- report the C ABI version. On HTML5 there is no C ABI boundary, so this is
--- nil (the certified facade exposes no ABI version).
function M.abi_version()
    if use_web then
        return nil
    end
    return native.abi_version()
end

--- Check the loaded SDK's C ABI against the ABI this adapter was built for
--- (ABI evolution readiness). Returns a read-only diagnostics table:
--- `{ web = true }` on HTML5 (no C ABI boundary); otherwise
--- `{ compatible = bool, adapter_abi = "1.2.0", sdk_abi = packed,
---   message = str }`. A mismatch is a warning, never a hard failure: an
--- older/newer ABI library may still satisfy the relayed symbol contract, so
--- the adapter degrades gracefully instead of crashing (forward/backward
--- compatibility posture, ADR-094/095).
function M.check_abi_compatibility()
    if use_web then
        return { web = true }
    end
    local sdk_abi = native.abi_version()
    local compatible = type(sdk_abi) == "number" and sdk_abi == EXPECTED_ABI_PACKED
    local message
    if compatible then
        message = "SDK ABI matches adapter ABI " .. EXPECTED_ABI_STRING
    elseif type(sdk_abi) == "number" then
        message = "SDK ABI " .. format_abi(sdk_abi) .. " differs from adapter "
                  .. "ABI " .. EXPECTED_ABI_STRING
                  .. "; relayed calls may be incompatible"
    else
        message = "SDK ABI unknown; relayed calls may be incompatible"
    end
    return {
        compatible = compatible,
        adapter_abi = EXPECTED_ABI_STRING,
        sdk_abi = sdk_abi,
        message = message,
    }
end

--- SDK version string, e.g. "1.0.0". On HTML5 this is the certified runtime's
--- `version` field.
function M.sdk_version()
    if use_web then
        local info = web_sync("get_status")
        return info and info.version or ""
    end
    return native.sdk_version()
end

--- Protocol version string, e.g. "1.0". Native builds report the wire protocol
--- version; on HTML5 the certified facade does not expose it, so this is "".
function M.protocol_version()
    if use_web then
        return ""
    end
    return native.protocol_version()
end

-- ── Throwing variants ──────────────────────────────────────────────────────
-- `foo_or_throw(...)` returns the plain result and raises an error with the
-- SDK error message on failure. Useful in bootstrap/setup scripts. On the
-- web backend async operations (authenticate/logout) return nil by design and
-- do not raise.
--
-- The guards raise with `error(msg, 3)` so the reported location is the game
-- call site, exactly as the previous inline `error(msg, 2)` per function did.

-- Raises when a boolean-returning call reports failure; produces no value.
local function raise_on_failure(ok, err)
    if not ok then
        error(err_str(err), 3)
    end
end

-- Raises when an SDK error is present (logout semantics: fail on any error).
local function raise_on_error(err)
    if err ~= nil then
        error(err_str(err), 3)
    end
end

-- Returns `result` or raises when the call failed with a non-nil error.
local function raise_on_async_error(result, err)
    if result == nil and err ~= nil then
        error(err_str(err), 3)
    end
    return result
end

-- Returns `result` or raises when the call returned nil.
local function raise_on_nil(result, err)
    if result == nil then
        error(err_str(err), 3)
    end
    return result
end

M.create_or_throw = function(config)
    local ok, err = M.create(config)
    raise_on_failure(ok, err)
end

M.start_or_throw = function()
    local ok, err = M.start()
    raise_on_failure(ok, err)
end

M.shutdown_or_throw = function(mode)
    local ok, err = M.shutdown(mode)
    raise_on_failure(ok, err)
end

M.authenticate_or_throw = function(identifier, password)
    local session_id, err = M.authenticate(identifier, password)
    return raise_on_async_error(session_id, err)
end

M.logout_or_throw = function()
    local ok, err = M.logout()
    raise_on_error(err)
    return ok
end

M.submit_event_or_throw = function(kind, payload)
    local event_id, err = M.submit_event(kind, payload)
    return raise_on_nil(event_id, err)
end

M.refresh_session_or_throw = function()
    local res, err = M.refresh_session()
    return raise_on_async_error(res, err)
end

M.get_session_status_or_throw = function()
    local res, err = M.get_session_status()
    return raise_on_nil(res, err)
end

M.get_status_or_throw = function()
    local res, err = M.get_status()
    return raise_on_nil(res, err)
end

M.get_diagnostics_or_throw = function()
    local res, err = M.get_diagnostics()
    return raise_on_nil(res, err)
end

M.check_environment_integrity_or_throw = function()
    local res, err = M.check_environment_integrity()
    return raise_on_nil(res, err)
end

M.tick_or_throw = function(max_commands, max_timers, max_elapsed_ms)
    local res, err = M.tick(max_commands, max_timers, max_elapsed_ms)
    return raise_on_nil(res, err)
end

M.purchase_request_or_throw = function(request)
    local res, err = M.purchase_request(request)
    return raise_on_nil(res, err)
end

M.purchase_verify_or_throw = function(verify)
    local res, err = M.purchase_verify(verify)
    return raise_on_nil(res, err)
end

M.purchase_report_or_throw = function(report)
    local res, err = M.purchase_report(report)
    return raise_on_nil(res, err)
end

-- The native extension's lifecycle hooks (DrainEvents / SetSchedulerPaused in
-- src/musterbox_defold.cpp) resolve this module via lua_getglobal(L,
-- "musterbox"). Binding hosts use `local musterbox = require("musterbox")`,
-- which alone never assigns a global, so the hooks would silently no-op. Make
-- the module reachable as a global (pure wiring, ADR-094).
_G.musterbox = M

return M
