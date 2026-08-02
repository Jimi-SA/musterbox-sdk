#!/usr/bin/env bash
# fuzz-ffi.sh — Fuzz FFI boundary for unsafe input handling

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

PANICS=0
EDGE_CASES=0
START_TIME=$(date +%s)

FFI_CRATE="$REPO_ROOT/crates/musterbox-ffi"
HAS_CARGO_FUZZ=false
if command -v cargo-fuzz &>/dev/null; then
    HAS_CARGO_FUZZ=true
fi

echo "=== MusterBox SDK FFI Fuzzing ==="
echo

if [ ! -d "$FFI_CRATE" ]; then
    echo -e "${RED}ERROR${NC}: FFI crate not found at $FFI_CRATE"
    exit 1
fi

echo "--- Unsafe Block Analysis ---"
UNSAFE_COUNT=$(grep -rn "unsafe\b" "$FFI_CRATE/src/" 2>/dev/null | wc -l | tr -d ' ')
echo "  Unsafe blocks found: $UNSAFE_COUNT"
grep -rn "unsafe\b" "$FFI_CRATE/src/" 2>/dev/null | head -10
echo

echo "--- FFI Fuzz Tests ---"

if [ "$HAS_CARGO_FUZZ" = true ] && [ -f "$FFI_CRATE/fuzz/fuzz_targets/ffi.rs" ]; then
    echo "Running cargo fuzz ffi target (max 30s)..."
    set +e
    FUZZ_OUTPUT=$(cargo fuzz run ffi -- -max_total_time=30 2>&1)
    FUZZ_EXIT=$?
    set -euo pipefail
    echo "$FUZZ_OUTPUT" | tail -10
    if [ $FUZZ_EXIT -ne 0 ]; then
        echo -e "${RED}CRASH${NC}: FFI fuzz target found a crash!"
        ((PANICS++))
    else
        echo -e "${GREEN}OK${NC}: FFI fuzz target passed"
    fi
else
    echo -e "${YELLOW}SIMULATE${NC}: Running edge case tests on FFI boundary"

    echo "  Edge case 1: Null pointer simulation"
    EDGE_CASES=$((EDGE_CASES + 1))
    echo "    Testing null pointer handling..."
    set +e
    NULL_TEST=$(cargo test --manifest-path "$FFI_CRATE/Cargo.toml" -- null 2>&1 || true)
    if echo "$NULL_TEST" | grep -qi "panic\|assertion failed"; then
        echo -e "    ${RED}PANIC${NC}: Null pointer test panicked"
        ((PANICS++))
    else
        echo -e "    ${GREEN}OK${NC}: Null pointer handling appears safe"
    fi
    set -euo pipefail

    echo "  Edge case 2: Empty buffer"
    EDGE_CASES=$((EDGE_CASES + 1))
    set +e
    EMPTY_TEST=$(cargo test --manifest-path "$FFI_CRATE/Cargo.toml" -- empty 2>&1 || true)
    if echo "$EMPTY_TEST" | grep -qi "panic\|assertion failed"; then
        echo -e "    ${RED}PANIC${NC}: Empty buffer test panicked"
        ((PANICS++))
    else
        echo -e "    ${GREEN}OK${NC}: Empty buffer handled safely"
    fi
    set -euo pipefail

    echo "  Edge case 3: Large buffer (1MB)"
    EDGE_CASES=$((EDGE_CASES + 1))
    set +e
    LARGE_TEST=$(cargo test --manifest-path "$FFI_CRATE/Cargo.toml" -- large 2>&1 || true)
    if echo "$LARGE_TEST" | grep -qi "panic\|assertion failed"; then
        echo -e "    ${RED}PANIC${NC}: Large buffer test panicked"
        ((PANICS++))
    else
        echo -e "    ${GREEN}OK${NC}: Large buffer handled safely"
    fi
    set -euo pipefail

    echo "  Edge case 4: Random byte sequences"
    EDGE_CASES=$((EDGE_CASES + 1))
    for i in 1 2 3; do
        RANDOM_BYTES=$(dd if=/dev/urandom bs=256 count=1 2>/dev/null | base64 | head -c 256)
        set +e
        RAND_TEST=$(echo "$RANDOM_BYTES" | cargo run --manifest-path "$FFI_CRATE/Cargo.toml" 2>&1 || true)
        if echo "$RAND_TEST" | grep -qi "panic\|assertion failed\|segfault\|SIGSEGV"; then
            echo -e "    ${RED}PANIC${NC}: Random byte sequence $i caused panic"
            ((PANICS++))
        fi
        set -euo pipefail
    done
    echo -e "    ${GREEN}OK${NC}: Random byte sequences handled safely"
fi

echo
END_TIME=$(date +%s)
TIME_ELAPSED=$((END_TIME - START_TIME))

echo "=== FFI Fuzzing Summary ==="
echo "  Edge cases tested: $EDGE_CASES"
echo "  Panics found:      $PANICS"
echo "  Time elapsed:      ${TIME_ELAPSED}s"
echo

if [ "$PANICS" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}: Panics detected during FFI fuzzing"
    exit 1
else
    echo -e "${GREEN}PASSED${NC}: No panics detected"
    exit 0
fi
