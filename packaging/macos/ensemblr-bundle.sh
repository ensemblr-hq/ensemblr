#!/usr/bin/env bash
# Builds one channel and architecture as a native Ensemblr app bundle.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

packages=(ensemblr-daemon ensemblr-cli ensemblr-app)
binaries=(ensemblr-app ensemblr-daemon ensemblr)

fail() {
    echo "ensemblr-bundle: $*" >&2
    exit 1
}

check_host() {
    [ "$(uname -s)" = Darwin ] || fail "the app bundle builds on macOS only"
    local command
    for command in cargo rustc resvg iconutil plutil otool lipo; do
        command -v "$command" >/dev/null || fail "no $command; run inside the Nix dev shell with Xcode installed"
    done
    local target_libdir
    target_libdir=$(rustc --print target-libdir --target "$ENSEMBLR_RUST_TARGET")
    [ -d "$target_libdir" ] ||
        fail "Rust target $ENSEMBLR_RUST_TARGET is absent from the pinned toolchain"
}

build_binaries() {
    local arguments=() package
    for package in "${packages[@]}"; do
        arguments+=(-p "$package")
    done
    local commit=${ENSEMBLR_GIT_COMMIT:-} date=${ENSEMBLR_BUILD_DATE:-}
    if [ -z "$commit" ]; then
        commit=$(git -C "$ENSEMBLR_PACKAGING_ROOT" rev-parse --short=12 HEAD 2>/dev/null || true)
        date=$(git -C "$ENSEMBLR_PACKAGING_ROOT" show -s --format=%cs HEAD 2>/dev/null || true)
    fi
    ENSEMBLR_GIT_COMMIT="$commit" ENSEMBLR_BUILD_DATE="$date" \
        MACOSX_DEPLOYMENT_TARGET=15.0 \
        cargo build --manifest-path "$ENSEMBLR_PACKAGING_ROOT/Cargo.toml" \
            --release --locked --target "$ENSEMBLR_RUST_TARGET" "${arguments[@]}"
}

make_icon() {
    local icns=$1 iconset="$ENSEMBLR_PACKAGING_OUT/Ensemblr.iconset" size
    rm -rf "$iconset"
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        resvg --width "$size" --height "$size" \
            "$ENSEMBLR_PACKAGING_ROOT/packaging/linux/dev.soldunov.ensemblr.svg" \
            "$iconset/icon_${size}x${size}.png"
        resvg --width $((size * 2)) --height $((size * 2)) \
            "$ENSEMBLR_PACKAGING_ROOT/packaging/linux/dev.soldunov.ensemblr.svg" \
            "$iconset/icon_${size}x${size}@2x.png"
    done
    iconutil --convert icns --output "$icns" "$iconset"
    rm -rf "$iconset"
}

make_agent() {
    local plist=$1
    sed \
        -e "s|@agent_label@|$ENSEMBLR_AGENT_LABEL|g" \
        -e "s|@log_variable@|$ENSEMBLR_LOG_VARIABLE|g" \
        -e "s|@app_name@|$ENSEMBLR_APP_NAME|g" \
        "$here/ensemblr/daemon.plist.in" >"$plist"
    plutil -lint -s "$plist"
}

make_app() {
    rm -rf "$ENSEMBLR_APP"
    mkdir -p "$ENSEMBLR_APP/Contents/MacOS" \
        "$ENSEMBLR_APP/Contents/Resources" \
        "$ENSEMBLR_APP/Contents/Library/LaunchAgents"
    sed \
        -e "s|@app_name@|$ENSEMBLR_APP_NAME|g" \
        -e "s|@app_id@|$ENSEMBLR_APP_ID|g" \
        -e "s|@version@|$ENSEMBLR_VERSION|g" \
        "$here/ensemblr/Info.plist.in" >"$ENSEMBLR_APP/Contents/Info.plist"
    plutil -lint -s "$ENSEMBLR_APP/Contents/Info.plist"
    printf 'APPL????' >"$ENSEMBLR_APP/Contents/PkgInfo"
    local binary
    for binary in "${binaries[@]}"; do
        cp "$ENSEMBLR_RELEASE_DIR/$binary" "$ENSEMBLR_APP/Contents/MacOS/$binary"
    done
    make_icon "$ENSEMBLR_APP/Contents/Resources/Ensemblr.icns"
    make_agent "$ENSEMBLR_APP/Contents/Library/LaunchAgents/$ENSEMBLR_AGENT_LABEL.plist"
}

check_app() {
    local binary linked_arch
    for binary in "${binaries[@]}"; do
        if otool -L "$ENSEMBLR_APP/Contents/MacOS/$binary" | grep -q /nix/store; then
            fail "$binary links a library from /nix/store"
        fi
        linked_arch=$(lipo -archs "$ENSEMBLR_APP/Contents/MacOS/$binary")
        case "$ENSEMBLR_RUST_TARGET:$linked_arch" in
        aarch64-apple-darwin:*arm64* | x86_64-apple-darwin:*x86_64*) ;;
        *) fail "$binary has architecture $linked_arch, expected $ENSEMBLR_RUST_TARGET" ;;
        esac
    done
    "$ENSEMBLR_APP/Contents/MacOS/ensemblr-daemon" --version
    "$ENSEMBLR_APP/Contents/MacOS/ensemblr" --version
}

main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-bundle.sh"
    check_host
    build_binaries
    make_app
    check_app
    echo "ensemblr-bundle: built $ENSEMBLR_APP ($ENSEMBLR_ARTIFACT_ARCH), not signed yet"
}

main "$@"
