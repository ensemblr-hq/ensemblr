#!/usr/bin/env bash
# Builds one channel and architecture as a native Ensemblr app bundle.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

packages=(ensemblr-daemon ensemblr-cli ensemblr-app)
binaries=(Ensemblr ensemblr-daemon ensemblr-cli)

fail() {
    echo "ensemblr-bundle: $*" >&2
    exit 1
}

check_host() {
    [ "$(uname -s)" = Darwin ] || fail "the app bundle builds on macOS only"
    local command
    for command in cargo rustc xcrun plutil otool lipo; do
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
        MACOSX_DEPLOYMENT_TARGET=14.0 \
        cargo build --manifest-path "$ENSEMBLR_PACKAGING_ROOT/Cargo.toml" \
            --release --locked --target "$ENSEMBLR_RUST_TARGET" "${arguments[@]}"
}

# The app icon (ADR 0137): Icon Composer's file, compiled into Assets.car,
# which macOS 26 draws in every appearance, and Ensemblr.icns, which
# macOS 14 reads.
make_icon() {
    local resources=$1 partial="$ENSEMBLR_PACKAGING_OUT/Ensemblr-icon.plist"
    xcrun actool "$here/ensemblr/Ensemblr.icon" \
        --compile "$resources" \
        --platform macosx \
        --minimum-deployment-target 14.0 \
        --app-icon Ensemblr \
        --output-partial-info-plist "$partial" >/dev/null
    [ -s "$resources/Assets.car" ] && [ -s "$resources/Ensemblr.icns" ] ||
        fail "actool left no Assets.car or Ensemblr.icns"
    rm -f "$partial"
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

# Writes the unsigned app from the built binaries and bundle resources.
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
    cp "$ENSEMBLR_RELEASE_DIR/ensemblr-daemon" "$ENSEMBLR_APP/Contents/MacOS/ensemblr-daemon"
    cp "$ENSEMBLR_RELEASE_DIR/ensemblr" "$ENSEMBLR_APP/Contents/MacOS/ensemblr-cli"
    cp "$ENSEMBLR_RELEASE_DIR/ensemblr-app" "$ENSEMBLR_APP/Contents/MacOS/Ensemblr"
    make_icon "$ENSEMBLR_APP/Contents/Resources"
    make_agent "$ENSEMBLR_APP/Contents/Library/LaunchAgents/$ENSEMBLR_AGENT_LABEL.plist"
    make_shipit_relaunch "$ENSEMBLR_APP/Contents"
}

# Installs the relaunch-only helper at ShipIt's old resource paths. The
# framework symlink keeps the script sealed as a resource by codesign.
make_shipit_relaunch() {
    local contents=$1 shim=$1/Resources/SquirrelShim
    mkdir -p "$shim/Versions/A/Resources" "$contents/Frameworks"
    install -m 755 "$here/ensemblr/shipit-relaunch.sh" "$shim/Versions/A/Resources/ShipIt"
    ln -s A "$shim/Versions/Current"
    ln -s Versions/Current/Resources "$shim/Resources"
    ln -s ../Resources/SquirrelShim "$contents/Frameworks/Squirrel.framework"
}

check_app() {
    local binary linked_arch commands
    for binary in "${binaries[@]}"; do
        # Every architecture's load commands: an install name or an rpath.
        commands=$(otool -l -arch all "$ENSEMBLR_APP/Contents/MacOS/$binary") || fail "otool can't read $binary"
        if grep -q /nix/store <<<"$commands"; then
            fail "$binary loads from /nix/store: $(grep /nix/store <<<"$commands")"
        fi
        linked_arch=$(lipo -archs "$ENSEMBLR_APP/Contents/MacOS/$binary")
        case "$ENSEMBLR_RUST_TARGET:$linked_arch" in
        aarch64-apple-darwin:*arm64* | x86_64-apple-darwin:*x86_64*) ;;
        *) fail "$binary has architecture $linked_arch, expected $ENSEMBLR_RUST_TARGET" ;;
        esac
    done
    "$ENSEMBLR_APP/Contents/MacOS/ensemblr-daemon" --version
    "$ENSEMBLR_APP/Contents/MacOS/ensemblr-cli" --version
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
