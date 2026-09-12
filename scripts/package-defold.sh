#!/usr/bin/env bash
# package-defold.sh — Assemble the Defold native-extension distribution zip.
#
# The archive is built from a staging copy, so `adapters/defold` is never
# modified. Native libraries are picked up from `dist/native/<target>/`
# (produced by the CI build matrix) when present and staged under
# `lib/<arc-platform>/` using Defold's canonical names (ExtenderUtil uploads
# everything under `lib/<platform>/`, `include/` and `src/` to the build server).
#
# Layout mirrors docs/defold/INSTALL.md and adapters/defold/ext.manifest.
#
# Usage: package-defold.sh <version> [--mock]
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
DEFOLD_DIR="$REPO_ROOT/adapters/defold"
NATIVE_DIR="$REPO_ROOT/dist/native"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-defold.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

# Maps a Rust target triple to a (lib/<dir> <filename>) pair using Defold's
# canonical `arc-platform` names for lib/ subfolders.
platform_lib() {
    case "$1" in
        x86_64-pc-windows-msvc) echo "x86_64-win32 musterbox_ffi.dll" ;;
        x86_64-apple-darwin)    echo "x86_64-osx  libmusterbox_ffi.dylib" ;;
        aarch64-apple-darwin)   echo "arm64-osx   libmusterbox_ffi.dylib" ;;
        x86_64-unknown-linux-gnu) echo "x86_64-linux libmusterbox_ffi.so" ;;
        aarch64-linux-android)  echo "arm64-android libmusterbox_ffi.so" ;;
        aarch64-apple-ios)      echo "arm64-ios   libmusterbox_ffi.a" ;;
        x86_64-apple-ios)       echo "x86_64-ios  libmusterbox_ffi.a" ;;
        *) echo "" ;;
    esac
}

echo "=== Packaging Defold extension v$VERSION ==="
echo

mkdir -p "$OUTPUT_DIR"
PKG_STAGE="$STAGE/package"
mkdir -p "$PKG_STAGE"

# Stage the adapter contents (do not modify adapters/defold).
for entry in ext.manifest include src lua js docs examples tests; do
    if [ -e "$DEFOLD_DIR/$entry" ]; then
        cp -R "$DEFOLD_DIR/$entry" "$PKG_STAGE/$entry"
    fi
done

# Stage the repo-level engine docs and samples so the release package is
# self-contained (the adapter's local `docs/`/`examples/` dirs are placeholders).
if [ -d "$REPO_ROOT/docs/defold" ]; then
    mkdir -p "$PKG_STAGE/docs"
    cp -R "$REPO_ROOT/docs/defold" "$PKG_STAGE/docs/defold"
fi
mkdir -p "$PKG_STAGE/examples"
for sample in "$REPO_ROOT"/examples/defold-*; do
    if [ -d "$sample" ]; then
        cp -R "$sample" "$PKG_STAGE/examples/"
    fi
done

# Copy native libraries produced by the CI build matrix (if present).
if [ -d "$NATIVE_DIR" ]; then
    for target_dir in "$NATIVE_DIR"/*; do
        [ -d "$target_dir" ] || continue
        target="$(basename "$target_dir")"
        mapping="$(platform_lib "$target")"
        if [ -n "$mapping" ]; then
            set -- $mapping
            platform_dir="$1"
            filename="$2"
            src="$target_dir/$filename"
            lib_dir="$PKG_STAGE/lib/$platform_dir"
            if [ -f "$src" ]; then
                mkdir -p "$lib_dir"
                cp "$src" "$lib_dir/"
            fi
        fi
    done
fi

# --mock: create placeholder libraries for every supported platform.
if [ "$MOCK" = "--mock" ]; then
    echo "(mock mode) Adding placeholder native libraries"
    for pair in "x86_64-win32 musterbox_ffi.dll" \
        "x86_64-osx libmusterbox_ffi.dylib" \
        "arm64-osx libmusterbox_ffi.dylib" \
        "x86_64-linux libmusterbox_ffi.so" \
        "arm64-android libmusterbox_ffi.so" \
        "arm64-ios libmusterbox_ffi.a" \
        "x86_64-ios libmusterbox_ffi.a"; do
        set -- $pair
        mkdir -p "$PKG_STAGE/lib/$1"
        touch "$PKG_STAGE/lib/$1/$2"
    done
    touch "$PKG_STAGE/lib/x86_64-win32/musterbox_ffi.lib"
fi

# Verify every shipped native library is a real binary (unless --mock).
if [ "$MOCK" != "--mock" ] && [ -d "$PKG_STAGE/lib" ]; then
    echo "Verifying native libraries..."
    while IFS= read -r -d '' file; do
        file_type="$(file -b "$file")"
        case "$file_type" in
            *ELF*|*Mach-O*|*PE32*|*current\ ar\ archive*)
                if [ "$(stat -f%z "$file")" -lt 100 ]; then
                    echo -e "${RED}FAIL${NC}: suspiciously small library: $file" >&2
                    exit 1
                fi
                ;;
            *)
                echo -e "${RED}FAIL${NC}: not a real binary: $file (${file_type})" >&2
                exit 1
                ;;
        esac
    done < <(find "$PKG_STAGE/lib" -type f -print0)
fi

# Windows linkage needs an import library. Generate musterbox_ffi.lib from the
# DLL's export table with LLVM tooling when the DLL is a real binary; skip
# quietly in --mock mode.
find_tool() {
    local tool="$1"
    if command -v "$tool" &>/dev/null; then
        command -v "$tool"; return 0
    fi
    for p in /opt/homebrew/opt/llvm@21/bin/$tool /opt/homebrew/opt/llvm@20/bin/$tool \
        /opt/homebrew/opt/llvm@19/bin/$tool /opt/homebrew/opt/llvm/bin/$tool; do
        if [ -x "$p" ]; then echo "$p"; return 0; fi
    done
    return 1
}
DLLTOOL="$(find_tool llvm-dlltool || true)"
READOBJ="$(find_tool llvm-readobj || true)"
WIN_LIB="$PKG_STAGE/lib/x86_64-win32"
WIN_DLL="$WIN_LIB/musterbox_ffi.dll"
if [ "$MOCK" = "--mock" ]; then
    true # placeholder .lib already staged above
elif [ -n "$DLLTOOL" ] && [ -n "$READOBJ" ] && [ -f "$WIN_DLL" ] \
    && [ ! -f "$WIN_LIB/musterbox_ffi.lib" ]; then
    echo "(package) Generating Windows import library with llvm-dlltool"
    EXPORTS="$(mktemp "$STAGE/exports.XXXXXX")"
    DEF="$(mktemp "$STAGE/musterbox_ffi.XXXXXX.def")"
    if ! "$READOBJ" --coff-exports "$WIN_DLL" 2>/dev/null | rg -o "Name: \w+" \
        | awk '{print $2}' > "$EXPORTS" || [ ! -s "$EXPORTS" ]; then
        echo -e "${RED}FAIL${NC}: could not read exports from $WIN_DLL" >&2
        rm -f "$EXPORTS" "$DEF"; exit 1
    fi
    {
        printf "LIBRARY musterbox_ffi.dll\nEXPORTS\n"
        sed 's/^/    /' "$EXPORTS"
    } > "$DEF"
    if ! "$DLLTOOL" -m i386:x86-64 -d "$DEF" -l "$WIN_LIB/musterbox_ffi.lib"; then
        echo -e "${RED}FAIL${NC}: llvm-dlltool could not produce musterbox_ffi.lib" >&2
        rm -f "$EXPORTS" "$DEF"; exit 1
    fi
    rm -f "$EXPORTS" "$DEF"
fi

# Version manifest inside the archive root.
cat > "$PKG_STAGE/version-manifest.json" <<EOF
{
  "package": "musterbox-defold",
  "version": "$VERSION",
  "defold_lua": "5.1",
  "sdk_abi": "1.2.0"
}
EOF

OUTPUT_DIR="$OUTPUT_DIR/defold"
mkdir -p "$OUTPUT_DIR"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-defold-$VERSION.zip"

# Normalize mtimes so two runs over identical inputs produce byte-identical
# archives (same posture as package-bevy.sh). This must happen after the
# version-manifest is written so the generated file is covered too.
find "$PKG_STAGE" -exec touch -h -t 202601010000 {} +

(
    cd "$STAGE"
    # -X: no extra attribute fields (uid/gid etc.) -> reproducible zip.
    # Feed a sorted, deterministic file list (APFS readdir order varies).
    find package -type f -o -type d | grep -v '/\.DS_Store' | LC_ALL=C sort \
        | COPYFILE_DISABLE=1 zip -qX "$OUTPUT_FILE" -@
)

echo
echo -e "${GREEN}OK${NC}: Defold extension archive created: $OUTPUT_FILE"
echo "Archive contents:"
unzip -l "$OUTPUT_FILE" | head -40
