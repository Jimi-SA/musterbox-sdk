#!/usr/bin/env bash
# package-cli.sh — Assemble the `musterbox` CLI distribution archive.
#
# Builds the release binary for the current host target (or a target passed as
# the second argument) and packs it into a versioned tar.gz under
# `dist/cli/musterbox-cli-<version>-<target>.tar.gz`. A README and the CLI docs
# are included so the archive is self-contained.
#
# Usage: package-cli.sh <version> [<target-triple>]
#   <version>       Release version, e.g. 1.0.0
#   <target-triple> Rust target to build for (default: host triple)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"
TARGET="${2:-}"
if [ -z "$TARGET" ]; then
    TARGET="$(rustc -vV | sed -n 's/^host: //p' | tr -d '[:space:]')"
fi

OUTPUT_DIR="$REPO_ROOT/dist/cli"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-cli.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

echo "=== Packaging CLI SDK v$VERSION ($TARGET) ==="
echo

mkdir -p "$OUTPUT_DIR" "$STAGE/bin"

echo "  Building $TARGET (release)..."
cargo build --release --target "$TARGET" -p musterbox-cli

BIN="$REPO_ROOT/target/$TARGET/release/musterbox"
if [ ! -f "$BIN" ]; then
    echo -e "${RED}FAILED${NC}: no binary produced at $BIN"
    exit 1
fi

cp "$BIN" "$STAGE/bin/musterbox"

# Self-contained archive: license + CLI docs.
cp "$REPO_ROOT/LICENSE" "$STAGE/LICENSE"
cp "$REPO_ROOT/docs/integration/CLI_GUIDE.md" "$STAGE/README.md"
cp "$REPO_ROOT/docs/integration/CLI_COMMANDS.md" "$STAGE/CLI_COMMANDS.md"

OUTPUT_FILE="$OUTPUT_DIR/musterbox-cli-$VERSION-$TARGET.tar.gz"
COPYFILE_DISABLE=1 tar --exclude='._*' --exclude='__MACOSX' -C "$STAGE" -czf "$OUTPUT_FILE" bin LICENSE README.md CLI_COMMANDS.md

echo
echo -e "${GREEN}OK${NC}: CLI package created: $OUTPUT_FILE"
echo "Archive contents:"
tar -tzf "$OUTPUT_FILE" | sort
echo
echo "Binary:"
"$STAGE/bin/musterbox" --version
