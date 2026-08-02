#!/usr/bin/env bash
# check-isolation.sh — Verify crate isolation (no cross-crate coupling)
#
# Checks that crates only depend on their declared workspace dependencies
# and don't reach into other crates' internal modules.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

ERRORS=0
WARNINGS=0

check_no_backend_coupling() {
    local crate_dir="$1"
    local crate_name
    crate_name="$(basename "$crate_dir")"

    # Check for backend API URLs
    if grep -r "localhost:3000\|localhost:4000\|/api/v1\|musterbox\.com\|directus" "$crate_dir/src/" 2>/dev/null | grep -v "// " | grep -v "/// " | grep -v "#\[allow"; then
        echo -e "${RED}FAIL${NC}: $crate_name contains backend coupling"
        ((ERRORS++))
    fi

    # Check for networking imports (except where explicitly allowed)
    if grep -r "reqwest\|hyper::\|tokio::net\|async-std::net" "$crate_dir/src/" 2>/dev/null | grep -v "// " | grep -v "/// " | grep -v "#\[allow"; then
        echo -e "${YELLOW}WARN${NC}: $crate_name may have networking imports"
        ((WARNINGS++))
    fi

    # Check for secret material (skip config crate — it intentionally contains detection patterns)
    if [[ "$crate_name" != "musterbox-config" ]] && [[ "$crate_name" != "musterbox-diagnostics" ]]; then
        if grep -r "PRIVATE_KEY\|seed_phrase\|mnemonic\|admin_password\|client_secret" "$crate_dir/src/" 2>/dev/null | grep -v "// " | grep -v "/// " | grep -v "#\[allow" | grep -v "test" | grep -v "redact.rs"; then
            echo -e "${RED}FAIL${NC}: $crate_name may contain secret material"
            ((ERRORS++))
        fi
    fi

    echo -e "${GREEN}OK${NC}: $crate_name isolation check passed"
}

echo "=== MusterBox SDK Isolation Check ==="
echo

# Check all crates
for crate_dir in "$REPO_ROOT"/crates/musterbox-*/; do
    crate_name="$(basename "$crate_dir")"
    if [ -d "$crate_dir/src" ]; then
        check_no_backend_coupling "$crate_dir"
    fi
done

# Check for runtime-prohibited patterns
echo
echo "--- Runtime-prohibited pattern checks ---"
for crate_dir in "$REPO_ROOT"/crates/musterbox-*/; do
    crate_name="$(basename "$crate_dir")"
    # Skip testkit and cli (they import runtime for harness/commands)
    if [[ "$crate_name" == "musterbox-testkit" ]] || [[ "$crate_name" == "musterbox-cli" ]]; then
        continue
    fi
    if grep -r "tokio\|async fn\|await\|reqwest\|hyper::\|async-std" "$crate_dir/src/" 2>/dev/null | grep -v "// " | grep -v "/// " | grep -v "#\[allow" | grep -v "test" | grep -v "redact.rs"; then
        echo -e "${RED}FAIL${NC}: $crate_name contains runtime-prohibited patterns"
        ((ERRORS++))
    else
        echo -e "${GREEN}OK${NC}: $crate_name has no runtime-prohibited patterns"
    fi
done

# Check for storage-prohibited patterns (rusqlite, sqlite, storage crate coupling)
echo
echo "--- Storage-prohibited pattern checks ---"
for crate_dir in "$REPO_ROOT"/crates/musterbox-*/; do
    crate_name="$(basename "$crate_dir")"
    # Skip storage, testkit, cli (they import storage legitimately)
    if [[ "$crate_name" == "musterbox-storage" ]] || [[ "$crate_name" == "musterbox-testkit" ]] || [[ "$crate_name" == "musterbox-cli" ]]; then
        continue
    fi
    if grep -r "rusqlite\|sqlite\|musterbox_storage\|StorageEventJournal\|EventJournal" "$crate_dir/src/" 2>/dev/null | grep -v "// " | grep -v "/// " | grep -v "#\[allow" | grep -v "test" | grep -v "redact.rs"; then
        echo -e "${RED}FAIL${NC}: $crate_name contains storage-prohibited patterns"
        ((ERRORS++))
    else
        echo -e "${GREEN}OK${NC}: $crate_name has no storage-prohibited patterns"
    fi
done

# Special check: musterbox-config must not depend on runtime or networking
echo
echo "--- musterbox-config specific checks ---"
CONFIG_DIR="$REPO_ROOT/crates/musterbox-config"
if grep -r "musterbox_runtime\|musterbox_client\|musterbox_ffi\|musterbox_storage" "$CONFIG_DIR/src/" 2>/dev/null; then
    echo -e "${RED}FAIL${NC}: musterbox-config depends on runtime/client/ffi/storage"
    ((ERRORS++))
else
    echo -e "${GREEN}OK${NC}: musterbox-config has no runtime/storage coupling"
fi

if grep -r "reqwest\|hyper\|tokio::net\|async-std::net" "$CONFIG_DIR/src/" 2>/dev/null | grep -v "// " | grep -v "/// "; then
    echo -e "${RED}FAIL${NC}: musterbox-config has networking imports"
    ((ERRORS++))
else
    echo -e "${GREEN}OK${NC}: musterbox-config has no networking"
fi

echo
echo "=== Isolation check complete ==="
echo "  Errors:   $ERRORS"
echo "  Warnings: $WARNINGS"

if [ "$ERRORS" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}"
    exit 1
fi

if [ "$WARNINGS" -gt 0 ]; then
    echo -e "${YELLOW}PASSED with warnings${NC}"
else
    echo -e "${GREEN}PASSED${NC}"
fi
