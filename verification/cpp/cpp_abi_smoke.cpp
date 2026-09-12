// cpp_abi_smoke.cpp — validates the Unreal adapter's C++ binding pattern
// against the real musterbox_ffi ABI (create/start/submit/poll/status/shutdown).
#include "musterbox_ffi.h"

#include <cstdio>
#include <cstring>
#include <string>

static int failures = 0;
#define CHECK(cond, label)                                                      \
    do {                                                                        \
        if (cond) { printf("PASS %s\n", label); }                               \
        else { printf("FAIL %s\n", label); ++failures; }                        \
    } while (0)

static std::string fromBuffer(const MusterBoxBuffer& b) {
    if (b.data == nullptr || b.length == 0) return std::string();
    return std::string(reinterpret_cast<const char*>(b.data), b.length);
}

int main() {
    // ABI gate (the adapter refuses on mismatch).
    const uint32_t abi = musterbox_abi_version();
    CHECK(abi == 0x00010200u, "abi-version");
    CHECK(std::strcmp(musterbox_sdk_version(), "1.0.0") == 0, "sdk-version");
    CHECK(std::strcmp(musterbox_protocol_version(), "1.0") == 0, "protocol-version");

    // Environment integrity (no handle required).
    MusterBoxBuffer integrity{nullptr, 0};
    MusterBoxFfiStatus st = musterbox_check_environment_integrity(&integrity);
    CHECK(st.result == MBX_FFI_OK && integrity.data != nullptr, "check-environment-integrity");
    if (integrity.data != nullptr) musterbox_buffer_free(integrity);

    // Lifecycle.
    const char* config = "{\"schema_version\":1,\"game\":{\"game_id\":\"cpp-smoke\",\"environment\":\"sandbox\"}}";
    MusterBoxSdkHandle* handle = nullptr;
    st = musterbox_create(config, std::strlen(config), &handle);
    CHECK(st.result == MBX_FFI_OK && handle != nullptr, "create");
    if (st.result != MBX_FFI_OK) { printf("create err: %s\n", st.error_message ? st.error_message : "?"); return 1; }

    st = musterbox_start(handle);
    CHECK(st.result == MBX_FFI_OK, "start");

    // Submit event.
    const char* type = "cpp:test";
    const char* payload = "{\"n\":1}";
    MusterBoxString eventId{nullptr, 0};
    st = musterbox_submit_event(handle, type, std::strlen(type),
        reinterpret_cast<const uint8_t*>(payload), std::strlen(payload), &eventId);
    CHECK(st.result == MBX_FFI_OK && eventId.data != nullptr, "submit-event");
    if (eventId.data != nullptr) musterbox_string_free(eventId);

    // Poll (outbox drain — the Unreal Tick loop).
    MusterBoxBuffer evt{nullptr, 0};
    st = musterbox_poll_event(handle, &evt);
    CHECK(st.result == MBX_FFI_OK && evt.data != nullptr && evt.length > 0, "poll-event-nonempty");
    if (evt.data != nullptr) { printf("  event: %.*s\n", (int)evt.length, (const char*)evt.data); musterbox_buffer_free(evt); }

    // Drain the remaining queue (lifecycle events), then an empty poll returns
    // a zero-length buffer (must not be freed).
    int drained = 1;
    do {
        MusterBoxBuffer more{nullptr, 0};
        st = musterbox_poll_event(handle, &more);
        if (st.result != MBX_FFI_OK || more.data == nullptr || more.length == 0) break;
        musterbox_buffer_free(more);
        ++drained;
    } while (true);
    printf("  drained %d events total\n", drained);
    CHECK(drained >= 2, "poll-multiple-events");
    MusterBoxBuffer empty{nullptr, 0};
    st = musterbox_poll_event(handle, &empty);
    CHECK(st.result == MBX_FFI_OK && (empty.data == nullptr || empty.length == 0), "poll-event-empty");

    // Status + diagnostics.
    MusterBoxBuffer status{nullptr, 0};
    st = musterbox_get_status(handle, &status);
    CHECK(st.result == MBX_FFI_OK && status.data != nullptr, "get-status");
    if (status.data != nullptr) { printf("  status: %.*s\n", (int)status.length, (const char*)status.data); musterbox_buffer_free(status); }

    MusterBoxBuffer diag{nullptr, 0};
    st = musterbox_get_diagnostics(handle, &diag);
    CHECK(st.result == MBX_FFI_OK && diag.data != nullptr, "get-diagnostics");
    if (diag.data != nullptr) musterbox_buffer_free(diag);

    // ABI 1.2.0 session/purchase relays. This SDK has no authenticated session,
    // so every call must fail honestly (no fabricated success), and session
    // state must never expose token material (ADR-082).

    MusterBoxBuffer refresh{nullptr, 0};
    st = musterbox_refresh_session(handle, &refresh);
    CHECK(st.result == MBX_FFI_OK && fromBuffer(refresh) == "{\"refreshed\":false}",
        "refresh-session-without-session");
    if (refresh.data != nullptr) { printf("  refresh: %s\n", fromBuffer(refresh).c_str()); musterbox_buffer_free(refresh); }

    MusterBoxBuffer sessionStatus{nullptr, 0};
    st = musterbox_get_session_status(handle, &sessionStatus);
    {
        const std::string s = fromBuffer(sessionStatus);
        CHECK(st.result == MBX_FFI_OK && s.find("\"authenticated\":false") != std::string::npos,
            "session-status-unauthenticated");
        CHECK(s.find("access_token") == std::string::npos &&
              s.find("refresh_token") == std::string::npos, "session-status-no-token-leak");
        printf("  session status: %s\n", s.c_str());
        if (sessionStatus.data != nullptr) musterbox_buffer_free(sessionStatus);
    }

    const char* pinReq = "{\"item_id\":\"crate_of_gold\",\"amount\":9.99,\"purchase_id\":\"smoke-1\"}";
    MusterBoxBuffer pinOut{nullptr, 0};
    st = musterbox_purchase_request(handle, pinReq, std::strlen(pinReq), &pinOut);
    CHECK(st.result == MBX_FFI_ERROR && st.error_message != nullptr &&
          std::strstr(st.error_message, "authenticated") != nullptr,
        "purchase-request-honest-failure");
    if (st.error_message != nullptr) printf("  purchase_request err(code %d): %s\n", st.error_code, st.error_message);
    if (st.error_message != nullptr) musterbox_string_free(MusterBoxString{st.error_message, 0});

    const char* verifyReq = "{\"session_id\":\"s\",\"session_token\":\"t\",\"pin\":\"1234\","
        "\"amount\":9.99,\"destination_address\":\"0xdead\",\"idempotency_key\":\"k\"}";
    MusterBoxBuffer verifyOut{nullptr, 0};
    st = musterbox_purchase_verify(handle, verifyReq, std::strlen(verifyReq), &verifyOut);
    CHECK(st.result == MBX_FFI_ERROR && st.error_message != nullptr &&
          std::strstr(st.error_message, "authenticated") != nullptr,
        "purchase-verify-honest-failure");
    if (st.error_message != nullptr) printf("  purchase_verify err(code %d): %s\n", st.error_code, st.error_message);
    if (st.error_message != nullptr) musterbox_string_free(MusterBoxString{st.error_message, 0});

    const char* reportReq = "{\"event_type\":\"PIN_SUSPICIOUS\",\"details\":{\"hint\":\"smoke\"}}";
    MusterBoxBuffer reportOut{nullptr, 0};
    st = musterbox_purchase_report(handle, reportReq, std::strlen(reportReq), &reportOut);
    CHECK(st.result == MBX_FFI_ERROR && st.error_message != nullptr &&
          std::strstr(st.error_message, "authenticated") != nullptr,
        "purchase-report-honest-failure");
    if (st.error_message != nullptr) printf("  purchase_report err(code %d): %s\n", st.error_code, st.error_message);
    if (st.error_message != nullptr) musterbox_string_free(MusterBoxString{st.error_message, 0});

    // Logout + shutdown + destroy.
    st = musterbox_logout(handle);
    CHECK(st.result == MBX_FFI_OK, "logout");
    st = musterbox_shutdown(handle, 0);
    CHECK(st.result == MBX_FFI_OK, "shutdown");
    musterbox_destroy(handle);
    CHECK(true, "destroy");

    printf("\n%s: %d failure(s)\n", failures == 0 ? "RESULT PASS" : "RESULT FAIL", failures);
    return failures == 0 ? 0 : 1;
}
