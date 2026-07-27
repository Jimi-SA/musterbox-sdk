#!/usr/bin/env bash
# check-isolation.sh — Enforce SDK isolation from the MusterBox backend.
#
# Fails if prohibited backend references, secrets, or coupling patterns
# are found in source and configuration files.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

ERRORS=0

# Prohibited patterns in source/config files (not documentation)
PROHIBITED_PATTERNS=(
    "Musterbox_Server"
    "@nestjs"
    "prisma::"
    "PrismaClient"
    "keycloak_admin"
    "solana_sdk"
    "solana_program"
    "SOLANA_PRIVATE_KEY"
    "PRIVATE_KEY"
    "SEED_PHRASE"
    "DATABASE_URL"
    "musterbox_server"
    "MusterboxServer"
)

# Prohibited filenames
PROHIBITED_FILES=(
    ".env"
    ".env.local"
    ".env.production"
    ".env.development"
)

echo "Isolation check: scanning $ROOT_DIR ..."

# Check for prohibited files
for fname in "${PROHIBITED_FILES[@]}"; do
    found=$(find "$ROOT_DIR" -name "$fname" -not -path "*/target/*" -not -path "*/.git/*" 2>/dev/null || true)
    if [ -n "$found" ]; then
        echo "  FAIL: prohibited file found: $found"
        ERRORS=$((ERRORS + 1))
    fi
done

# Check source/config files for prohibited patterns
find "$ROOT_DIR" \
    -type f \( -name "*.rs" -o -name "*.toml" -o -name "*.yml" -o -name "*.yaml" -o -name "*.json" \) \
    -not -path "*/target/*" \
    -not -path "*/.git/*" \
    -not -path "*/reports/*" \
    -not -path "*/scripts/check-isolation.sh" \
    -print0 | while IFS= read -r -d '' file; do

    # Skip documentation markdown — these may explain prohibitions
    if [[ "$file" == *.md ]]; then
        continue
    fi

    for pattern in "${PROHIBITED_PATTERNS[@]}"; do
        # Use grep -n to get line numbers; skip comment lines explaining prohibitions
        matches=$(grep -n "$pattern" "$file" 2>/dev/null | grep -v '^\s*//' | grep -v '^\s*#' || true)
        if [ -n "$matches" ]; then
            while IFS= read -r match; do
                echo "  FAIL: $match"
                ERRORS=$((ERRORS + 1))
            done <<< "$matches"
        fi
    done
done

# Check for hardcoded URLs pointing to production
find "$ROOT_DIR" \
    -type f \( -name "*.rs" -o -name "*.toml" -o -name "*.yml" -o -name "*.yaml" \) \
    -not -path "*/target/*" \
    -not -path "*/.git/*" \
    -print0 | while IFS= read -r -d '' file; do
    matches=$(grep -n "https://.*musterbox\." "$file" 2>/dev/null | grep -v '^\s*//' | grep -v '^\s*#' || true)
    if [ -n "$matches" ]; then
        while IFS= read -r match; do
            echo "  FAIL: hardcoded production URL: $match"
            ERRORS=$((ERRORS + 1))
        done <<< "$matches"
    fi
done

if [ "$ERRORS" -eq 0 ]; then
    echo "Isolation check: PASSED — no prohibited patterns found"
    exit 0
else
    echo "Isolation check: FAILED — $ERRORS violation(s) found"
    exit 1
fi
