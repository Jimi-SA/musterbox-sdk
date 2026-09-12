#!/usr/bin/env bash
# package-unity.sh — Assemble the Unity UPM .tgz archive for distribution.
#
# The archive is built from a staging copy, so `adapters/unity` is never
# modified. Native libraries are picked up from `dist/native/<target>/`
# (produced by the CI build matrix) when present.
#
# Usage: package-unity.sh <version> [--mock]
#   <version>  Release version, e.g. 1.0.0
#   --mock     Add placeholder native libraries so the archive can be produced
#              and verified without a full CI build.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
NC='\033[0m'

VERSION="${1:-0.0.0}"
MOCK="${2:-}"

OUTPUT_DIR="$REPO_ROOT/dist"
UNITY_DIR="$REPO_ROOT/adapters/unity"
NATIVE_DIR="$REPO_ROOT/dist/native"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-unity.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

# Maps a Rust target triple to the Unity Plugins subdirectory. Layout mirrors
# adapters/unity/Editor/NativePluginImporter.cs (arch subfolders so Unity can
# select per-device binaries, and Android ABI subfolders).
platform_dir() {
    case "$1" in
        x86_64-pc-windows-msvc) echo "Windows" ;;
        x86_64-apple-darwin) echo "macOS/x86_64" ;;
        aarch64-apple-darwin) echo "macOS/arm64" ;;
        x86_64-unknown-linux-gnu) echo "Linux" ;;
        aarch64-linux-android) echo "Android/arm64-v8a" ;;
        aarch64-apple-ios) echo "iOS" ;;
        x86_64-apple-ios) echo "iOS/Simulator" ;;
        *) echo "" ;;
    esac
}

echo "=== Packaging Unity SDK v$VERSION ==="
echo

mkdir -p "$OUTPUT_DIR"
PKG_STAGE="$STAGE/package"
mkdir -p "$PKG_STAGE"

# Stage the UPM package contents (do not modify adapters/unity).
for entry in package.json README.md CHANGELOG.md Runtime Editor Plugins Tests Samples~ Documentation~; do
    if [ -e "$UNITY_DIR/$entry" ]; then
        cp -R "$UNITY_DIR/$entry" "$PKG_STAGE/$entry"
    fi
done

# Copy native libraries produced by the CI build matrix (if present).
if [ -d "$NATIVE_DIR" ]; then
    for target_dir in "$NATIVE_DIR"/*; do
        [ -d "$target_dir" ] || continue
        target="$(basename "$target_dir")"
        target="${target#native-}"
        platform="$(platform_dir "$target")"
        if [ -n "$platform" ]; then
            mkdir -p "$PKG_STAGE/Plugins/$platform"
            cp "$target_dir"/* "$PKG_STAGE/Plugins/$platform/" 2>/dev/null || true
        fi
    done
fi

# --mock: create placeholder libraries for every supported platform.
if [ "$MOCK" = "--mock" ]; then
    echo "(mock mode) Adding placeholder native libraries"
    mkdir -p "$PKG_STAGE/Plugins/Windows" "$PKG_STAGE/Plugins/macOS/x86_64" \
        "$PKG_STAGE/Plugins/macOS/arm64" "$PKG_STAGE/Plugins/Linux" \
        "$PKG_STAGE/Plugins/Android/arm64-v8a" "$PKG_STAGE/Plugins/iOS"
    touch "$PKG_STAGE/Plugins/Windows/musterbox_ffi.dll"
    touch "$PKG_STAGE/Plugins/macOS/x86_64/libmusterbox_ffi.dylib"
    touch "$PKG_STAGE/Plugins/macOS/arm64/libmusterbox_ffi.dylib"
    touch "$PKG_STAGE/Plugins/Linux/libmusterbox_ffi.so"
    touch "$PKG_STAGE/Plugins/Android/arm64-v8a/libmusterbox_ffi.so"
    touch "$PKG_STAGE/Plugins/iOS/libmusterbox_ffi.a"
fi

# Drop empty plugin directories so the archive only contains real content.
if [ -d "$PKG_STAGE/Plugins" ]; then
    find "$PKG_STAGE/Plugins" -type d -empty -delete 2>/dev/null || true
fi

# Create the UPM .tgz (package.json must live at the archive root).
OUTPUT_DIR="$OUTPUT_DIR/unity"
mkdir -p "$OUTPUT_DIR"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-unity-$VERSION.tgz"
ENTRIES=""
for entry in package.json README.md CHANGELOG.md Runtime Editor Plugins Tests Samples~ Documentation~; do
    if [ -e "$PKG_STAGE/$entry" ]; then
        ENTRIES="$ENTRIES $entry"
    fi
done

(
    cd "$PKG_STAGE"
    # shellcheck disable=SC2086
    COPYFILE_DISABLE=1 tar --exclude='._*' --exclude='__MACOSX' -czf "$OUTPUT_FILE" $ENTRIES
)

echo
echo -e "${GREEN}OK${NC}: Unity package created: $OUTPUT_FILE"
echo "Archive contents:"
tar -tzf "$OUTPUT_FILE" | sort
