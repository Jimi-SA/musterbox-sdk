#!/usr/bin/env bash
# check-abi-symbols.sh — Verify every exported C symbol the Unity adapter
# depends on is present in a built libmusterbox_ffi artifact.
#
# The 18 symbols below are the frozen ABI contract (mirrored by
# adapters/unity/Runtime/NativeBindings.cs). Any addition/removal/rename here
# must be reflected on both sides or the ABI gate fails.
#
# Usage: check-abi-symbols.sh [PATH...]
#   With no arguments, checks every artifact under dist/native/.
#   With arguments, checks those files (e.g. target/debug/libmusterbox_ffi.dylib).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

SYMBOLS=(
    musterbox_abi_version
    musterbox_sdk_version
    musterbox_protocol_version
    musterbox_check_environment_integrity
    musterbox_create
    musterbox_start
    musterbox_shutdown
    musterbox_destroy
    musterbox_authenticate
    musterbox_logout
    musterbox_submit_event
    musterbox_poll_event
    musterbox_poll_events
    musterbox_tick
    musterbox_get_status
    musterbox_get_diagnostics
    musterbox_string_free
    musterbox_buffer_free
)

if [ "$#" -gt 0 ]; then
    FILES=("$@")
else
    FILES=()
    while IFS= read -r f; do FILES+=("$f"); done < <(find "$REPO_ROOT/dist/native" -type f 2>/dev/null || true)
fi

TOTAL_MISSING=0
CHECKED=0

for BIN in "${FILES[@]}"; do
    [ -f "$BIN" ] || { echo "SKIP: $BIN (not found)"; continue; }
    CHECKED=$((CHECKED + 1))

    FILETYPE="$(file -b "$BIN" 2>/dev/null || true)"
    case "$FILETYPE" in
        *Mach-O*)
            nm -gU "$BIN" 2>/dev/null | awk '{print $3}' | sed 's/^_//' > /tmp/mbx_syms.$$ ;;
        *ELF*)
            nm -D --defined-only "$BIN" 2>/dev/null | awk '{print $3}' | sed 's/^_//' > /tmp/mbx_syms.$$ ;;
        *archive*)
            nm -g "$BIN" 2>/dev/null | awk '{print $3}' | sed 's/^_//' > /tmp/mbx_syms.$$ ;;
        *MSI*|*PE32*|*DLL*)
            if command -v llvm-nm &>/dev/null; then
                llvm-nm -g "$BIN" 2>/dev/null | awk '{print $3}' | sed 's/^_//' > /tmp/mbx_syms.$$
            elif command -v dumpbin &>/dev/null; then
                dumpbin /exports "$BIN" 2>/dev/null | sed -n 's/^ *[0-9a-fA-F]* *[0-9A-Fa-f]* *\([0-9A-Za-z_]*\)$/\1/p' > /tmp/mbx_syms.$$
            else
                echo "SKIP: $BIN (PE32 without llvm-nm/dumpbin)"
                rm -f /tmp/mbx_syms.$$
                continue
            fi ;;
        *)
            echo "SKIP: $BIN (unsupported type: $FILETYPE)"
            rm -f /tmp/mbx_syms.$$
            continue ;;
    esac

    MISSING=()
    for sym in "${SYMBOLS[@]}"; do
        if ! grep -qx "$sym" /tmp/mbx_syms.$$; then
            MISSING+=("$sym")
        fi
    done
    rm -f /tmp/mbx_syms.$$

    if [ "${#MISSING[@]}" -eq 0 ]; then
        echo "OK:   $BIN (all 18 ABI symbols present)"
    else
        echo "FAIL: $BIN missing: ${MISSING[*]}"
        TOTAL_MISSING=$((TOTAL_MISSING + ${#MISSING[@]}))
    fi
done

echo
echo "=== ABI Symbol Check Summary ==="
echo "  Artifacts checked: $CHECKED"
echo "  Missing symbols:   $TOTAL_MISSING"
echo

if [ "$TOTAL_MISSING" -gt 0 ]; then
    echo "FAILED: ABI contract symbols missing from release artifacts"
    exit 1
fi

echo "PASSED: all artifacts expose the full 18-symbol ABI contract"
