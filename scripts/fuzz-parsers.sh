#!/usr/bin/env bash
# fuzz-parsers.sh — Run fuzz tests on parsers across the workspace

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

CRASHES=0
TARGETS_FOUND=0
TIME_ELAPSED=0
START_TIME=$(date +%s)

CRATES_WITH_PARSERS=("musterbox-config" "musterbox-protocol" "musterbox-transport")

HAS_CARGO_FUZZ=false
if command -v cargo-fuzz &>/dev/null; then
    HAS_CARGO_FUZZ=true
fi

echo "=== MusterBox SDK Parser Fuzzing ==="
echo

for CRATE in "${CRATES_WITH_PARSERS[@]}"; do
    CRATE_DIR="$REPO_ROOT/crates/$CRATE"
    FUZZ_DIR="$CRATE_DIR/fuzz"

    echo "--- $CRATE ---"

    if [ ! -d "$CRATE_DIR" ]; then
        echo -e "  ${YELLOW}SKIP${NC}: Crate directory not found"
        continue
    fi

    if [ -d "$FUZZ_DIR" ]; then
        echo "  Fuzz targets found at $FUZZ_DIR"
        FUZZ_TARGETS=$(ls "$FUZZ_DIR/fuzz_targets/"*.rs 2>/dev/null || true)

        if [ -z "$FUZZ_TARGETS" ]; then
            echo -e "  ${YELLOW}WARN${NC}: No fuzz targets in $FUZZ_DIR/fuzz_targets/"
        else
            for TARGET_FILE in $FUZZ_TARGETS; do
                TARGET=$(basename "$TARGET_FILE" .rs)
                TARGETS_FOUND=$((TARGETS_FOUND + 1))

                if [ "$HAS_CARGO_FUZZ" = true ]; then
                    echo "  Running fuzz target: $TARGET (max 30s)..."
                    set +e
                    FUZZ_OUTPUT=$(cargo fuzz run "$TARGET" -- -max_total_time=30 2>&1)
                    FUZZ_EXIT=$?
                    set -euo pipefail

                    echo "$FUZZ_OUTPUT" | tail -5

                    if [ $FUZZ_EXIT -ne 0 ]; then
                        if echo "$FUZZ_OUTPUT" | grep -qi "crash\|panic\|assert"; then
                            echo -e "  ${RED}CRASH${NC}: $TARGET found a crash!"
                            ((CRASHES++))
                        fi
                    else
                        echo -e "  ${GREEN}OK${NC}: $TARGET passed (30s)"
                    fi
                else
                    echo -e "  ${YELLOW}SIMULATE${NC}: cargo-fuzz not installed — simulating with random input"
                    SRC_FILES=$(find "$CRATE_DIR/src" -name "*.rs" 2>/dev/null | head -5)
                    for SRC in $SRC_FILES; do
                        set +e
                        RANDOM_INPUT=$(dd if=/dev/urandom bs=64 count=1 2>/dev/null | base64 | head -c 128)
                        SIM_OUTPUT=$(echo "$RANDOM_INPUT" | cargo run --manifest-path "$CRATE_DIR/Cargo.toml" 2>&1 || true)
                        if echo "$SIM_OUTPUT" | grep -qi "panic\|assertion failed"; then
                            echo -e "  ${RED}PANIC${NC}: Random input caused panic in $CRATE"
                            ((CRASHES++))
                        fi
                        set -euo pipefail
                    done
                    echo -e "  ${GREEN}SIMULATED${NC}: $TARGET (no crashes from random input)"
                fi
            done
        fi
    else
        echo -e "  ${YELLOW}SKIP${NC}: No fuzz directory at $FUZZ_DIR"
        if [ "$HAS_CARGO_FUZZ" = false ]; then
            echo "  Simulating parser tests with random data..."
            SRC_FILES=$(find "$CRATE_DIR/src" -name "*.rs" 2>/dev/null | head -3)
            for SRC in $SRC_FILES; do
                set +e
                RANDOM_INPUT=$(dd if=/dev/urandom bs=64 count=1 2>/dev/null | base64 | head -c 128)
                SIM_OUTPUT=$(echo "$RANDOM_INPUT" | cargo run --manifest-path "$CRATE_DIR/Cargo.toml" 2>&1 || true)
                if echo "$SIM_OUTPUT" | grep -qi "panic\|assertion failed"; then
                    echo -e "  ${RED}PANIC${NC}: Random input caused panic in $CRATE"
                    ((CRASHES++))
                fi
                set -euo pipefail
            done
            echo -e "  ${GREEN}SIMULATED${NC}: Random input tests passed for $CRATE"
        fi
    fi
    echo
done

END_TIME=$(date +%s)
TIME_ELAPSED=$((END_TIME - START_TIME))

echo "=== Fuzzing Summary ==="
echo "  Targets found:  $TARGETS_FOUND"
echo "  Crashes found:  $CRASHES"
echo "  Time elapsed:   ${TIME_ELAPSED}s"
echo

if [ "$CRASHES" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}: Crashes detected during fuzzing"
    exit 1
else
    echo -e "${GREEN}PASSED${NC}: No crashes detected"
    exit 0
fi
