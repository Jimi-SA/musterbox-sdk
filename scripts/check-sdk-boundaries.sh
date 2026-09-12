#!/usr/bin/env bash
# check-sdk-boundaries.sh — Enforce the Prompt-22D network boundary.
#
# The MusterBox SDK core is the ONLY component allowed to talk to the backend.
# Engine adapters (Godot, Unity), the CLI and the FFI relay business data through
# `musterbox-sdk` / `musterbox-transport`; they never open an HTTP connection,
# never name a backend endpoint path, and never declare an HTTP client crate.
#
# Checks:
#   1. Networking dependency allowlist — every direct HTTP/WS client dependency
#      lives in an approved core crate (transport, e2e, sdk wallet, event-plane
#      websocket, testkit mock servers). Everything else is banned.
#   2. Adapter/CLI/FFI source ban — no HTTP client crate referenced in source
#      and no `http(s)://` URL literals outside comments.
#   3. Unity adapter — no .NET networking (HttpClient/WebSocket/Socket/TcpClient).
#   4. Secure-purchase endpoint knowledge — the backend `pin-session`,
#      `x-secure-session` and `security/events` tokens appear only in SDK core
#      and the approved e2e/testkit harness.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

ERRORS=0

fail() {
    echo -e "${RED}FAIL${NC}: $1"
    ((ERRORS++))
}

pass() {
    echo -e "${GREEN}OK${NC}: $1"
}

# HTTP/WS client crates we treat as "direct backend networking".
NET_CRATES="reqwest|hyper|ureq|surf|isahc|attohttpc|awc|tokio-tungstenite|tungstenite"

echo "=== MusterBox SDK Network Boundary Check ==="
echo

# --- 1. Networking dependency allowlist -------------------------------------
echo "--- 1. Networking dependency allowlist ---"
# Approved direct networking clients per crate. A crate not listed here may
# declare none of the NET_CRATES. (bash 3.2 compatible — no associative arrays.)
net_allowlist() {
    case "$1" in
        musterbox-transport) echo "reqwest" ;;
        musterbox-e2e) echo "reqwest tokio-tungstenite" ;;
        musterbox-sdk) echo "tokio-tungstenite" ;;
        musterbox-event-plane) echo "tokio-tungstenite" ;;
        musterbox-testkit) echo "" ;;
        *) echo "" ;;
    esac
}

for manifest in "$REPO_ROOT"/crates/musterbox-*/Cargo.toml "$REPO_ROOT"/adapters/godot/rust/Cargo.toml "$REPO_ROOT"/adapters/bevy/Cargo.toml; do
    [ -f "$manifest" ] || continue
    crate_dir="$(dirname "$manifest")"
    crate_name="$(basename "$crate_dir")"

    hits="$(grep -E "^\s*(reqwest|hyper|ureq|surf|isahc|attohttpc|awc|tokio-tungstenite|tungstenite)\s*=" "$manifest" 2>/dev/null || true)"
    if [ -z "$hits" ]; then
        pass "$crate_name declares no networking client"
        continue
    fi

    allowed="$(net_allowlist "$crate_name")"
    blocked=""
    while IFS= read -r line; do
        dep="$(printf '%s' "${line%%=*}" | tr -d '[:space:]')"
        if ! echo "$allowed" | tr ' ' '\n' | grep -qx "$dep"; then
            blocked="$blocked $dep"
        fi
    done <<< "$hits"

    if [ -n "$blocked" ]; then
        fail "$crate_name declares banned networking dep(s):$blocked"
    else
        pass "$crate_name networking deps allowed"
    fi
done

# --- 2. Adapter / CLI / FFI source ban ---------------------------------------
echo
echo "--- 2. Adapter / CLI / FFI source ban ---"
for crate_dir in \
    "$REPO_ROOT/adapters/godot/rust" \
    "$REPO_ROOT/adapters/bevy" \
    "$REPO_ROOT/crates/musterbox-cli" \
    "$REPO_ROOT/crates/musterbox-ffi"; do
    [ -d "$crate_dir/src" ] || continue
    crate_name="$(basename "$crate_dir")"

    if grep -rE "\b($NET_CRATES)\b" "$crate_dir/src/" 2>/dev/null | grep -vE "^\S+:[0-9]+:\s*(//|///|//!)" | grep -v "#\[allow"; then
        fail "$crate_name references an HTTP client crate in source"
    else
        pass "$crate_name has no HTTP client references"
    fi

    # Endpoint URL literals outside comments: a URL that names the backend
    # control-plane surface (`api/v1` prefix or a control-plane path) must not
    # appear in engine/relay code — endpoint knowledge lives in SDK core.
    # Loopback and reserved placeholder hosts (`127.0.0.1`, `localhost`,
    # `example.com`) are exempt: they are inert test fixtures or documentation
    # examples and can never reach a real backend.
    endpoint_urls="$(
        grep -rEn "https?://" "$crate_dir/src/" 2>/dev/null \
            | grep -vE "^\S+:[0-9]+:\s*(//|///|//!)" \
            | grep -v "#\[allow" \
            | grep -E "api/v1|/security|/session|/compatibility|/wallet|/health" \
            | grep -vE "https?://[^/]*(127\.0\.0\.1|localhost|example\.com)" || true
    )"
    if [ -n "$endpoint_urls" ]; then
        fail "$crate_name embeds backend endpoint URL literals in source:"
        echo "$endpoint_urls"
    else
        pass "$crate_name has no backend endpoint URL literals"
    fi
done

# Unreal adapter source ban (C++): no backend endpoint paths and no HTTP/WS
# client usage in the adapter sources (the SDK owns all networking, ADR-083).
UNREAL_DIR="$REPO_ROOT/adapters/unreal"
if [ -d "$UNREAL_DIR/Source" ]; then
    if grep -rEn "https?://|api/v1|/security|/session|/compatibility|/wallet|/health|pin-session|x-secure-session" \
        "$UNREAL_DIR/Source" "$UNREAL_DIR/Tests" --include='*.h' --include='*.cpp' --include='*.cs' 2>/dev/null \
        | grep -vE ":\s*(//|///|/\*|\*)" \
        | grep -v "github.com/musterbox"; then
        fail "Unreal adapter embeds backend endpoint literals or HTTP usage in source"
    else
        pass "Unreal adapter has no backend endpoint literals"
    fi
    if grep -rE "FHttpModule|FHttpRequest|WinHTTP|curl|CURL|SocketSubsystem|FWebSocket|TcpClient" \
        "$UNREAL_DIR/Source" --include='*.h' --include='*.cpp' 2>/dev/null \
        | grep -vE ":\s*(//|///|/\*|\*)" ; then
        fail "Unreal adapter references an HTTP/WS client"
    else
        pass "Unreal adapter has no HTTP/WS client references"
    fi
else
    pass "Unreal adapter not present (skipped)"
fi

# --- 3. Unity adapter .NET networking ban ------------------------------------
echo
echo "--- 3. Unity adapter .NET networking ban ---"
UNITY_DIR="$REPO_ROOT/adapters/unity"
if [ -d "$UNITY_DIR" ]; then
    if grep -rE "HttpClient|WebSocket|TcpClient|System\.Net\.Sockets" "$UNITY_DIR" --include='*.cs' 2>/dev/null | grep -v "// " | grep -v "/// "; then
        fail "Unity adapter contains .NET networking"
    else
        pass "Unity adapter has no .NET networking"
    fi
else
    pass "Unity adapter not present (skipped)"
fi

# --- 3b. Cocos adapter ban ----------------------------------------------------
echo
echo "--- 3b. Cocos adapter ban ---"
# The Cocos Creator adapter is a thin TypeScript relay over the certified wasm
# runtime (ADR-090). It must never open a connection, name a backend endpoint,
# touch credential storage, or read cookies/tokens. Scan the adapter sources,
# the demo's project scripts, and the build template (excluding Cocos build
# output under build/, temp/, library/, local/, and the unit test suite — the
# library's own tests/boundary.test.ts deliberately enumerates these tokens as
# negative regexes, so they are enforced there instead).
COCOS_DIR="$REPO_ROOT/adapters/cocos"
if [ -d "$COCOS_DIR" ]; then
    cocos_sources="$(
        rg --files --glob '**/*.ts' --glob '**/*.html' \
            --glob '!**/build/**' --glob '!**/temp/**' --glob '!**/library/**' \
            --glob '!**/local/**' --glob '!**/.git/**' --glob '!**/tests/**' \
            "$COCOS_DIR" 2>/dev/null || true
    )"

    # Endpoint URL literals / purchase tokens outside comments. Only whole
    # comment lines are stripped: stripping any line whose `//` is preceded by
    # `:` would also drop every real URL (e.g. `https://`), silently neutering
    # this check. POSIX classes only (portable across BSD/GNU grep).
    if [ -n "$cocos_sources" ] && \
        rg -n "https?://|api/v1|/security|/session|/compatibility|/wallet|/health|pin-session|x-secure-session" \
            $cocos_sources \
            | grep -vE '^[^:]*:[0-9]+:[[:space:]]*(//|///|/\*|\*|//!)' \
            | grep -v "github.com/musterbox"; then
        fail "Cocos adapter embeds backend endpoint literals or purchase tokens in source"
    else
        pass "Cocos adapter has no backend endpoint literals"
    fi

    # Networking / storage access: fetch, XHR, WebSocket, sendBeacon,
    # window.localStorage/sessionStorage, document.cookie. The config type's
    # 'localStorage'/'sessionStorage' string literals are a passthrough and do
    # not match these access patterns.
    if [ -n "$cocos_sources" ] && \
        rg -n "fetch\s*\(|XMLHttpRequest|new\s+WebSocket|navigator\.sendBeacon|\b(?:local|session)Storage\s*\.|(?:window|globalThis|self)\.(?:local|session)Storage|document\.cookie" \
            $cocos_sources \
            | grep -vE '^[^:]*:[0-9]+:[[:space:]]*(//|///|/\*|\*|//!)'; then
        fail "Cocos adapter references networking or credential storage"
    else
        pass "Cocos adapter has no networking/storage access"
    fi
else
    pass "Cocos adapter not present (skipped)"
fi

# --- 3c. Defold adapter ban ---------------------------------------------------
echo
echo "--- 3c. Defold adapter ban ---"
# The Defold adapter is a thin Lua 5.1 + native-extension relay over the
# certified C ABI (ADR-094), with an HTML5 path through the certified
# window.MusterBoxWeb facade via html5.run. It must never open a connection,
# name a backend endpoint, or touch credential storage. Scan the extension
# sources (excluding the unit test suite, which deliberately enumerates these
# tokens as negative regexes).
DEFOLD_DIR="$REPO_ROOT/adapters/defold"
if [ -d "$DEFOLD_DIR" ]; then
    defold_sources="$(
        rg --files --glob '**/*.lua' --glob '**/*.js' --glob '**/*.cpp' --glob '**/*.h' \
            --glob '!**/.git/**' --glob '!**/tests/**' \
            "$DEFOLD_DIR" 2>/dev/null || true
    )"

    if [ -n "$defold_sources" ] && \
        rg -n "https?://|api/v1|/security|/session|/compatibility|/wallet|/health|pin-session|x-secure-session" \
            $defold_sources \
            | grep -vE '^[^:]*:[0-9]+:[[:space:]]*(//|///|/\*|\*|--)' \
            | grep -v "github.com/musterbox"; then
        fail "Defold adapter embeds backend endpoint literals or purchase tokens in source"
    else
        pass "Defold adapter has no backend endpoint literals"
    fi

    if [ -n "$defold_sources" ] && \
        rg -n "fetch\s*\(|XMLHttpRequest|new\s+WebSocket|navigator\.sendBeacon|\b(?:local|session)Storage\s*\.|(?:window|globalThis|self)\.(?:local|session)Storage|document\.cookie" \
            $defold_sources \
            | grep -vE '^[^:]*:[0-9]+:[[:space:]]*(//|///|/\*|\*|--)'; then
        fail "Defold adapter references networking or credential storage"
    else
        pass "Defold adapter has no networking/storage access"
    fi
else
    pass "Defold adapter not present (skipped)"
fi

# --- 4. Secure-purchase endpoint knowledge -----------------------------------
echo
echo "--- 4. Secure-purchase endpoint knowledge ---"
# The backend paths for the secure-purchase flow must be declared only in the
# SDK core (and the e2e/testkit harnesses that mirror the backend for tests).
# Unit test suites are excluded for the same reason: enforcement tests like
# adapters/cocos/tests/boundary.test.ts enumerate these tokens as the negative
# patterns they assert against.
endpoint_owner_ok() {
    case "$1" in
        musterbox-sdk | musterbox-e2e | musterbox-testkit) return 0 ;;
        *) return 1 ;;
    esac
}

for token in "pin-session" "x-secure-session" "security/events"; do
    files="$(rg -l --glob '!target' --glob '!**/reports/**' --glob '!**/*.md' --glob '!**/tests/**' "$token" "$REPO_ROOT" 2>/dev/null || true)"
    for file in $files; do
        owner="$(basename "$(dirname "$(dirname "$file")")")"
        if ! endpoint_owner_ok "$owner"; then
            fail "endpoint token \"$token\" leaked outside core: $file"
        fi
    done
done
pass "secure-purchase endpoint paths live only in SDK core"

echo
echo "=== Network boundary check complete ==="
echo "  Errors: $ERRORS"

if [ "$ERRORS" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}"
    exit 1
fi

echo -e "${GREEN}PASSED${NC}"
