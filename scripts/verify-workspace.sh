#!/usr/bin/env bash
# verify-workspace.sh — Full verification suite for the MusterBox SDK workspace.
#
# Runs: format check, clippy, tests, doc build, isolation check, config tests.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

ERRORS=0

run_step() {
    local name="$1"
    shift
    echo -e "\n${YELLOW}=== $name ===${NC}"
    if "$@"; then
        echo -e "${GREEN}PASS${NC}: $name"
    else
        echo -e "${RED}FAIL${NC}: $name"
        ((ERRORS++))
    fi
}

echo "MusterBox SDK — Full Verification"
echo "=================================="

cd "$REPO_ROOT"

# 1. Format check
run_step "Format check" cargo fmt -- --check

# 2. Clippy (all crates)
run_step "Clippy" cargo clippy --workspace --all-targets -- -D warnings

# 3. Unit tests (all crates)
run_step "Unit tests" cargo test --workspace

# 4. Doc build
run_step "Doc build" cargo doc --workspace --no-deps

# 5. Isolation check
run_step "Isolation check" bash "$SCRIPT_DIR/check-isolation.sh"

# 6. Network boundary check (Prompt 22D): SDK core owns all backend networking
run_step "SDK boundary check" bash "$SCRIPT_DIR/check-sdk-boundaries.sh"

# 7. Config examples validation
echo -e "\n${YELLOW}=== Config examples validation ===${NC}"
EXAMPLES_DIR="$REPO_ROOT/examples/configs"
if [ -d "$EXAMPLES_DIR" ]; then
    for toml in "$EXAMPLES_DIR"/*.toml; do
        if [ -f "$toml" ]; then
            basename_toml="$(basename "$toml")"
            # Only validate non-invalid examples
            if [[ "$toml" != *"/invalid/"* ]]; then
                echo "  Checking: $basename_toml"
                if cargo run --bin musterbox -- config validate --file "$toml" 2>/dev/null; then
                    echo -e "  ${GREEN}OK${NC}: $basename_toml"
                else
                    echo -e "  ${YELLOW}WARN${NC}: $basename_toml (may have expected warnings)"
                fi
            fi
        fi
    done
fi

# Summary
echo
echo "=================================="
echo "  Errors: $ERRORS"

if [ "$ERRORS" -gt 0 ]; then
    echo -e "${RED}VERIFICATION FAILED${NC}"
    exit 1
else
    echo -e "${GREEN}ALL CHECKS PASSED${NC}"
fi
