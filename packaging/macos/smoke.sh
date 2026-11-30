#!/usr/bin/env bash
# Opens each app from both the installer DMG and the update zip. Checks
# Gatekeeper, the version printed by the CLI and 20 seconds of startup.
#
#   packaging/macos/smoke.sh <dir> <arch>
#
# <dir> holds the DMGs and update zips; <arch> is arm64 or x64. x64 runs under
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

# Prints its arguments to stderr and exits with status 1.
fail() {
    echo "smoke: $*" >&2
    exit 1
}

# Detaches any mounted DMG and removes the scratch directory on exit.
cleanup() {
    if [ -n "$mount" ]; then
        hdiutil detach "$mount" -force >/dev/null 2>&1 || true
    fi
    if [ -n "$scratch" ]; then
        rm -rf "$scratch"
    fi
}

# Copies bundle $1.app from the DMG at $2 into directory $3.
unpack_dmg() {
    local name=$1
    mount="$scratch/mount-$name"
    mkdir -p "$mount"
    hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$2" >/dev/null
    ditto "$mount/$name.app" "$3/$name.app"
    hdiutil detach "$mount" >/dev/null
    mount=""
}

# Checks the app at $1 using the GUI and CLI named by $2 and $3, with an
# isolated home in $4. Gatekeeper accepts it, the CLI prints the version,
# and the app stays up for $seconds.
smoke_app() {
    local app=$1 app_binary=$2 cli=$3 home=$4 prefix=() output reported_version pid
    if [ "$arch" = x64 ] && [ "$(uname -m)" = arm64 ]; then
        prefix=(/usr/bin/arch -x86_64)
    fi
    if [ "$dry_run" != 1 ]; then
        xcrun stapler validate "$app"
        spctl -a -t exec -vv "$app"
    fi
    output=$(HOME="$home" "${prefix[@]+"${prefix[@]}"}" "$app/Contents/MacOS/$cli" --version) ||
        fail "$app's $cli exited with an error"
    read -r _ reported_version _ <<<"$output"
    [ "$reported_version" = "$version" ] || fail "$app's $cli says '$output', expected $version"
    echo "smoke: $app's $cli says '$output'"

    HOME="$home" "${prefix[@]+"${prefix[@]}"}" "$app/Contents/MacOS/$app_binary" \
        >"$home/app.log" 2>&1 &
    pid=$!
    sleep "$seconds"
    if ! kill -0 "$pid" 2>/dev/null; then
        cat "$home/app.log" >&2
        fail "$app stopped within $seconds seconds"
    fi
    kill "$pid" || true
    wait "$pid" 2>/dev/null || true
    pkill -f "$app/Contents/MacOS" || true
    echo "smoke: $app ($arch) was still running after $seconds seconds"
}

# Smoke-tests bundle $1.app with GUI $2 and CLI $3 from downloads
# with file prefix $4.
smoke_artifacts() {
    local name=$1 app_binary=$2 cli=$3 asset=$4
    mkdir -p "$scratch/dmg-$name/home" "$scratch/zip-$name/home"
    unpack_dmg "$name" "$dir/$asset-$version-$arch.dmg" "$scratch/dmg-$name"
    smoke_app "$scratch/dmg-$name/$name.app" "$app_binary" "$cli" "$scratch/dmg-$name/home"
    ditto -x -k "$dir/$asset-$version-darwin-$arch.zip" "$scratch/zip-$name"
    smoke_app "$scratch/zip-$name/$name.app" "$app_binary" "$cli" "$scratch/zip-$name/home"
}

# Checks that the runner and architecture are supported, then tests both apps.
main() {
    case $arch in
    arm64 | x64) ;;
    *) fail "the architecture is arm64 or x64, not $arch" ;;
    esac
    [ "$(uname -s)" = Darwin ] || fail "this runs on macOS"
    scratch=$(mktemp -d)
    trap cleanup EXIT
    sw_vers
    smoke_artifacts Concierge concierge-app concierge EnsemblrConcierge
    smoke_artifacts Ensemblr ensemblr-app ensemblr Ensemblr
}

main "$@"
