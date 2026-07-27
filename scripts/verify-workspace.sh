#!/usr/bin/env bash
# verify-workspace.sh — Run the full SDK verification suite.
#
# This script runs formatting, compilation, clippy, tests, docs,
# dependency checks, and isolation checks.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

cd "$ROOT_DIR"

FAILED=0

run_check() {
    local name="$1"
    shift
    echo ""
    echo "━━━ $name ━━━"
    if "$@"; then
        echo "✅ $name: PASSED"
    else
        echo "❌ $name: FAILED"
        FAILED=$((FAILED + 1))
    fi
}

echo "MusterBox SDK — Workspace Verification"
echo "Root: $ROOT_DIR"
echo "Date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"

run_check "Formatting" cargo fmt --all -- --check
run_check "Compilation" cargo check --workspace --all-targets
run_check "Clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings
run_check "Tests" cargo test --workspace --all-features
run_check "Documentation" cargo doc --workspace --no-deps
run_check "Isolation" bash "$SCRIPT_DIR/check-isolation.sh"

echo ""
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"

if [ "$FAILED" -eq 0 ]; then
    echo "All checks passed ✅"
    exit 0
else
    echo "$FAILED check(s) failed ❌"
    exit 1
fi
