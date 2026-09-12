-- perf.lua — performance micro-harness for the MusterBox Defold adapter.
--
-- Measures, on the native stub backend (LuaJIT 2.1):
--   * event dispatch throughput (events/sec through poll_and_dispatch)
--   * per-poll overhead
--   * callback fan-out cost (1 event -> N listeners)
--   * large-queue drain cost (respecting max_events_per_frame)
--
-- The stub backend models the C ABI JSON cost; real FFI numbers differ but
-- relative adapter overhead is what this isolates. Run: luajit tests/perf.lua
-- Exit code 0. Output feeds PROMPT_27B_RUNTIME_CERTIFICATION_REPORT.md.

local tests_dir = (arg and arg[0] and arg[0]:match("^(.*)/") or ".") .. "/"
local lua_dir = tests_dir .. "../lua/?.lua"
package.path = lua_dir .. ";" .. tests_dir .. "?.lua;" .. package.path

local musterbox = require("musterbox")
local native = require("musterbox_native")

musterbox.create({ schema_version = 1, game = { game_id = "perf" } })
musterbox.start()

local function now()
    return os.clock()
end

local results = {}

local function measure(name, fn)
    collectgarbage("collect")
    local t0 = now()
    local n = fn()
    local elapsed = now() - t0
    results[name] = { events = n, seconds = elapsed,
                      rate = elapsed > 0 and (n / elapsed) or 0 }
end

-- 1. Dispatch throughput: one callback per distinct tag, many events.
measure("dispatch-throughput", function()
    local total = 0
    native.events_queue = {}
    for i = 1, 20000 do
        native.events_queue[i] = { type = "evt-" .. i,
                                   timestamp_ms = i, payload = { i = i } }
    end
    local seen = 0
    local cb = function() seen = seen + 1 end
    for i = 1, 20000 do
        musterbox.on("evt-" .. i, cb)
    end
    local polls = 0
    while #native.events_queue > 0 and polls < 400 do
        total = total + musterbox.poll_and_dispatch()
        polls = polls + 1
    end
    return total
end)

-- 2. Single-tag fan-out: 1 event -> 100 listeners.
measure("fanout-1-to-100", function()
    local n = 0
    native.events_queue = {}
    for i = 1, 100 do
        native.events_queue[i] = { type = "fan", timestamp_ms = i,
                                   payload = {} }
    end
    local cb = function() n = n + 1 end
    for i = 1, 100 do
        musterbox.on("fan", cb)
    end
    local dispatched = 0
    while #native.events_queue > 0 do
        dispatched = dispatched + musterbox.poll_and_dispatch()
    end
    return dispatched * 100
end)

-- 3. Frame-budget drain: 50k queue, max 64/frame.
measure("frame-budget-64-50k", function()
    native.events_queue = {}
    for i = 1, 50000 do
        native.events_queue[i] = { type = "t", timestamp_ms = i, payload = {} }
    end
    musterbox.on("t", function() end)
    local dispatched = 0
    local polls = 0
    while #native.events_queue > 0 and polls < 2000 do
        dispatched = dispatched + musterbox.poll_and_dispatch()
        polls = polls + 1
    end
    return dispatched
end)

-- 4. Poll overhead with an empty queue (idle frame cost).
measure("idle-poll-empty", function()
    local dispatched = 0
    for i = 1, 10000 do
        dispatched = dispatched + musterbox.poll_and_dispatch()
    end
    return dispatched
end)

print("=== MusterBox Defold adapter perf (native stub, LuaJIT) ===")
for name, r in pairs(results) do
    print(string.format("  %-24s %8d events  %7.3fs  %12.0f evt/s",
                        name, r.events, r.seconds, r.rate))
end

local total_events = 0
for name, r in pairs(results) do total_events = total_events + r.events end
local total_time = 0
for name, r in pairs(results) do total_time = total_time + r.seconds end
print(string.format("  TOTAL                     %8d events  %7.3fs  %12.0f evt/s",
                    total_events, total_time,
                    total_time > 0 and (total_events / total_time) or 0))
os.exit(0)
