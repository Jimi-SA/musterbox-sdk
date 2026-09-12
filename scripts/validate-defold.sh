#!/usr/bin/env bash
# validate-defold.sh — Defold adapter doctor / validation gate.
#
# Runs every Defold-relevant gate in one reproducible pass:
#   1. Lua syntax checks (module, harness, samples)
#   2. Native (LuaJIT) suite + HTML5 (stub) suite
#   3. Performance regression harness
#   4. ABI version consistency (adapter <-> workspace <-> FFI header)
#   5. SDK boundary scan (adapter must remain a thin relay)
#
# Usage: validate-defold.sh
#   Exit 0 — all Defold gates pass.
#   Exit 1 — a gate failed.
#   Exit 2 — tooling error (missing luajit, missing files, etc.).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

GREEN='\033[0;32m'
RED='\033[0;31m'
NC='\033[0m'
FAILURES=0

fail() {
    echo -e "${RED}FAIL${NC}: $1" >&2
    FAILURES=$((FAILURES + 1))
}
ok() {
    echo -e "${GREEN}OK${NC}: $1"
}
note() {
    echo "     $1"
}

if ! command -v luajit >/dev/null 2>&1; then
    echo "validate-defold.sh: luajit not found on PATH" >&2
    exit 2
fi

echo "=== Defold adapter validation ==="

# ── 1. Lua syntax checks ────────────────────────────────────────────────────

echo "[1/5] Lua syntax checks"
if luajit -e "assert(loadfile('adapters/defold/lua/musterbox.lua'))" \
    && luajit -e "assert(loadfile('adapters/defold/tests/run_tests.lua'))" \
    && luajit -e "assert(loadfile('adapters/defold/tests/perf_regression.lua'))"; then
    ok "module + harness syntax"
else
    fail "module/harness syntax"
fi
SAMPLES_SYNTAX=0
for f in examples/defold-*/musterbox_*.script; do
    if ! luajit -e "assert(loadfile('$f'))" 2>/dev/null; then
        fail "sample syntax: $f"
        SAMPLES_SYNTAX=1
    fi
done
if [ "$SAMPLES_SYNTAX" = "0" ]; then
    ok "sample scripts syntax"
fi

# ── 2. Adapter test suites ──────────────────────────────────────────────────

echo "[2/5] Adapter test suites"
NATIVE_OUT="$(luajit adapters/defold/tests/run_tests.lua 2>&1)"
NATIVE_RC=$?
NATIVE_TOTAL="$(printf '%s\n' "$NATIVE_OUT" | sed -n 's/^passed=\([0-9]*\) failed=\([0-9]*\) .*/\1 \2/p')"
if [ "$NATIVE_RC" = "0" ]; then
    ok "native suite: $NATIVE_TOTAL (LuaJIT)"
else
    fail "native suite"
    printf '%s\n' "$NATIVE_OUT" | tail -20 >&2
fi
WEB_OUT="$(luajit adapters/defold/tests/run_tests.lua --web 2>&1)"
WEB_RC=$?
WEB_TOTAL="$(printf '%s\n' "$WEB_OUT" | sed -n 's/^passed=\([0-9]*\) failed=\([0-9]*\) .*/\1 \2/p')"
if [ "$WEB_RC" = "0" ]; then
    ok "HTML5 stub suite: $WEB_TOTAL"
else
    fail "HTML5 stub suite"
    printf '%s\n' "$WEB_OUT" | tail -20 >&2
fi

# ── 3. Performance regression ───────────────────────────────────────────────

echo "[3/5] Performance regression"
PERF_OUT="$(luajit adapters/defold/tests/perf_regression.lua 2>&1)"
PERF_RC=$?
if [ "$PERF_RC" = "0" ]; then
    ok "perf regression: PASS"
else
    fail "perf regression"
    printf '%s\n' "$PERF_OUT" | tail -20 >&2
fi

# ── 4. ABI / version consistency ────────────────────────────────────────────

echo "[4/5] ABI and version consistency"
ADAPTER_VERSION="$(sed -n 's/^local ADAPTER_VERSION = "\(.*\)"$/\1/p' \
    adapters/defold/lua/musterbox.lua)"
WORKSPACE_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
if [ -n "$ADAPTER_VERSION" ] && [ "$ADAPTER_VERSION" = "$WORKSPACE_VERSION" ]; then
    ok "adapter version $ADAPTER_VERSION matches workspace $WORKSPACE_VERSION"
else
    fail "adapter version '$ADAPTER_VERSION' vs workspace '$WORKSPACE_VERSION'"
fi
ABI_MAJOR="$(sed -n 's/^#define MBX_ABI_VERSION_MAJOR \([0-9]*\)$/\1/p' \
    adapters/defold/include/musterbox_ffi.h)"
ABI_MINOR="$(sed -n 's/^#define MBX_ABI_VERSION_MINOR \([0-9]*\)$/\1/p' \
    adapters/defold/include/musterbox_ffi.h)"
ABI_PATCH="$(sed -n 's/^#define MBX_ABI_VERSION_PATCH \([0-9]*\)$/\1/p' \
    adapters/defold/include/musterbox_ffi.h)"
if [ "$ABI_MAJOR.$ABI_MINOR.$ABI_PATCH" = "1.2.0" ]; then
    ok "FFI ABI header is 1.2.0"
else
    fail "FFI ABI header is '$ABI_MAJOR.$ABI_MINOR.$ABI_PATCH', expected 1.2.0"
fi
EXPECTED_ABI="$(sed -n 's/^local EXPECTED_ABI_PACKED = 0x\([0-9a-fA-F]*\)$/\1/p' \
    adapters/defold/lua/musterbox.lua)"
if [ -n "$EXPECTED_ABI" ] && [ "$((16#$EXPECTED_ABI))" = "$(((1 << 16) | (2 << 8) | 0))" ]; then
    ok "adapter EXPECTED_ABI_PACKED matches 1.2.0"
else
    fail "adapter EXPECTED_ABI_PACKED missing or not 1.2.0"
fi

# ── 5. SDK boundary scan ────────────────────────────────────────────────────

echo "[5/5] SDK boundary scan"
BOUNDARY_OUT="$(bash scripts/check-sdk-boundaries.sh 2>&1)"
BOUNDARY_RC=$?
if [ "$BOUNDARY_RC" = "0" ]; then
    ok "SDK boundary scan: no violations"
else
    fail "SDK boundary scan"
    printf '%s\n' "$BOUNDARY_OUT" | tail -20 >&2
fi

echo
if [ "$FAILURES" = "0" ]; then
    echo -e "${GREEN}validate-defold.sh: ALL DEFOLD GATES PASS${NC}"
    exit 0
fi
echo -e "${RED}validate-defold.sh: $FAILURES gate(s) failed${NC}" >&2
exit 1
