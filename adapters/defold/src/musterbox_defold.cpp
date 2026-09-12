// musterbox_defold.cpp — Defold native-extension bridge for the MusterBox SDK.
//
// Thin adapter (ADR-094): lifecycle + raw FFI relay only. The native module
// `musterbox_native` exposes one Lua function per C ABI call; every operational
// request terminates inside the certified SDK through the 23-symbol C ABI
// (include/musterbox_ffi.h, ABI 1.2.0).
//
// The idiomatic `musterbox.*` API (create/start/authenticate/on/off/...) lives
// in lua/musterbox.lua, which wraps this module. Event forwarding (poll +
// decode + callback dispatch) is owned by that Lua layer; the native side only
// provides `musterbox_native.poll_events()` and a per-frame drain hook that
// calls back into Lua.
//
// Threading: the SDK runs its own background runtime after musterbox_start.
// All FFI calls from this adapter happen on the main (game) thread; the event
// queue is drained once per frame in the dmExtension::Update hook.

#include "musterbox_defold.h"

#include <string.h>

// Monotonic clock for poll-latency measurement. Defold provides
// dmTime::GetMonotonicTime() (dmsdk/dlib/time.h, microseconds). The
// emscripten path uses the browser's performance.now() clock.
#if defined(__EMSCRIPTEN__)
#include <emscripten/emscripten.h>
#else
#if defined(__has_include)
#if __has_include(<dmsdk/dlib/time.h>)
#define MUSTERBOX_DEFOLD_HAS_TIME_H 1
#include <dmsdk/dlib/time.h>
#endif
#endif
#endif

namespace musterbox_time {

// Returns a monotonic millisecond timestamp, or 0 when the platform clock is
// unavailable. Used only for adapter scheduler latency measurement.
uint64_t NowMonotonicMs() {
#if defined(__EMSCRIPTEN__)
    return (uint64_t)(emscripten_get_now() * 1000.0);
#elif defined(MUSTERBOX_DEFOLD_HAS_TIME_H)
    return (uint64_t)(dmTime::GetMonotonicTime() / 1000);
#else
    return 0;
#endif
}

} // namespace musterbox_time

// HTML5 builds have no wasm32 C ABI library: the Lua module routes through the
// certified JS facade (js/musterbox_web.js) via the `html5` module instead.
// The native module is registered as a no-op stub so the extension links and
// the dmExtension lifecycle still runs.
#ifdef __EMSCRIPTEN__
#define MUSTERBOX_DEFOLD_WEB_ONLY 1
#endif

namespace {

const char* MODULE_NAME = "musterbox_native";
const char* LIB_NAME = "MusterBox";

#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
MusterBoxSdkHandle* g_handle = 0;
#endif

// ── Raw FFI relay functions (native builds only) ───────────────────────────
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY

// Status → Lua: returns (ok, result, err). ok = bool, result = value or nil,
// err = message string or nil.
void PushResult(lua_State* L, const MusterBoxFfiStatus& status,
                void (*push_result)(lua_State*)) {
    if (status.result == MBX_FFI_OK) {
        lua_pushboolean(L, 1);
        push_result(L);
        lua_pushnil(L);
    } else {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, status.error_message ? status.error_message
                                               : "MusterBox error");
    }
    if (status.error_message != 0) {
        musterbox_string_free(MusterBoxString{status.error_message, 0});
    }
}

// Push an owned MusterBoxString as a Lua string (or nil), then free it.
void PushStringResult(lua_State* L, const MusterBoxString& s) {
    if (s.data != 0) {
        lua_pushlstring(L, s.data, s.length);
        musterbox_string_free(s);
    } else {
        lua_pushnil(L);
    }
}

// Push an owned MusterBoxBuffer as a Lua string, then free it.
void PushBufferResult(lua_State* L, const MusterBoxBuffer& b) {
    if (b.data != 0) {
        lua_pushlstring(L, reinterpret_cast<const char*>(b.data), b.length);
        musterbox_buffer_free(b);
    } else {
        lua_pushstring(L, "");
    }
}

int lua_create(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    size_t len = 0;
    const char* config = luaL_checklstring(L, 1, &len);
    MusterBoxSdkHandle* handle = 0;
    MusterBoxFfiStatus status = musterbox_create(config, len, &handle);
    if (status.result == MBX_FFI_OK && handle != 0) {
        if (g_handle != 0) {
            musterbox_destroy(g_handle);
        }
        g_handle = handle;
        lua_pushboolean(L, 1);
        lua_pushnil(L);
        lua_pushnil(L);
    } else {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, status.error_message ? status.error_message
                                               : "create failed");
    }
    if (status.error_message != 0) {
        musterbox_string_free(MusterBoxString{status.error_message, 0});
    }
    return 3;
}

// Call a void-result FFI function; returns (ok, err).
int lua_call_void(lua_State* L, MusterBoxFfiStatus (*fn)(MusterBoxSdkHandle*)) {
    DM_LUA_STACK_CHECK(L, 2);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushstring(L, "MusterBox not created");
        return 2;
    }
    MusterBoxFfiStatus status = fn(g_handle);
    if (status.result == MBX_FFI_OK) {
        lua_pushboolean(L, 1);
        lua_pushnil(L);
    } else {
        lua_pushboolean(L, 0);
        lua_pushstring(L, status.error_message ? status.error_message
                                               : "operation failed");
    }
    if (status.error_message != 0) {
        musterbox_string_free(MusterBoxString{status.error_message, 0});
    }
    return 2;
}

int lua_start(lua_State* L) { return lua_call_void(L, musterbox_start); }
int lua_logout(lua_State* L) { return lua_call_void(L, musterbox_logout); }

int lua_shutdown(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 2);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushstring(L, "MusterBox not created");
        return 2;
    }
    uint32_t mode = (uint32_t)luaL_optinteger(L, 1, 0);
    MusterBoxFfiStatus status = musterbox_shutdown(g_handle, mode);
    if (status.result == MBX_FFI_OK) {
        lua_pushboolean(L, 1);
        lua_pushnil(L);
    } else {
        lua_pushboolean(L, 0);
        lua_pushstring(L, status.error_message ? status.error_message
                                               : "shutdown failed");
    }
    if (status.error_message != 0) {
        musterbox_string_free(MusterBoxString{status.error_message, 0});
    }
    return 2;
}

int lua_destroy(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 0);
    if (g_handle != 0) {
        musterbox_destroy(g_handle);
        g_handle = 0;
    }
    return 0;
}

// Call a function that writes one MusterBoxBuffer out-param; returns (ok, json, err).
int lua_call_buffer(lua_State* L, MusterBoxFfiStatus (*fn)(MusterBoxSdkHandle*,
                                                           MusterBoxBuffer*)) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    MusterBoxBuffer buf;
    memset(&buf, 0, sizeof(buf));
    MusterBoxFfiStatus status = fn(g_handle, &buf);
    PushResult(L, status, [&](lua_State* Ls) { PushBufferResult(Ls, buf); });
    return 3;
}

int lua_refresh_session(lua_State* L) {
    return lua_call_buffer(L, musterbox_refresh_session);
}
int lua_get_session_status(lua_State* L) {
    return lua_call_buffer(L, musterbox_get_session_status);
}
int lua_get_status(lua_State* L) {
    return lua_call_buffer(L, musterbox_get_status);
}
int lua_get_diagnostics(lua_State* L) {
    return lua_call_buffer(L, musterbox_get_diagnostics);
}
int lua_poll_events(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    uint32_t max_events = (uint32_t)luaL_optinteger(L, 1, 64);
    MusterBoxBuffer buf;
    memset(&buf, 0, sizeof(buf));
    MusterBoxFfiStatus status = musterbox_poll_events(g_handle, max_events, &buf);
    PushResult(L, status, [&](lua_State* Ls) { PushBufferResult(Ls, buf); });
    return 3;
}

// Call a function that reads one JSON string in and writes one buffer out.
int lua_call_json_buffer(lua_State* L,
                         MusterBoxFfiStatus (*fn)(MusterBoxSdkHandle*, const char*,
                                                  size_t, MusterBoxBuffer*)) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    size_t len = 0;
    const char* json = luaL_checklstring(L, 1, &len);
    MusterBoxBuffer buf;
    memset(&buf, 0, sizeof(buf));
    MusterBoxFfiStatus status = fn(g_handle, json, len, &buf);
    PushResult(L, status, [&](lua_State* Ls) { PushBufferResult(Ls, buf); });
    return 3;
}

int lua_purchase_request(lua_State* L) {
    return lua_call_json_buffer(L, musterbox_purchase_request);
}
int lua_purchase_verify(lua_State* L) {
    return lua_call_json_buffer(L, musterbox_purchase_verify);
}
int lua_purchase_report(lua_State* L) {
    return lua_call_json_buffer(L, musterbox_purchase_report);
}

int lua_authenticate(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    size_t len = 0;
    const char* auth_json = luaL_checklstring(L, 1, &len);
    MusterBoxString session_id;
    memset(&session_id, 0, sizeof(session_id));
    MusterBoxFfiStatus status = musterbox_authenticate(g_handle, auth_json, len,
                                                       &session_id);
    PushResult(L, status, [&](lua_State* Ls) { PushStringResult(Ls, session_id); });
    return 3;
}

int lua_submit_event(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    size_t kind_len = 0, payload_len = 0;
    const char* kind = luaL_checklstring(L, 1, &kind_len);
    const uint8_t* payload = 0;
    if (lua_isstring(L, 2)) {
        payload = reinterpret_cast<const uint8_t*>(
            luaL_checklstring(L, 2, &payload_len));
    }
    MusterBoxString event_id;
    memset(&event_id, 0, sizeof(event_id));
    MusterBoxFfiStatus status =
        musterbox_submit_event(g_handle, kind, kind_len, payload, payload_len,
                               &event_id);
    PushResult(L, status, [&](lua_State* Ls) { PushStringResult(Ls, event_id); });
    return 3;
}

int lua_tick(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    if (g_handle == 0) {
        lua_pushboolean(L, 0);
        lua_pushnil(L);
        lua_pushstring(L, "MusterBox not created");
        return 3;
    }
    uint32_t max_commands = (uint32_t)luaL_optinteger(L, 1, 0);
    uint32_t max_timers = (uint32_t)luaL_optinteger(L, 2, 0);
    uint32_t max_elapsed_ms = (uint32_t)luaL_optinteger(L, 3, 0);
    MusterBoxBuffer buf;
    memset(&buf, 0, sizeof(buf));
    MusterBoxFfiStatus status =
        musterbox_tick(g_handle, max_commands, max_timers, max_elapsed_ms, &buf);
    PushResult(L, status, [&](lua_State* Ls) { PushBufferResult(Ls, buf); });
    return 3;
}

int lua_check_environment_integrity(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    MusterBoxBuffer buf;
    memset(&buf, 0, sizeof(buf));
    MusterBoxFfiStatus status = musterbox_check_environment_integrity(&buf);
    PushResult(L, status, [&](lua_State* Ls) { PushBufferResult(Ls, buf); });
    return 3;
}

int lua_abi_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    lua_pushinteger(L, (lua_Integer)musterbox_abi_version());
    return 1;
}

int lua_sdk_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    const char* v = musterbox_sdk_version();
    lua_pushstring(L, v ? v : "");
    return 1;
}

int lua_protocol_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    const char* v = musterbox_protocol_version();
    lua_pushstring(L, v ? v : "");
    return 1;
}

#endif // !MUSTERBOX_DEFOLD_WEB_ONLY

// ── HTML5 stubs ─────────────────────────────────────────────────────────────
// No wasm32 C ABI library exists; every operational request is answered on the
// web runtime by the JS facade (via the Lua layer's `html5.run` path). These
// stubs keep the extension linkable and the module present so the idiomatic
// `musterbox.*` API can detect the backend and route accordingly.
#ifdef MUSTERBOX_DEFOLD_WEB_ONLY

const char* WEB_ONLY_MSG = "not available on the HTML5 runtime";

int lua_web_unavailable(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 2);
    lua_pushboolean(L, 0);
    lua_pushstring(L, WEB_ONLY_MSG);
    return 2;
}

int lua_web_unavailable3(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 3);
    lua_pushboolean(L, 0);
    lua_pushnil(L);
    lua_pushstring(L, WEB_ONLY_MSG);
    return 3;
}

int lua_web_abi_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    lua_pushinteger(L, 0);
    return 1;
}

int lua_web_sdk_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    lua_pushstring(L, "");
    return 1;
}

int lua_web_protocol_version(lua_State* L) {
    DM_LUA_STACK_CHECK(L, 1);
    lua_pushstring(L, "");
    return 1;
}

#endif // MUSTERBOX_DEFOLD_WEB_ONLY

// ── Lua module registration ────────────────────────────────────────────────

#ifdef MUSTERBOX_DEFOLD_WEB_ONLY
const luaL_Reg Module_methods[] = {
    {"create", lua_web_unavailable3},
    {"start", lua_web_unavailable},
    {"shutdown", lua_web_unavailable},
    {"destroy", lua_web_unavailable},
    {"authenticate", lua_web_unavailable3},
    {"logout", lua_web_unavailable},
    {"refresh_session", lua_web_unavailable3},
    {"get_session_status", lua_web_unavailable3},
    {"submit_event", lua_web_unavailable3},
    {"poll_events", lua_web_unavailable3},
    {"tick", lua_web_unavailable3},
    {"purchase_request", lua_web_unavailable3},
    {"purchase_verify", lua_web_unavailable3},
    {"purchase_report", lua_web_unavailable3},
    {"get_status", lua_web_unavailable3},
    {"get_diagnostics", lua_web_unavailable3},
    {"check_environment_integrity", lua_web_unavailable3},
    {"abi_version", lua_web_abi_version},
    {"sdk_version", lua_web_sdk_version},
    {"protocol_version", lua_web_protocol_version},
    {0, 0},
};
#else
const luaL_Reg Module_methods[] = {
    {"create", lua_create},
    {"start", lua_start},
    {"shutdown", lua_shutdown},
    {"destroy", lua_destroy},
    {"authenticate", lua_authenticate},
    {"logout", lua_logout},
    {"refresh_session", lua_refresh_session},
    {"get_session_status", lua_get_session_status},
    {"submit_event", lua_submit_event},
    {"poll_events", lua_poll_events},
    {"tick", lua_tick},
    {"purchase_request", lua_purchase_request},
    {"purchase_verify", lua_purchase_verify},
    {"purchase_report", lua_purchase_report},
    {"get_status", lua_get_status},
    {"get_diagnostics", lua_get_diagnostics},
    {"check_environment_integrity", lua_check_environment_integrity},
    {"abi_version", lua_abi_version},
    {"sdk_version", lua_sdk_version},
    {"protocol_version", lua_protocol_version},
    {0, 0},
};
#endif

void LuaInit(lua_State* L) {
    int top = lua_gettop(L);
    luaL_register(L, MODULE_NAME, Module_methods);
    lua_pop(L, 1);
    assert(top == lua_gettop(L));
}

// ── Per-frame event drain → Lua `musterbox._drain()` ───────────────────────
//
// The Lua module owns decode + callback dispatch (callback bridging is an
// adapter responsibility). This hook just invokes it once per frame. The
// optional `now_ms` argument lets the Lua scheduler measure poll latency; a
// value of 0 means "no timestamp supplied".
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
void DrainEvents(lua_State* L, uint64_t now_ms) {
    if (g_handle == 0) {
        return;
    }
    lua_getglobal(L, "musterbox");
    if (lua_istable(L, -1)) {
        lua_getfield(L, -1, "_drain");
        if (lua_isfunction(L, -1)) {
            lua_pushinteger(L, (lua_Integer)now_ms);
            lua_call(L, 1, 0);
        } else {
            lua_pop(L, 1);
        }
    }
    lua_pop(L, 1);
}
#endif // !MUSTERBOX_DEFOLD_WEB_ONLY

// ── App lifecycle → Lua scheduler pause/resume ─────────────────────────────
// The adapter only pauses/resumes its own event-drain scheduler; no SDK ABI
// call is invented and SDK runtime state stays SDK-owned (ADR-094).
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
void SetSchedulerPaused(lua_State* L, bool paused) {
    if (L == 0) {
        return;
    }
    lua_getglobal(L, "musterbox");
    if (lua_istable(L, -1)) {
        lua_getfield(L, -1, "_set_scheduler_paused");
        if (lua_isfunction(L, -1)) {
            lua_pushboolean(L, paused ? 1 : 0);
            lua_call(L, 1, 0);
        } else {
            lua_pop(L, 1);
        }
    }
    lua_pop(L, 1);
}
#endif // !MUSTERBOX_DEFOLD_WEB_ONLY

// Notify the Lua adapter of a distinct lifecycle transition ("suspended" or
// "resumed") so game code can observe app state through on_app_event without
// touching SDK state. Best-effort: if the module is not on the stack yet the
// call is skipped (the engine dispatches AppState events before/around
// initialization).
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
void NotifyLifecycle(lua_State* L, const char* kind) {
    if (L == 0) {
        return;
    }
    lua_getglobal(L, "musterbox");
    if (lua_istable(L, -1)) {
        lua_getfield(L, -1, "_notify_lifecycle");
        if (lua_isfunction(L, -1)) {
            lua_pushstring(L, kind);
            lua_call(L, 1, 0);
        } else {
            lua_pop(L, 1);
        }
    }
    lua_pop(L, 1);
}
#endif // !MUSTERBOX_DEFOLD_WEB_ONLY

// ── dmExtension lifecycle ───────────────────────────────────────────────────

dmExtension::Result AppInitializeMusterBox(dmExtension::AppParams* params) {
    return dmExtension::RESULT_OK;
}

dmExtension::Result AppFinalizeMusterBox(dmExtension::AppParams* params) {
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
    if (g_handle != 0) {
        musterbox_shutdown(g_handle, 0);
        musterbox_destroy(g_handle);
        g_handle = 0;
    }
#endif
    return dmExtension::RESULT_OK;
}

dmExtension::Result InitializeMusterBox(dmExtension::Params* params) {
    LuaInit(params->m_L);
    return dmExtension::RESULT_OK;
}

dmExtension::Result UpdateMusterBox(dmExtension::Params* params) {
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
    DrainEvents(params->m_L, musterbox_time::NowMonotonicMs());
#endif
    return dmExtension::RESULT_OK;
}

// App lifecycle events: DEACTIVATEAPP/ICONIFYAPP pause the adapter drain
// scheduler; ACTIVATEAPP/DEICONIFYAPP resume it and drain once immediately so
// events queued while suspended are delivered on the first frame after resume.
void OnEventMusterBox(dmExtension::Params* params, const dmExtension::Event* event) {
#ifndef MUSTERBOX_DEFOLD_WEB_ONLY
    if (event == 0) {
        return;
    }
    lua_State* L = params ? params->m_L : 0;
    switch (event->m_Event) {
        case EXTENSION_EVENT_ID_DEACTIVATEAPP:
        case EXTENSION_EVENT_ID_ICONIFYAPP:
            SetSchedulerPaused(L, true);
            NotifyLifecycle(L, "suspended");
            break;
        case EXTENSION_EVENT_ID_ACTIVATEAPP:
        case EXTENSION_EVENT_ID_DEICONIFYAPP:
            SetSchedulerPaused(L, false);
            NotifyLifecycle(L, "resumed");
            DrainEvents(L, musterbox_time::NowMonotonicMs());
            break;
        default:
            break;
    }
#endif
}

dmExtension::Result FinalizeMusterBox(dmExtension::Params* params) {
    return dmExtension::RESULT_OK;
}

} // namespace

DM_DECLARE_EXTENSION(MusterBox, LIB_NAME, AppInitializeMusterBox,
                     AppFinalizeMusterBox, InitializeMusterBox, UpdateMusterBox,
                     OnEventMusterBox, FinalizeMusterBox)
