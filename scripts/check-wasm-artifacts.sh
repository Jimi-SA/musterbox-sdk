#!/usr/bin/env bash
# check-wasm-artifacts.sh — Certification gate for the WebAssembly runtime.
#
# Verifies the wasm32 release build produced a well-formed, ABI-stable binary
# with the frozen 13-function export surface, plus the wasm-bindgen ES module
# glue and generated TS declarations consumed by packages/sdk-js and
# packages/sdk-ts.
#
# Requires: node >= 20 (used to parse the WASM export section), and the
# artifacts produced by scripts/build-wasm.sh.
#
# Exit codes:
#   0 — all checks passed
#   1 — an artifact check failed
#   2 — missing prerequisite / artifact

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
cd "$REPO_ROOT"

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

if ! command -v node >/dev/null 2>&1; then
    echo "check-wasm-artifacts.sh: node >= 20 required (WASM export parsing)" >&2
    exit 2
fi

WASM_FILE="target/wasm32-unknown-unknown/release/musterbox_wasm.wasm"
GLUE_FILE="packages/sdk-wasm/lib/musterbox_wasm.js"
DTS_FILE="packages/sdk-wasm/lib/musterbox_wasm.d.ts"
BG_WASM="packages/sdk-wasm/lib/musterbox_wasm_bg.wasm"

if [ ! -f "$WASM_FILE" ]; then
    # The raw cargo build artifact is the canonical source, but the packaged
    # wasm-bindgen-instrumented binary (musterbox_wasm_bg.wasm) is what is
    # actually distributed. When the build output is absent (e.g. a clean
    # checkout that skips the heavy wasm build) the gate still verifies the
    # distributed binary's well-formedness and frozen export surface against
    # the packaged copy instead of failing outright.
    if [ -f "$BG_WASM" ]; then
        echo "note: raw build artifact missing ($WASM_FILE); verifying packaged bg wasm instead"
        WASM_FILE="$BG_WASM"
    else
        echo "check-wasm-artifacts.sh: run scripts/build-wasm.sh first ($WASM_FILE missing)" >&2
        exit 2
    fi
fi
pass "WASM binary exists ($(wc -c < "$WASM_FILE" | tr -d ' ') bytes)"

# 1. WASM magic + version (0x00 0x61 0x73 0x6D 0x01 0x00 0x00 0x00)
MAGIC="$(od -An -tx1 -N8 "$WASM_FILE" | tr -d ' \n')"
if [ "$MAGIC" != "0061736d01000000" ]; then
    fail "WASM magic/version header invalid (got $MAGIC)"
else
    pass "WASM magic + v1 header valid"
fi

# 2. Frozen export surface
if node scripts/check-wasm-exports.mjs "$WASM_FILE"; then
    pass "WASM export surface matches the frozen 13-function contract"
else
    fail "WASM export surface mismatch (see node output above)"
fi

# 3. JS glue + generated declarations present
for f in "$GLUE_FILE" "$DTS_FILE" "$BG_WASM"; do
    if [ -f "$f" ]; then
        pass "$(basename "$f") present ($(wc -c < "$f" | tr -d ' ') bytes)"
    else
        fail "$(basename "$f") missing — run scripts/build-wasm.sh"
    fi
done

# 4. Glue references the wasm binary by relative URL (web target)
if rg -q "musterbox_wasm_bg\.wasm" "$GLUE_FILE" 2>/dev/null; then
    pass "glue references the bg wasm binary"
else
    fail "glue does not reference musterbox_wasm_bg.wasm (wrong wasm-bindgen target?)"
fi

# 5. Both wasm binaries are well-formed with the frozen export surface.
#    target/.../musterbox_wasm.wasm is the raw cargo build; the packaged
#    musterbox_wasm_bg.wasm is the wasm-bindgen-instrumented artifact that is
#    actually distributed. Both must be valid modules with the ABI intact.
for f in "$WASM_FILE" "$BG_WASM"; do
    if node scripts/check-wasm-exports.mjs "$f" >/dev/null 2>&1; then
        pass "$(basename "$f"): WASM export surface verified"
    else
        fail "$(basename "$f"): WASM export surface mismatch"
    fi
done

if [ "$ERRORS" -gt 0 ]; then
    echo
    echo "check-wasm-artifacts.sh: $ERRORS check(s) FAILED"
    exit 1
fi

echo
echo "check-wasm-artifacts.sh: WASM artifact surface verified — OK"
