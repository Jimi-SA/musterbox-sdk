#!/usr/bin/env bash
# setup-cross-compile.sh — Install and verify cross-compilation toolchains for
# all 7 supported FFI release targets.
#
# Targets:
#   x86_64-unknown-linux-gnu    Linux (musl-capable) — zig + cargo-zigbuild
#   x86_64-apple-darwin         macOS (host)          — Xcode CLT
#   aarch64-apple-darwin        macOS Apple Silicon   — Xcode CLT
#   x86_64-pc-windows-msvc      Windows               — cargo-xwin (real MSVC CRT)
#   aarch64-linux-android       Android arm64         — cargo-ndk + Android NDK
#   aarch64-apple-ios           iOS arm64             — Xcode CLT
#   x86_64-apple-ios            iOS simulator x86_64  — Xcode CLT
#
# On Linux hosts the Apple targets are skipped with a clear message. On Windows
# hosts the Apple/Android/Linux cross toolchains are skipped with clear messages
# (use the CI matrix on .github/workflows/cross-compile.yml instead).
#
# Usage: ./scripts/setup-cross-compile.sh [--check-only]
#   --check-only   Verify existing toolchains without installing anything.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

CHECK_ONLY="${1:-}"

HOST_OS="$(uname -s)"
HOST_ARCH="$(uname -m)"
FAILED=0

echo "=== MusterBox SDK Cross-Compile Toolchain Setup ==="
echo "  Host:      $HOST_OS / $HOST_ARCH"
echo "  Mode:      $([ "$CHECK_ONLY" = "--check-only" ] && echo "check only" || echo "install + verify")"
echo

# ── rustup targets ──────────────────────────────────────────────────────────
TARGETS=(
  x86_64-unknown-linux-gnu
  x86_64-apple-darwin
  aarch64-apple-darwin
  x86_64-pc-windows-msvc
  aarch64-linux-android
  aarch64-apple-ios
  x86_64-apple-ios
)

need() { # <name> <hint>
    echo -e "${RED}✗ $1 not found.${NC} ${2:-}"
}

ensure_rustup_targets() {
    echo "--- rustup targets ---"
    rustup target add "${TARGETS[@]}" >/dev/null 2>&1 || true
    for t in "${TARGETS[@]}"; do
        if rustup target list --installed | grep -qx "$t"; then
            echo "  ✓ $t"
        else
            echo -e "  ${RED}✗ $t${NC}"
        fi
    done
}

install_homebrew_tools() {
    if ! command -v brew &>/dev/null; then
        echo -e "${YELLOW}Homebrew not found; skipping optional tool installs.${NC}"
        return 0
    fi
    local to_install=()
    command -v zig >/dev/null 2>&1 || to_install+=(zig)
    command -v clang-cl >/dev/null 2>&1 || command -v /opt/homebrew/opt/llvm@21/bin/clang-cl >/dev/null 2>&1 || to_install+=(llvm@21)
    if [ ${#to_install[@]} -gt 0 ]; then
        echo "  brew install ${to_install[*]}"
        brew install "${to_install[@]}"
    else
        echo "  Homebrew tools already present."
    fi
}

install_cargo_tools() {
    local to_install=()
    command -v cargo-zigbuild >/dev/null 2>&1 || to_install+=(cargo-zigbuild)
    command -v cargo-xwin >/dev/null 2>&1 || to_install+=(cargo-xwin)
    command -v cargo-ndk >/dev/null 2>&1 || to_install+=(cargo-ndk)
    if [ ${#to_install[@]} -gt 0 ]; then
        echo "  cargo install ${to_install[*]}"
        cargo install --locked "${to_install[@]}"
    else
        echo "  Cargo cross tooling already present."
    fi
}

find_android_ndk() {
    local candidates=(
        "${ANDROID_NDK_HOME:-}"
        "${ANDROID_NDK_ROOT:-}"
        "$HOME/Library/Android/sdk/ndk"
        "$HOME/Android/Sdk/ndk"
        /usr/local/lib/android/sdk/ndk
        /opt/android-sdk/ndk
    )
    local base
    for base in "${candidates[@]}"; do
        if [ -n "$base" ] && [ -d "$base" ]; then
            local latest
            latest="$(ls -d "$base"/*/ 2>/dev/null | sort -V | tail -1)"
            if [ -n "$latest" ]; then
                echo "${latest%/}"
                return 0
            fi
        fi
    done
    return 1
}

verify_target() { # <label> <verify command...>
    local label="$1"
    shift
    echo "  verify $label ..."
    if ( cd "$REPO_ROOT" && "$@" >/dev/null 2>&1 ); then
        echo "  ✓ $label compiles"
    else
        echo -e "  ${RED}✗ $label verification FAILED${NC}"
        FAILED=1
    fi
}

# ── Main ────────────────────────────────────────────────────────────────────
ensure_rustup_targets

if [ "$CHECK_ONLY" = "--check-only" ]; then
    echo
    echo "--- toolchain presence ---"
    for tool in cargo-zigbuild cargo-xwin cargo-ndk zig; do
        if command -v "$tool" >/dev/null 2>&1; then
            echo "  ✓ $tool: $(command -v "$tool")"
        else
            echo -e "  ${RED}✗ $tool missing${NC}"
        fi
    done
else
    case "$HOST_OS" in
        Darwin)
            install_homebrew_tools
            install_cargo_tools
            ;;
        Linux)
            command -v cargo-zigbuild >/dev/null 2>&1 || cargo install --locked cargo-zigbuild
            command -v cargo-xwin >/dev/null 2>&1 || cargo install --locked cargo-xwin
            command -v cargo-ndk >/dev/null 2>&1 || cargo install --locked cargo-ndk
            command -v zig >/dev/null 2>&1 || echo -e "${YELLOW}zig not installed; run: sudo apt install zig OR download from ziglang.org${NC}"
            ;;
        MINGW*|MSYS*|CYGWIN*)
            echo -e "${YELLOW}On Windows, use the native MSVC toolchain (windows-latest runner).${NC}"
            ;;
        *)
            echo -e "${YELLOW}Unrecognized host $HOST_OS; continuing with best-effort.${NC}"
            ;;
    esac
fi

echo
echo "--- verification (cargo check / build) ---"

if [ "$HOST_OS" = "Darwin" ]; then
    verify_target "x86_64-apple-darwin" cargo check --target x86_64-apple-darwin -p musterbox-ffi
    verify_target "aarch64-apple-darwin" cargo check --target aarch64-apple-darwin -p musterbox-ffi
    if [ -n "$(xcode-select -p 2>/dev/null)" ] \
        && [ -d "$(xcode-select -p)/Platforms/iPhoneOS.platform" ]; then
        verify_target "aarch64-apple-ios" cargo check --target aarch64-apple-ios -p musterbox-ffi
        verify_target "x86_64-apple-ios" cargo check --target x86_64-apple-ios -p musterbox-ffi
    else
        echo -e "  ${YELLOW}iOS targets skipped: Xcode iPhoneOS SDK not installed${NC}"
    fi
else
    echo -e "  ${YELLOW}Apple targets (darwin/ios) require macOS + Xcode; skipped on $HOST_OS${NC}"
fi

if command -v cargo-zigbuild >/dev/null 2>&1; then
    verify_target "x86_64-unknown-linux-gnu" cargo zigbuild --release --target x86_64-unknown-linux-gnu -p musterbox-ffi
else
    need cargo-zigbuild "Install with: cargo install --locked cargo-zigbuild"
    FAILED=1
fi

if command -v cargo-xwin >/dev/null 2>&1; then
    verify_target "x86_64-pc-windows-msvc" cargo xwin build --release --target x86_64-pc-windows-msvc -p musterbox-ffi
else
    need cargo-xwin "Install with: cargo install --locked cargo-xwin"
    FAILED=1
fi

NDK="$(find_android_ndk || true)"
if [ -n "$NDK" ] && command -v cargo-ndk >/dev/null 2>&1; then
    verify_target "aarch64-linux-android" env ANDROID_NDK_HOME="$NDK" cargo ndk -t arm64-v8a build --release -p musterbox-ffi
else
    need cargo-ndk "Install with: cargo install --locked cargo-ndk; set ANDROID_NDK_HOME"
    FAILED=1
fi

echo
if [ "$FAILED" -eq 0 ]; then
    echo -e "${GREEN}SUCCESS${NC}: All cross-compile toolchains installed and verified."
    exit 0
else
    echo -e "${RED}FAILED${NC}: One or more toolchains could not be installed/verified. See messages above."
    exit 1
fi
