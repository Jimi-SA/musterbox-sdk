#!/usr/bin/env bash
# check-secrets.sh — Scan workspace for potential secret leaks

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

TOTAL_SECRETS=0
CATEGORY_COUNTS=""

SEARCH_TOOL="grep -rn"
if command -v rg &>/dev/null; then
    SEARCH_TOOL="rg -n --no-heading"
fi

EXCLUDE_DIRS="--exclude-dir=target --exclude-dir=.git --exclude-dir=dist"
if echo "$SEARCH_TOOL" | grep -q rg; then
    EXCLUDE_DIRS="-g '!target/**' -g '!.git/**' -g '!dist/**'"
fi

search_pattern() {
    local label="$1"
    local pattern="$2"
    local file_exclude="$3"
    local count=0
    local results

    if echo "$SEARCH_TOOL" | grep -q rg; then
        results=$(eval "rg -n --no-heading $EXCLUDE_DIRS -g '!*.lock' -g '!*.pdb' -g '!*.dll' -g '!*.so' -g '!*.dylib' '$pattern' '$REPO_ROOT' 2>/dev/null" || true)
    else
        results=$(eval "grep -rn $EXCLUDE_DIRS --exclude='*.lock' --exclude='*.pdb' --exclude='*.dll' --exclude='*.so' --exclude='*.dylib' '$pattern' '$REPO_ROOT' 2>/dev/null" || true)
    fi

    if [ -n "$results" ]; then
        count=$(echo "$results" | wc -l | tr -d ' ')
        CATEGORY_COUNTS="${CATEGORY_COUNTS}  ${YELLOW}${label}${NC}: ${count}\n"
        TOTAL_SECRETS=$((TOTAL_SECRETS + count))
        echo -e "${RED}WARNING${NC}: Found ${count} potential ${label} secret(s)"
        echo "$results" | head -20
        if [ "$(echo "$results" | wc -l)" -gt 20 ]; then
            echo "  ... and $(echo "$results" | wc -l | tr -d ' ') more matches"
        fi
    else
        CATEGORY_COUNTS="${CATEGORY_COUNTS}  ${GREEN}${label}${NC}: 0\n"
    fi
}

echo "=== MusterBox SDK Secret Scan ==="
echo

search_pattern "Private Keys"      '-----BEGIN (RSA|EC|OPENSSH|PGP) PRIVATE KEY-----' ""
search_pattern "Stripe Keys"       'sk-[a-zA-Z0-9]{20,}' ""
search_pattern "GitHub Tokens"     'ghp_[a-zA-Z0-9]{36,}' ""
search_pattern "JWT Tokens"        'eyJ[a-zA-Z0-9_-]{10,}\.[a-zA-Z0-9_-]{10,}\.[a-zA-Z0-9_-]{10,}' ""
search_pattern "AWS Keys"          'AKIA[0-9A-Z]{16}' ""
search_pattern "Slack Tokens"      'xox[abpors]-[a-zA-Z0-9-]{10,}' ""

echo
echo "--- Checking TODO/FIXME for credential-like patterns ---"
TODO_COUNT=0
if echo "$SEARCH_TOOL" | grep -q rg; then
    TODO_RESULTS=$(eval "rg -n --no-heading $EXCLUDE_DIRS -g '!*.lock' -g '!*.lock' -i '(TODO|FIXME).*(secret|key|token|password|credential|api_key|apikey|passwd)' '$REPO_ROOT' 2>/dev/null" || true)
else
    TODO_RESULTS=$(eval "grep -rn $EXCLUDE_DIRS --exclude='*.lock' -i '(TODO|FIXME).*(secret|key|token|password|credential|api_key|apikey|passwd)' '$REPO_ROOT' 2>/dev/null" || true)
fi
if [ -n "$TODO_RESULTS" ]; then
    TODO_COUNT=$(echo "$TODO_RESULTS" | wc -l | tr -d ' ')
    echo -e "${YELLOW}WARNING${NC}: Found ${TODO_COUNT} TODO/FIXME with credential-like patterns"
    echo "$TODO_RESULTS" | head -10
else
    TODO_COUNT=0
    echo -e "${GREEN}OK${NC}: No credential-like TODOs/FIXMEs"
fi

echo
echo "--- Cargo Audit ---"
if command -v cargo-audit &>/dev/null || cargo audit --version &>/dev/null 2>&1; then
    cargo audit 2>&1 || true
else
    echo -e "${YELLOW}SKIP${NC}: cargo-audit not installed (install with 'cargo install cargo-audit')"
fi

echo
echo "=== Secret Scan Summary ==="
echo -e "$CATEGORY_COUNTS"
echo "  TODO/FIXME with credential patterns: $TODO_COUNT"
echo "  Total potential secrets found: $TOTAL_SECRETS"
echo

if [ "$TOTAL_SECRETS" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}: Secrets found — review and remediate"
    exit 1
else
    echo -e "${GREEN}PASSED${NC}: No secrets detected"
    exit 0
fi
