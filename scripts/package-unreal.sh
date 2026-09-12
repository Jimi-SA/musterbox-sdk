#!/usr/bin/env bash
# package-unreal.sh — Assemble the Unreal Engine plugin distribution zip.
#
# The archive is built from a staging copy, so `adapters/unreal` is never
# modified. Native libraries are picked up from `dist/native/<target>/`
# (produced by the CI build matrix) when present.
#
# Usage: package-unreal.sh <version> [--mock]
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
UNREAL_DIR="$REPO_ROOT/adapters/unreal"
NATIVE_DIR="$REPO_ROOT/dist/native"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/musterbox-unreal.XXXXXX")"

cleanup() {
    rm -rf "$STAGE"
}
trap cleanup EXIT

# Maps a Rust target triple to the Unreal ThirdParty lib subdirectory. Layout
# mirrors docs/unreal/INSTALL.md and adapters/unreal/Source/MusterBox/
# MusterBox.Build.cs.
platform_dir() {
    case "$1" in
        x86_64-pc-windows-msvc) echo "Windows" ;;
        x86_64-apple-darwin) echo "Mac/x86_64" ;;
        aarch64-apple-darwin) echo "Mac/arm64" ;;
        x86_64-unknown-linux-gnu) echo "Linux" ;;
        aarch64-linux-android) echo "Android/arm64-v8a" ;;
        aarch64-apple-ios) echo "IOS" ;;
        x86_64-apple-ios) echo "IOS/Simulator" ;;
        *) echo "" ;;
    esac
}

echo "=== Packaging Unreal plugin v$VERSION ==="
echo

mkdir -p "$OUTPUT_DIR"
PKG_STAGE="$STAGE/package"
mkdir -p "$PKG_STAGE"

# Stage the plugin contents (do not modify adapters/unreal).
for entry in MusterBox.uplugin Source Content Resources Docs Examples Tests ThirdParty; do
    if [ -e "$UNREAL_DIR/$entry" ]; then
        cp -R "$UNREAL_DIR/$entry" "$PKG_STAGE/$entry"
    fi
done

# Ship the sample project sources so the packaged Examples/ folder is runnable,
# not just a pointer: each examples/unreal-*/Source/<Module> → Examples/<Sample>/.
for sample in unreal-basic unreal-auth unreal-events unreal-purchases; do
    for module_dir in "$REPO_ROOT/examples/$sample/Source"/*; do
        [ -d "$module_dir" ] || continue
        module="$(basename "$module_dir")"
        dest="$PKG_STAGE/Examples/$sample/Source/$module"
        mkdir -p "$(dirname "$dest")"
        cp -R "$module_dir" "$dest"
    done
done
# Ship the per-sample READMEs alongside the staged sources.
for sample in unreal-basic unreal-auth unreal-events unreal-purchases; do
    readme="$REPO_ROOT/examples/$sample/README.md"
    if [ -f "$readme" ]; then
        mkdir -p "$PKG_STAGE/Examples/$sample"
        cp "$readme" "$PKG_STAGE/Examples/$sample/README.md"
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
            lib_dir="$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/$platform"
            mkdir -p "$lib_dir"
            cp "$target_dir"/* "$lib_dir/" 2>/dev/null || true
        fi
    done
fi

# --mock: create placeholder libraries for every supported platform.
if [ "$MOCK" = "--mock" ]; then
    echo "(mock mode) Adding placeholder native libraries"
    mkdir -p "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Windows" \
        "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Mac/x86_64" \
        "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Mac/arm64" \
        "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Linux" \
        "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Android/arm64-v8a" \
        "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/IOS"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Windows/musterbox_ffi.dll"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Mac/x86_64/libmusterbox_ffi.dylib"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Mac/arm64/libmusterbox_ffi.dylib"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Linux/libmusterbox_ffi.so"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Android/arm64-v8a/libmusterbox_ffi.so"
    touch "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/IOS/libmusterbox_ffi.a"
fi

# Verify every shipped native library is a real binary (unless --mock).
if [ "$MOCK" != "--mock" ] && [ -d "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib" ]; then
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
    done < <(find "$PKG_STAGE/ThirdParty/MusterBoxSDK/lib" -type f -print0)
fi

# Drop empty ThirdParty dirs so the archive only contains real content.
find "$PKG_STAGE/ThirdParty" -type d -empty -delete 2>/dev/null || true

# Windows linkage needs an import library (MusterBox.Build.cs delay-loads the
# DLL). Generate musterbox_ffi.lib from the DLL's export table with LLVM tooling
# when the DLL is a real binary; skip quietly in --mock mode.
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
WIN_LIB="$PKG_STAGE/ThirdParty/MusterBoxSDK/lib/Windows"
WIN_DLL="$WIN_LIB/musterbox_ffi.dll"
if [ "$MOCK" = "--mock" ]; then
    # Mock runs still need a .lib for the staged plugin layout.
    touch "$WIN_LIB/musterbox_ffi.lib"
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
  "package": "musterbox-unreal",
  "version": "$VERSION",
  "engine_minimum": "5.3.0",
  "engine_target": "5.4.0",
  "sdk_abi": "1.2.0"
}
EOF

OUTPUT_DIR="$OUTPUT_DIR/unreal"
mkdir -p "$OUTPUT_DIR"
OUTPUT_FILE="$OUTPUT_DIR/musterbox-unreal-$VERSION.zip"

# Normalize mtimes + -X so the zip is byte-reproducible (see package-bevy.sh).
find "$PKG_STAGE" -exec touch -h -t 202601010000 {} +
(
    cd "$STAGE"
    find package -type f -o -type d | grep -v '/\.DS_Store' | LC_ALL=C sort \
        | COPYFILE_DISABLE=1 zip -qX "$OUTPUT_FILE" -@
)

echo
echo -e "${GREEN}OK${NC}: Unreal plugin archive created: $OUTPUT_FILE"
echo "Archive contents:"
unzip -l "$OUTPUT_FILE" | head -40
