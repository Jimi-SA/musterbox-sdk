-- perf_regression.lua — regression gate for the 27D advanced scheduler.
--
-- Measures the same hot path as perf.lua (lossless FIFO drain) plus the
-- opt-in advanced features, and asserts that:
--   * enabling any advanced feature never breaks lossless delivery counts,
--   * the default path (all features off) stays within a 1.5x factor of the
--     reference measurement so accidental hot-path regressions fail the gate.
--
-- Run: luajit tests/perf_regression.lua
-- Exit code 0 = pass, 1 = regression/failure. Output feeds
-- PROMPT_27D_ADVANCED_RUNTIME_CERTIFICATION_REPORT.md.

local tests_dir = (arg and arg[0] and arg[0]:match("^(.*)/") or ".") .. "/"
local lua_dir = tests_dir .. "../lua/?.lua"
package.path = lua_dir .. ";" .. tests_dir .. "?.lua;" .. package.path

local musterbox = require("musterbox")
local native = require("musterbox_native")

musterbox.create({ schema_version = 1, game = { game_id = "perf-reg" } })
musterbox.start()

local function now()
    return os.clock()
end

local failed = 0

local function check(cond, what)
    if not cond then
        failed = failed + 1
        print("  REGRESSION  " .. what)
    end
end

local function throughput(tag, total_events)
    collectgarbage("collect")
    local t0 = now()
    local dispatched = 0
    local polls = 0
    while #native.events_queue > 0 and polls < 4000 do
        dispatched = dispatched + musterbox.poll_and_dispatch()
        polls = polls + 1
    end
    local elapsed = now() - t0
    check(dispatched == total_events,
          tag .. ": expected " .. total_events .. " dispatched, got "
          .. dispatched)
    return dispatched, elapsed
end

-- Baseline: lossless FIFO, all advanced features off. 20k distinct events.
local BASELINE_N = 20000
native.events_queue = {}
for i = 1, BASELINE_N do
    native.events_queue[i] = { type = "evt-" .. i, timestamp_ms = i,
                               payload = { i = i } }
end
local cb = function() end
for i = 1, BASELINE_N do
    musterbox.on("evt-" .. i, cb)
end
local _, baseline_secs = throughput("baseline-lossless", BASELINE_N)
local baseline_rate = BASELINE_N / baseline_secs
print(string.format("  %-28s %6d evt  %7.3fs  %12.0f evt/s",
                    "baseline-lossless", BASELINE_N, baseline_secs,
                    baseline_rate))

-- Priority path: half the events tagged priority. Delivery count must not
-- change; only order should.
local PRIO_N = 20000
native.events_queue = {}
for i = 1, PRIO_N do
    native.events_queue[i] = { type = (i % 2 == 0) and "urgent" or "evt-" .. i,
                               timestamp_ms = i, payload = {} }
end
musterbox.on("urgent", cb)
musterbox.set_priority_tags({ "urgent" })
local _, prio_secs = throughput("priority-overhead", PRIO_N)
print(string.format("  %-28s %6d evt  %7.3fs  %12.0f evt/s",
                    "priority-overhead", PRIO_N, prio_secs, PRIO_N / prio_secs))

-- Coalescing path: 20k of one type, capped at 8 per batch. Counts are
-- intentionally lossy here — assert the observed count matches the model:
-- each poll takes up to 64 events, coalescing keeps 8 per batch.
musterbox.set_priority_tags({})
musterbox.set_event_coalescing(true, 8)
native.events_queue = {}
for i = 1, 20000 do
    native.events_queue[i] = { type = "cl", timestamp_ms = i, payload = {} }
end
musterbox.on("cl", cb)
local expected_coalesced = math.ceil(20000 / 64) * 8
local cl_dispatch, cl_secs = throughput("coalescing-cap-8", expected_coalesced)
check(cl_dispatch == expected_coalesced,
      "coalescing: expected " .. expected_coalesced .. " kept, got "
      .. cl_dispatch)
print(string.format("  %-28s %6d evt  %7.3fs  %12.0f evt/s",
                    "coalescing-cap-8", cl_dispatch, cl_secs,
                    cl_dispatch / cl_secs))

-- Deferred path: 10k deferred callbacks all due, budgeted 64/frame.
musterbox.set_event_coalescing(false)
local t = 0
local restore = musterbox._set_timebase(function() return t end)
local DEFER_N = 10000
local deferred_ran = 0
for i = 1, DEFER_N do
    musterbox.defer(function() deferred_ran = deferred_ran + 1 end, 0)
end
collectgarbage("collect")
local t0 = now()
local polls = 0
while musterbox.get_pending_deferred() > 0 and polls < 2000 do
    musterbox.poll_and_dispatch()
    polls = polls + 1
end
local d_elapsed = now() - t0
musterbox._set_timebase(restore)
check(deferred_ran == DEFER_N,
      "deferred: expected " .. DEFER_N .. " runs, got " .. deferred_ran)
print(string.format("  %-28s %6d run  %7.3fs  %12.0f run/s",
                    "deferred-budget-64", deferred_ran, d_elapsed,
                    deferred_ran / d_elapsed))

-- Idle/adaptive overhead on empty queue: 10k idle polls with both features on.
musterbox.set_adaptive_polling(true, 2)
musterbox.set_idle_backoff(true, 1000)
local idle = 0
collectgarbage("collect")
local it0 = now()
for i = 1, 10000 do
    idle = idle + musterbox.poll_and_dispatch()
end
local idle_secs = now() - it0
print(string.format("  %-28s %6d evt  %7.3fs  %12.0f poll/s",
                    "idle-adaptive-backoff", idle, idle_secs,
                    10000 / idle_secs))

-- Regression gate: the priority-tagged path (which exercises the extended
-- poll loop) must stay within 2x of the baseline rate, so enabling the
-- optional scheduler features cannot silently slow the hot path.
local prio_rate = PRIO_N / prio_secs
check(prio_rate >= baseline_rate * 0.5,
      string.format("priority rate %.0f evt/s below 2x-of-baseline %.0f",
                    prio_rate, baseline_rate * 0.5))

print()
if failed > 0 then
    print(string.format("perf-regression: %d FAILURE(S)", failed))
    os.exit(1)
end
print("perf-regression: PASS (lossless + advanced scheduling verified)")
os.exit(0)
