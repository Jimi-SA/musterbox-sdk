#!/usr/bin/env bash
# generate-changelog.sh — Add a release entry to CHANGELOG.md.
#
# Two modes:
#   * git mode (default): summarize commits since the previous release tag
#     (or the last 20 commits when no tag exists). Requires a git checkout.
#   * template mode (--template): insert a generic release entry. Used by the
#     `xtask release` command so releases can be cut without git history.
#
# Usage: generate-changelog.sh <version> [--template] [--file <path>]
#   <version>    Release version, e.g. 1.0.0
#   --template   Force the generic template entry.
#   --file       Override the changelog path (default: CHANGELOG.md).

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

if [ $# -lt 1 ]; then
    echo "Usage: $0 <version> [--template] [--file <path>]" >&2
    exit 1
fi

VERSION="$1"
CHANGELOG="$REPO_ROOT/CHANGELOG.md"
MODE="git"

shift
while [ $# -gt 0 ]; do
    case "$1" in
        --template) MODE="template" ;;
        --file)
            shift
            CHANGELOG="${1:-$CHANGELOG}"
            ;;
        *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
    shift
done

DATE="$(date -u +%Y-%m-%d)"
TMP="$(mktemp "${TMPDIR:-/tmp}/changelog.XXXXXX")"
SECTION="$(mktemp "${TMPDIR:-/tmp}/changelog-section.XXXXXX")"
trap 'rm -f "$TMP" "$SECTION"' EXIT

if [ ! -f "$CHANGELOG" ]; then
    echo "ERROR: changelog not found: $CHANGELOG" >&2
    exit 1
fi

# Idempotency: bail out if this version's entry already exists.
if rg -q "^## \[$VERSION\]" "$CHANGELOG" 2>/dev/null; then
    echo "Skipped $CHANGELOG: [$VERSION] entry already present"
    exit 0
fi

# Build the new release section.
{
    echo ""
    echo "## [$VERSION] - $DATE"
    echo ""
    echo "### Changed"
    echo ""
} > "$SECTION"

if [ "$MODE" = "template" ]; then
    echo "- Released via the automated release pipeline." >> "$SECTION"
    echo "" >> "$SECTION"
else
    COMMITS=""
    if command -v git >/dev/null 2>&1 && git -C "$REPO_ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        PREV_TAG="$(git -C "$REPO_ROOT" describe --tags --abbrev=0 2>/dev/null || true)"
        if [ -n "$PREV_TAG" ]; then
            COMMITS="$(git -C "$REPO_ROOT" log --oneline --no-decorate "$PREV_TAG..HEAD" 2>/dev/null || true)"
        else
            COMMITS="$(git -C "$REPO_ROOT" log --oneline --no-decorate -20 2>/dev/null || true)"
        fi
    fi
    if [ -n "$COMMITS" ]; then
        echo "$COMMITS" | sed 's/^/- /' >> "$SECTION"
    else
        echo "- Released via the automated release pipeline." >> "$SECTION"
    fi
    echo "" >> "$SECTION"
fi

# Insert the new section after the header block (before the first "## [").
awk -v section="$SECTION" '
    BEGIN { inserted = 0 }
    /^## \[/ && !inserted {
        while ((getline line < section) > 0) print line
        close(section)
        inserted = 1
    }
    { print }
' "$CHANGELOG" > "$TMP"

mv "$TMP" "$CHANGELOG"
echo "Updated $CHANGELOG with [$VERSION] - $DATE"
