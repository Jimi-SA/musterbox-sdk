#!/usr/bin/env bash
# package-godot.sh — Assemble the Godot addon .zip archive for distribution.
#
# The archive is built from a staging copy, so `adapters/godot` is never
# modified. Real FFI shared libraries are gathered per platform from the CI
# `dist/native/<target>/` directory (or the local `target/<triple>/release/`
# build output) and placed under `addons/musterbox/bin/` using the exact names
# referenced by `musterbox.gdextension`. Every shipped binary is verified with
# `file` — the package FAILS if a referenced library is missing or is a
# placeholder, so release archives always contain real shared libraries.
#
# Usage: package-godot.sh <version> [--mock]
#   <version>  Release version, e.g. 1.0.0
#   --mock     Explicitly allow placeholder native libraries (dev only). The
#              default (no flag) requires real binaries for every platform
#              referenced by musterbox.gdextension.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

VERSION="${1:-0.0.0}"
MOCK="${2:-}"

OUTPUT_DIR="$REPO_ROOT/dist"
GODOT_DIR="$REPO_ROOT/adapters/godot"
NATIVE_DIR="$REPO_ROOT/dist/native"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-godot.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

# Map a (rust target triple, build kind) to the artifact produced by
# `cargo build --target <triple>` for the musterbox-ffi crate.
ffi_artifact() { # <triple> <debug|release>
    local triple="$1" kind="$2"
    local dir="$REPO_ROOT/target/$triple/$kind"
    case "$triple" in
        x86_64-pc-windows-msvc) echo "$dir/musterbox_ffi.dll" ;;
        aarch64-apple-ios | x86_64-apple-ios) echo "$dir/libmusterbox_ffi.a" ;;
        *-apple-darwin) echo "$dir/libmusterbox_ffi.dylib" ;;
        *) echo "$dir/libmusterbox_ffi.so" ;;
    esac
}

# Each .gdextension library entry: <build> <triple> <target-dir-in-dist/native>
#   macos.release/aarch64 -> framework layout under bin/.
GODOT_LIBS=(
    "macos|debug|aarch64-apple-darwin|framework"
    "macos|release|aarch64-apple-darwin|framework"
    "windows|debug|x86_64-pc-windows-msvc|flat"
    "windows|release|x86_64-pc-windows-msvc|flat"
    "linux|debug|x86_64-unknown-linux-gnu|flat"
    "linux|release|x86_64-unknown-linux-gnu|flat"
    "android|debug|aarch64-linux-android|flat"
    "android|release|aarch64-linux-android|flat"
    "ios|debug|aarch64-apple-ios|flat"
    "ios|release|aarch64-apple-ios|flat"
)

echo "=== Packaging Godot SDK v$VERSION ==="
echo

mkdir -p "$OUTPUT_DIR"

# Stage the addon structure (do not modify adapters/godot).
ADDON_STAGE="$STAGE/addons/musterbox"
mkdir -p "$ADDON_STAGE"
cp -R "$GODOT_DIR/addons/musterbox/." "$ADDON_STAGE/"

BIN_DIR="$ADDON_STAGE/bin"
mkdir -p "$BIN_DIR"

MISSING=0
PLACEHOLDERS=0

for entry in "${GODOT_LIBS[@]}"; do
    IFS='|' read -r platform build triple layout <<< "$entry"

    # Locate the real FFI artifact. Release pipelines only ship optimized
    # binaries, so a missing <debug> slot falls back to the release library for
    # the same target (audited below with a warning).
    SRC=""
    if [ -f "$NATIVE_DIR/$triple/$(basename "$(ffi_artifact "$triple" "$build")")" ]; then
        SRC="$NATIVE_DIR/$triple/$(basename "$(ffi_artifact "$triple" "$build")")"
    elif [ -f "$(ffi_artifact "$triple" "$build")" ]; then
        SRC="$(ffi_artifact "$triple" "$build")"
    elif [ "$build" = "debug" ] && [ -f "$NATIVE_DIR/$triple/$(basename "$(ffi_artifact "$triple" "release")")" ]; then
        SRC="$NATIVE_DIR/$triple/$(basename "$(ffi_artifact "$triple" "release")")"
        echo -e "  ${YELLOW}note${NC}: no debug FFI library for $triple; using release binary for debug slot"
    elif [ "$build" = "debug" ] && [ -f "$(ffi_artifact "$triple" "release")" ]; then
        SRC="$(ffi_artifact "$triple" "release")"
        echo -e "  ${YELLOW}note${NC}: no debug FFI library for $triple; using release binary for debug slot"
    fi

    case "$platform" in
        macos)
            FW_DIR="$BIN_DIR/libmusterbox_godot.macos.$build.framework"
            DEST="$FW_DIR/libmusterbox_godot.macos.$build"
            ;;
        windows)
            DEST="$BIN_DIR/libmusterbox_godot.windows.$build.x86_64.dll"
            ;;
        linux)
            DEST="$BIN_DIR/libmusterbox_godot.linux.$build.x86_64.so"
            ;;
        android)
            DEST="$BIN_DIR/libmusterbox_godot.android.$build.arm64.so"
            ;;
        ios)
            DEST="$BIN_DIR/libmusterbox_godot.ios.$build.a"
            ;;
    esac

    if [ -z "$SRC" ]; then
        if [ "$MOCK" = "--mock" ]; then
            mkdir -p "$(dirname "$DEST")"
            touch "$DEST"
            echo -e "  ${YELLOW}mock${NC}: $DEST (placeholder)"
        else
            echo -e "  ${RED}MISSING${NC}: no real FFI library for $triple ($build)"
            MISSING=1
        fi
        continue
    fi

    # Validate it is a real binary, not a 5-byte placeholder.
    REAL_KIND="$(file -b "$SRC" 2>/dev/null || true)"
    case "$REAL_KIND" in
        *ELF*|*Mach-O*|*PE32*|*ar\ archive*)
            SIZE="$(wc -c < "$SRC" | tr -d ' ')"
            if [ "$SIZE" -le 100 ]; then
                echo -e "  ${RED}PLACEHOLDER${NC}: $SRC is ${SIZE} bytes"
                PLACEHOLDERS=1
                continue
            fi
            mkdir -p "$(dirname "$DEST")"
            cp "$SRC" "$DEST"
            echo -e "  ${GREEN}OK${NC}: $(basename "$SRC") -> $DEST ($SIZE bytes, ${REAL_KIND%% *})"
            ;;
        *)
            echo -e "  ${RED}INVALID${NC}: $SRC is not a real shared library ($REAL_KIND)"
            PLACEHOLDERS=1
            ;;
    esac
done

echo

if [ "$MOCK" = "--mock" ]; then
    echo -e "${YELLOW}WARNING${NC}: --mock mode — archive contains placeholder binaries (dev only)."
elif [ "$MISSING" -ne 0 ] || [ "$PLACEHOLDERS" -ne 0 ]; then
    echo -e "${RED}FAILED${NC}: Godot package would contain missing or placeholder binaries."
    echo "  Missing libraries:   $MISSING"
    echo "  Placeholder/invalid: $PLACEHOLDERS"
    echo "  Build the real FFI libraries first (see scripts/setup-cross-compile.sh) or pass --mock explicitly."
    exit 1
fi

# Create the addon .zip (entries rooted at addons/).
OUTPUT_DIR="$OUTPUT_DIR/godot"
mkdir -p "$OUTPUT_DIR"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-godot-$VERSION.zip"
# Normalize mtimes + -X so the zip is byte-reproducible (see package-bevy.sh).
find "$STAGE" -exec touch -h -t 202601010000 {} +
(
    cd "$STAGE"
    find addons -type f -o -type d | grep -v '/\.DS_Store' | LC_ALL=C sort \
        | COPYFILE_DISABLE=1 zip -qX "$OUTPUT_FILE" -@
)

echo
echo -e "${GREEN}OK${NC}: Godot package created: $OUTPUT_FILE"
echo "Archive contents:"
unzip -l "$OUTPUT_FILE"
