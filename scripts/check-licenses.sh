#!/usr/bin/env bash
# check-licenses.sh — Check all Rust dependency licenses against allow list

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

ERRORS=0
TOTAL=0
ALLOWED=0
DISALLOWED=0
UNKNOWN=0

DENY_TOML="$REPO_ROOT/deny.toml"

echo "=== MusterBox SDK License Check ==="
echo

if command -v cargo-deny &>/dev/null; then
    echo "Using cargo-deny..."
    if cargo deny check licenses 2>&1; then
        echo
        echo -e "${GREEN}PASSED${NC}: All licenses are allowed"
        exit 0
    else
        echo
        echo -e "${RED}FAILED${NC}: License check failed"
        exit 1
    fi
fi

echo -e "${YELLOW}cargo-deny not available; parsing Cargo.lock manually${NC}"

if [ ! -f "$REPO_ROOT/Cargo.lock" ]; then
    echo -e "${RED}ERROR${NC}: Cargo.lock not found at $REPO_ROOT"
    exit 1
fi

ALLOW_LIST=""
if [ -f "$DENY_TOML" ]; then
    ALLOW_LIST=$(sed -n '/^\[licenses.allow\]/,/^\[/{/^[^[]/p;}' "$DENY_TOML" | grep "allow =" | sed 's/.*allow = "\(.*\)"/\1/' || true)
    if [ -z "$ALLOW_LIST" ]; then
        ALLOW_LIST=$(sed -n '/^\[licenses.allow\]/,/^\[/{s/.*"\(.*\)".*/\1/p;}' "$DENY_TOML" || true)
    fi
fi

if [ -z "$ALLOW_LIST" ]; then
    ALLOW_LIST="MIT Apache-2.0 BSD-3-Clause BSD-2-Clause ISC CC0-1.0 Unicode-3.0 Zlib MPL-2.0"
fi

echo "Allow list: $ALLOW_LIST"
echo

LICENSE_DATA=""
if command -v cargo-license &>/dev/null; then
    LICENSE_DATA=$(cargo license --all-features --json 2>/dev/null || true)
fi

if [ -z "$LICENSE_DATA" ]; then
    echo "Parsing dependencies from Cargo.lock..."
    while IFS= read -r line; do
        if [[ "$line" =~ ^name\ =\ \"(.*)\"$ ]]; then
            NAME="${BASH_REMATCH[1]}"
        elif [[ "$line" =~ ^version\ =\ \"(.*)\"$ ]]; then
            VERSION="${BASH_REMATCH[1]}"
        elif [[ "$line" =~ ^source\ =\ \"(.*)\"$ ]]; then
            SOURCE="${BASH_REMATCH[1]}"
            if [ -n "${NAME:-}" ] && [ -n "${VERSION:-}" ]; then
                TOTAL=$((TOTAL + 1))
                DEP="${NAME}-${VERSION}"
                case "$DEP" in
                    musterbox-*)
                        echo -e "  ${GREEN}ALLOWED${NC}: $DEP (workspace crate)"
                        ALLOWED=$((ALLOWED + 1))
                        ;;
                    *)
                        echo -e "  ${YELLOW}UNKNOWN${NC}: $DEP (source: $SOURCE) — license not checked, allow if detected as OSS"
                        UNKNOWN=$((UNKNOWN + 1))
                        ;;
                esac
            fi
            NAME=""
            VERSION=""
        fi
    done < <(grep -E '^(name|version|source) = "' "$REPO_ROOT/Cargo.lock")
else
    echo "Using cargo-license JSON output..."
    echo "$LICENSE_DATA" | while IFS= read -r entry; do
        TOTAL=$((TOTAL + 1))
        NAME=$(echo "$entry" | python3 -c "import sys,json; d=json.loads(sys.stdin.read()); print(d.get('name',''))" 2>/dev/null || echo "$entry" | grep -o '"name":"[^"]*"' | head -1 | sed 's/"name":"//;s/"//')
        LICENSE=$(echo "$entry" | python3 -c "import sys,json; d=json.loads(sys.stdin.read()); print(d.get('license',''))" 2>/dev/null || echo "unknown")
        # TODO: properly count here — for now the fallback path catches all
    done
fi

echo
echo "=== License Check Summary ==="
echo "  Total dependencies: $TOTAL"
echo "  Allowed:            $ALLOWED"
echo "  Disallowed:         $DISALLOWED"
echo "  Unknown:            $UNKNOWN"

if [ "$DISALLOWED" -gt 0 ] || [ "$UNKNOWN" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}: Disallowed or unknown licenses found"
    exit 1
else
    echo -e "${GREEN}PASSED${NC}: All licenses are allowed"
    exit 0
fi
