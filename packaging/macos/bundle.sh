#!/usr/bin/env bash
# Builds target/macos/Concierge.app from this checkout's release binaries
# (ADR 0067). It leaves the app unsigned; sign.sh signs it, and `just bundle`
# runs both.
#
# Runs on macOS inside the dev shell, which links Rust binaries against the
# system's libraries only and puts resvg on PATH for the icon. It builds for
# the Mac it runs on, unless CONCIERGE_MAC_ARCH names arm64 or x64: the release
# builds both, and x64 is cross-built on an Apple silicon runner.
#
# The bundle:
#   Contents/Info.plist                    packaging/macos/Info.plist
#   Contents/MacOS/concierge-app           the app, CFBundleExecutable
#   Contents/MacOS/concierge-daemon        and the programs the daemon finds
#   Contents/MacOS/concierge-sandbox-init  next to its own binary
#   Contents/MacOS/concierge-computer-use-mcp
#   Contents/MacOS/concierge               the terminal client (ADR 0036)
#   Contents/Resources/Concierge.icns      from packaging/linux's SVG
#   Contents/Library/LaunchAgents/dev.ensemblr.concierge.daemon.plist
#                                          the agent SMAppService registers
#   Contents/PlugIns/ConciergeShare.appex  the Share extension (ADR 0292), a
#                                          bundle of its own: concierge-share
#                                          and packaging/macos/share/Info.plist
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/macos"
out="$root/target/macos"
app="$out/Concierge.app"
cargo_target="${CARGO_TARGET_DIR:-$root/target}"
release="$cargo_target/release"
target_arguments=()
case ${CONCIERGE_MAC_ARCH:-native} in
native) ;;
arm64) target_arguments=(--target aarch64-apple-darwin) release="$cargo_target/aarch64-apple-darwin/release" ;;
x64) target_arguments=(--target x86_64-apple-darwin) release="$cargo_target/x86_64-apple-darwin/release" ;;
*) echo "bundle: CONCIERGE_MAC_ARCH is native, arm64 or x64, not $CONCIERGE_MAC_ARCH" >&2; exit 1 ;;
esac
version=$("$root/packaging/version.sh")
label=dev.ensemblr.concierge.daemon
extension="$app/Contents/PlugIns/ConciergeShare.appex"

# The Cargo packages whose binaries ship, and the binaries. The extension's
# goes in its own bundle, so it isn't among them.
packages=(concierge-daemon ensemblr-sandbox concierge-computer-use concierge-cli concierge-app concierge-share)
binaries=(concierge-app concierge-daemon concierge-sandbox-init concierge-computer-use-mcp concierge)

fail() {
    echo "bundle: $*" >&2
    exit 1
}

check_host() {
    [ "$(uname -s)" = Darwin ] || fail "the Mac app builds on macOS only"
    command -v cargo >/dev/null || fail "no cargo; run this inside the dev shell"
    command -v resvg >/dev/null || fail "no resvg; run this inside the dev shell"
}

# Builds the bundle's Cargo packages for the selected architecture and returns
# Cargo's status. The bundle is self-updating unless a package manager owns it.
build_binaries() {
    local arguments=()
    for package in "${packages[@]}"; do
        arguments+=(-p "$package")
    done
    local commit=${CONCIERGE_GIT_COMMIT:-} date=${CONCIERGE_BUILD_DATE:-}
    if [ -z "$commit" ]; then
        commit=$(git -C "$root" rev-parse --short=12 HEAD 2>/dev/null || true)
        date=$(git -C "$root" show -s --format=%cs HEAD 2>/dev/null || true)
    fi
    ENSEMBLR_BUILD_CHANNEL="${ENSEMBLR_BUILD_CHANNEL:-release}" \
        CONCIERGE_GIT_COMMIT="$commit" CONCIERGE_BUILD_DATE="$date" \
        cargo build --manifest-path "$root/Cargo.toml" --release --locked \
            ${target_arguments[@]+"${target_arguments[@]}"} "${arguments[@]}"
}

# The icon at every size macOS asks an .icns for, from the Linux app's SVG,
# which is already drawn on the macOS icon grid.
make_icon() {
    local icns=$1 iconset="$out/Concierge.iconset" size
    rm -rf "$iconset"
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        resvg --width "$size" --height "$size" \
            "$root/packaging/linux/dev.ensemblr.concierge.svg" "$iconset/icon_${size}x${size}.png"
        resvg --width $((size * 2)) --height $((size * 2)) \
            "$root/packaging/linux/dev.ensemblr.concierge.svg" "$iconset/icon_${size}x${size}@2x.png"
    done
    iconutil --convert icns --output "$icns" "$iconset"
    rm -rf "$iconset"
}

# The daemon's agent, from the same plist `just daemon-start` loads, naming
# the daemon inside the app instead of a path on this machine.
make_agent() {
    local plist=$1
    cp "$root/apps/concierge/crates/concierge-daemon/launchd/$label.plist" "$plist"
    plutil -remove ProgramArguments "$plist"
    plutil -insert BundleProgram -string Contents/MacOS/concierge-daemon "$plist"
    plutil -lint -s "$plist"
}

# The Share extension's bundle, inside the app, which has its icon by now.
make_extension() {
    mkdir -p "$extension/Contents/MacOS" "$extension/Contents/Resources"
    sed "s|@version@|$version|g" "$here/share/Info.plist" >"$extension/Contents/Info.plist"
    plutil -lint -s "$extension/Contents/Info.plist"
    cp "$release/concierge-share" "$extension/Contents/MacOS/concierge-share"
    cp "$app/Contents/Resources/Concierge.icns" "$extension/Contents/Resources/Concierge.icns"
}

# Builds the app at $app from the binaries in $release, replacing one that is
# there. It is unsigned, and incomplete when this fails.
make_app() {
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Library/LaunchAgents"
    sed "s|@version@|$version|g" "$here/Info.plist" >"$app/Contents/Info.plist"
    plutil -lint -s "$app/Contents/Info.plist"
    printf 'APPL????' >"$app/Contents/PkgInfo"
    for binary in "${binaries[@]}"; do
        cp "$release/$binary" "$app/Contents/MacOS/$binary"
    done
    make_icon "$app/Contents/Resources/Concierge.icns"
    make_agent "$app/Contents/Library/LaunchAgents/$label.plist"
    make_extension
}

# Asks every program for its version, and refuses a binary that loads a
# library from /nix/store, which no other Mac has, by its install name or an
# rpath: the load commands of every architecture. Only macOS can start the
# extension, so it isn't asked for its version.
check_app() {
    local program commands
    for program in "${binaries[@]/#/$app/Contents/MacOS/}" "$extension/Contents/MacOS/concierge-share"; do
        commands=$(otool -l -arch all "$program") || fail "otool can't read $program"
        if grep -q /nix/store <<<"$commands"; then
            fail "$program loads from /nix/store: $(grep /nix/store <<<"$commands")"
        fi
    done
    "$app/Contents/MacOS/concierge-daemon" --version
    "$app/Contents/MacOS/concierge" --version
    "$app/Contents/MacOS/concierge-app" --version
}

main() {
    check_host
    build_binaries
    make_app
    check_app
    echo "bundle: built $app ($(du -sh "$app" | cut -f1)), not signed yet"
}

main "$@"
