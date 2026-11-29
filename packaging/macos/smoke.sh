#!/usr/bin/env bash
# Opens each app of a release the way a user's Mac does, to prove the macOS 14
# minimum and the architecture (ADR 0221): mounts the DMG, copies the app out,
# starts it, and checks that it is still running after 20 seconds and that its
# CLI prints the version.
#
#   packaging/macos/smoke.sh <dir> <arch>
#
# <dir> holds the DMGs the release made; <arch> is arm64 or x64. x64 runs under
# Rosetta (`arch -x86_64`) on an Apple silicon Mac. With RELEASE_DRY_RUN=1 the
# apps are signed ad hoc, so the Gatekeeper and ticket checks are skipped.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
dir=${1:?usage: smoke.sh <dir> <arch>}
arch=${2:?usage: smoke.sh <dir> <arch>}
dry_run=${RELEASE_DRY_RUN:-0}
version=$("$root/packaging/version.sh")
# How long an app has to stay up.
seconds=20
scratch=""
mount=""

fail() {
    echo "smoke: $*" >&2
    exit 1
}

cleanup() {
    if [ -n "$mount" ]; then
        hdiutil detach "$mount" -force >/dev/null 2>&1 || true
    fi
    if [ -n "$scratch" ]; then
        rm -rf "$scratch"
    fi
}

# Copies $1.app out of the DMG into the scratch folder.
unpack() {
    local name=$1
    mount="$scratch/mount-$name"
    mkdir -p "$mount"
    hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dir/$name-$version-$arch.dmg" >/dev/null
    ditto "$mount/$name.app" "$scratch/$name.app"
    hdiutil detach "$mount" >/dev/null
    mount=""
}

# Checks one app: Gatekeeper accepts it, its CLI prints the version, and it is
# still running $seconds after it starts.
smoke_app() {
    local name=$1 app_binary=$2 cli=$3 app prefix=() output pid
    app="$scratch/$name.app"
    unpack "$name"
    if [ "$arch" = x64 ] && [ "$(uname -m)" = arm64 ]; then
        prefix=(/usr/bin/arch -x86_64)
    fi
    if [ "$dry_run" != 1 ]; then
        xcrun stapler validate "$app"
        spctl -a -t exec -vv "$app"
    fi
    output=$("${prefix[@]+"${prefix[@]}"}" "$app/Contents/MacOS/$cli" --version) ||
        fail "$name's $cli exited with an error"
    grep -q "$version" <<<"$output" || fail "$name's $cli says '$output', not $version"
    echo "smoke: $name's $cli says '$output'"

    HOME="$scratch/home-$name" "${prefix[@]+"${prefix[@]}"}" "$app/Contents/MacOS/$app_binary" \
        >"$scratch/$name.log" 2>&1 &
    pid=$!
    sleep "$seconds"
    if ! kill -0 "$pid" 2>/dev/null; then
        cat "$scratch/$name.log" >&2
        fail "$name stopped within $seconds seconds"
    fi
    kill "$pid" || true
    wait "$pid" 2>/dev/null || true
    pkill -f "$app/Contents/MacOS" || true
    echo "smoke: $name ($arch) was still running after $seconds seconds"
}

main() {
    case $arch in
    arm64 | x64) ;;
    *) fail "the architecture is arm64 or x64, not $arch" ;;
    esac
    [ "$(uname -s)" = Darwin ] || fail "this runs on macOS"
    scratch=$(mktemp -d)
    trap cleanup EXIT
    mkdir -p "$scratch/home-Concierge" "$scratch/home-Ensemblr"
    sw_vers
    smoke_app Concierge concierge-app concierge
    smoke_app Ensemblr ensemblr-app ensemblr
}

main "$@"
