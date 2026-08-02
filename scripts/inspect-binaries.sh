#!/usr/bin/env bash
# inspect-binaries.sh — Check release binaries for debug symbols and security hardening

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

ERRORS=0
BINARY_COUNT=0
STRIPPED_COUNT=0
NOT_STRIPPED_COUNT=0
DSYM_COUNT=0
INVALID_RPATH=0
NO_NX_COUNT=0
NON_PIE_COUNT=0
FILE_PATHS_FOUND=0
OS="$(uname -s)"

RELEASE_DIR="$REPO_ROOT/target/release"

echo "=== MusterBox SDK Binary Inspection ==="
echo

if [ ! -d "$RELEASE_DIR" ]; then
    echo -e "${YELLOW}WARN${NC}: Release directory not found at $RELEASE_DIR"
    echo "Build release binaries first with: cargo build --release"
    echo
    echo "=== Inspection Summary ==="
    echo "  Binaries found: 0"
    echo -e "${YELLOW}SKIPPED${NC}"
    exit 0
fi

BINARIES=()
while IFS= read -r -d '' f; do
    if file "$f" 2>/dev/null | grep -qi "executable\|Mach-O\|ELF\|PE32"; then
        BINARIES+=("$f")
    fi
done < <(find "$RELEASE_DIR" -maxdepth 1 -type f \( -perm -100 -o -name "*.dylib" -o -name "*.so" -o -name "*.dll" \) -print0 2>/dev/null || true)

echo "--- Debug Symbol Check ---"
DSYM_DIRS=$(find "$RELEASE_DIR" -maxdepth 1 -type d -name "*.dSYM" 2>/dev/null || true)
if [ -n "$DSYM_DIRS" ]; then
    DSYM_COUNT=$(echo "$DSYM_DIRS" | wc -l | tr -d ' ')
    echo -e "${YELLOW}WARN${NC}: Found $DSYM_COUNT .dSYM directories (debug symbols present in release)"
    for d in $DSYM_DIRS; do
        echo "  $d"
    done
    ((ERRORS++))
else
    echo -e "${GREEN}OK${NC}: No .dSYM directories found"
fi

PDB_FILES=$(find "$RELEASE_DIR" -maxdepth 1 -name "*.pdb" 2>/dev/null || true)
if [ -n "$PDB_FILES" ]; then
    PDB_COUNT=$(echo "$PDB_FILES" | wc -l | tr -d ' ')
    echo -e "${YELLOW}WARN${NC}: Found $PDB_COUNT .pdb files"
    ((ERRORS++))
else
    echo -e "${GREEN}OK${NC}: No .pdb files found"
fi

echo
echo "--- Stripped/Not Stripped Check ---"
for BIN in "${BINARIES[@]}"; do
    BINARY_COUNT=$((BINARY_COUNT + 1))
    BIN_NAME=$(basename "$BIN")

    case "$OS" in
        Darwin)
            set +e
            STRIP_STATUS=$(file "$BIN" 2>/dev/null)
            set -euo pipefail
            if echo "$STRIP_STATUS" | grep -q "not stripped"; then
                echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — not stripped"
                NOT_STRIPPED_COUNT=$((NOT_STRIPPED_COUNT + 1))
                ((ERRORS++))
            else
                echo -e "  ${GREEN}OK${NC}: $BIN_NAME — stripped"
                STRIPPED_COUNT=$((STRIPPED_COUNT + 1))
            fi
            ;;
        Linux)
            if command -v readelf &>/dev/null; then
                set +e
                STRIP_STATUS=$(readelf -h "$BIN" 2>/dev/null | grep -i "not stripped" || true)
                set -euo pipefail
                if [ -n "$STRIP_STATUS" ]; then
                    echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — not stripped"
                    NOT_STRIPPED_COUNT=$((NOT_STRIPPED_COUNT + 1))
                    ((ERRORS++))
                else
                    echo -e "  ${GREEN}OK${NC}: $BIN_NAME — stripped"
                    STRIPPED_COUNT=$((STRIPPED_COUNT + 1))
                fi
            else
                echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — readelf not available, using file"
                STRIP_STATUS=$(file "$BIN" 2>/dev/null)
                if echo "$STRIP_STATUS" | grep -q "not stripped"; then
                    echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — not stripped"
                    NOT_STRIPPED_COUNT=$((NOT_STRIPPED_COUNT + 1))
                    ((ERRORS++))
                fi
            fi
            ;;
        *)
            echo -e "  ${YELLOW}INFO${NC}: $BIN_NAME — stripping check not supported on $OS"
            ;;
    esac

    set +e
    FPATH=$(strings "$BIN" 2>/dev/null | grep -E '^/Users/|^/home/|^/tmp/' | head -5 || true)
    set -euo pipefail
    if [ -n "$FPATH" ]; then
        echo -e "    ${YELLOW}INFO${NC}: Embedded paths found in $BIN_NAME"
        echo "$FPATH" | sed 's/^/      /'
        FILE_PATHS_FOUND=$((FILE_PATHS_FOUND + 1))
    fi
done

echo
echo "--- Security Hardening Check ---"
case "$OS" in
    Darwin)
        echo "macOS: checking with otool..."
        for BIN in "${BINARIES[@]}"; do
            BIN_NAME=$(basename "$BIN")
            set +e
            RPATH=$(otool -l "$BIN" 2>/dev/null | grep -A2 "LC_RPATH" | grep "path" | awk '{print $2}' || true)
            set -euo pipefail
            if echo "$RPATH" | grep -q '\$ORIGIN/\.\.'; then
                echo -e "  ${RED}INSECURE${NC}: $BIN_NAME — RPATH contains \$ORIGIN/.."
                ((ERRORS++))
                INVALID_RPATH=$((INVALID_RPATH + 1))
            fi

            set +e
            PIE=$(otool -l "$BIN" 2>/dev/null | grep -q "PIE" && echo "yes" || echo "no")
            set -euo pipefail
            if [ "$PIE" = "no" ]; then
                echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — Not PIE"
                NON_PIE_COUNT=$((NON_PIE_COUNT + 1))
            else
                echo -e "  ${GREEN}OK${NC}: $BIN_NAME — PIE enabled"
            fi
        done
        ;;
    Linux)
        echo "Linux: checking with readelf..."
        for BIN in "${BINARIES[@]}"; do
            BIN_NAME=$(basename "$BIN")
            if command -v readelf &>/dev/null; then
                set +e
                RPATH=$(readelf -d "$BIN" 2>/dev/null | grep "RPATH\|RUNPATH" | grep '\$ORIGIN' || true)
                set -euo pipefail
                if [ -n "$RPATH" ]; then
                    echo -e "  ${RED}INSECURE${NC}: $BIN_NAME — RPATH/RUNPATH with \$ORIGIN"
                    echo "    $RPATH"
                    ((ERRORS++))
                    INVALID_RPATH=$((INVALID_RPATH + 1))
                fi

                set +e
                NX=$(readelf -l "$BIN" 2>/dev/null | grep "GNU_STACK" | head -1 || true)
                set -euo pipefail
                if echo "$NX" | grep -q "RWE"; then
                    echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — Stack is executable (NX disabled)"
                    NO_NX_COUNT=$((NO_NX_COUNT + 1))
                fi

                set +e
                TYPE=$(readelf -h "$BIN" 2>/dev/null | grep "Type:" || true)
                set -euo pipefail
                if echo "$TYPE" | grep -q "EXEC"; then
                    echo -e "  ${YELLOW}WARN${NC}: $BIN_NAME — Not PIE (relocatable)"
                    NON_PIE_COUNT=$((NON_PIE_COUNT + 1))
                elif echo "$TYPE" | grep -q "DYN"; then
                    echo -e "  ${GREEN}OK${NC}: $BIN_NAME — PIE enabled"
                fi
            fi
        done
        ;;
    *)
        echo "Binary hardening checks not available on $OS"
        ;;
esac

echo
echo "=== Binary Inspection Summary ==="
echo "  Binaries found:      $BINARY_COUNT"
echo "  Stripped:            $STRIPPED_COUNT"
echo "  Not stripped:        $NOT_STRIPPED_COUNT"
echo "  .dSYM dirs found:    $DSYM_COUNT"
echo "  Insecure RPATH:      $INVALID_RPATH"
echo "  NX missing:          $NO_NX_COUNT"
echo "  Non-PIE:             $NON_PIE_COUNT"
echo "  Embedded paths:      $FILE_PATHS_FOUND"
echo "  Total issues:        $ERRORS"
echo

if [ "$ERRORS" -gt 0 ]; then
    echo -e "${RED}FAILED${NC}: Binaries have debug info or insecure settings"
    exit 1
else
    echo -e "${GREEN}PASSED${NC}: All binaries are properly hardened"
    exit 0
fi
