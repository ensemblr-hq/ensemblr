#!/usr/bin/env bash
# Smoke-tests target/appimage/<App>-<version>-x86_64.AppImage in a clean
# ubuntu:24.04 container with a virtual display (ADR 0024).
#
# Usage: packaging/appimage/smoke.sh [concierge|ensemblr]
#
# The image is copied to a renamed path, as an updater's swap leaves it, and
# started with fresh state and no daemon running. Per mode it asserts:
#
#   1. the CLI prints its version;
#   2. the app is still running after 20 seconds;
#   3. Ensemblr only: the app started its own daemon, `cli` reaches it, and
#      once the app is killed the daemon still runs and still answers. Its
#      files must not die with the app's mount or unpacked copy. Concierge's
#      app leaves its daemon to systemd, which the container has no use for,
#      so there the daemon is started by hand and must stay up for 5 seconds.
#
# The modes are `fuse`, the AppImage mounting itself, when the host has
# /dev/fuse to give the container, and `extract`, APPIMAGE_EXTRACT_AND_RUN=1
# without NO_CLEANUP, which is how Ensemblr is run where there is no FUSE.
# Without /dev/fuse on the host only `extract` runs, and it says so.
#
# It needs Docker and a built AppImage on x86-64 Linux; `just appimage-smoke`
# and `just ensemblr-appimage-smoke` run it, and the release workflow can too.
# Exits 0 on a pass, 1 on a failure.
set -euo pipefail

inside=
if [ "${1-}" = --inner ]; then
    inside=1
    shift
fi
app=${1:-concierge}

case "$app" in
concierge) name=Concierge app_binary=concierge-app daemon_binary=concierge-daemon cli_probe=defaults ;;
ensemblr) name=Ensemblr app_binary=ensemblr-app daemon_binary=ensemblr-daemon cli_probe="project list" ;;
*)
    echo "smoke: unknown app '$app'; use concierge or ensemblr" >&2
    exit 1
    ;;
esac

# What a desktop has and the AppImage leaves to the host (build.sh): the GPU
# stack, here Mesa's software Vulkan and GL, PipeWire, and FUSE.
host_packages=(
    xvfb
    libvulkan1
    mesa-vulkan-drivers
    libegl1
    libgl1
    libgbm1
    libpipewire-0.3-0t64
    libfontconfig1
    libfreetype6
    libx11-6
    libxcb1
    libwayland-client0
    libxkbcommon0
    libxkbcommon-x11-0
    dbus-x11
    fuse3
    procps
    ca-certificates
)

fail() {
    echo "smoke: $*" >&2
    exit 1
}

# daemon_pids: the process ids of the daemon's binary, wherever its copy of
# the AppImage is mounted or unpacked; not the AppImage runtime that waits on
# it.
daemon_pids() {
    pgrep -f "/usr/bin/$daemon_binary( |\$)" || true
}

# stop_all: ends every process of this app, so the next mode starts clean.
stop_all() {
    pkill -f "/usr/bin/($app_binary|$daemon_binary)( |\$)" || true
    pkill -f "smoke-copy/$name.AppImage" || true
    sleep 2
}

# run_mode MODE IMAGE: one pass of the checks above, with `fuse` or `extract`.
run_mode() {
    local mode=$1 image=$2
    echo "smoke: --- $app, $mode mode"
    export HOME=/tmp/smoke-$mode-home XDG_RUNTIME_DIR=/tmp/smoke-$mode-run
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "/tmp/smoke-copy-$mode"
    chmod 700 "$XDG_RUNTIME_DIR"
    unset APPIMAGE_EXTRACT_AND_RUN NO_CLEANUP
    if [ "$mode" = extract ]; then
        export APPIMAGE_EXTRACT_AND_RUN=1
        [ "$app" = ensemblr ] || export NO_CLEANUP=1
    fi
    local copy=/tmp/smoke-copy-$mode/smoke-copy/$name.AppImage
    mkdir -p "$(dirname "$copy")"
    cp "$image" "$copy"

    echo "smoke: the CLI's version"
    "$copy" cli --version

    if [ "$app" = concierge ]; then
        "$copy" daemon &
        local hand=$!
        sleep 5
        kill -0 "$hand" || fail "the daemon exited within 5 s"
        kill "$hand" || true
        stop_all
    else
        [ -z "$(daemon_pids)" ] || fail "a daemon is running before the app started"
    fi

    echo "smoke: the app for 20 s"
    dbus-run-session -- "$copy" &
    local launcher=$!
    sleep 20
    kill -0 "$launcher" || fail "the app exited within 20 s"
    if [ "$app" = ensemblr ]; then
        [ -n "$(daemon_pids)" ] || fail "the app did not start its daemon"
        # shellcheck disable=SC2086
        "$copy" cli $cli_probe >/dev/null || fail "the CLI can't reach the app's daemon"
        pkill -f "/usr/bin/$app_binary( |\$)" || fail "no app process to kill"
        wait "$launcher" || true
        sleep 3
        [ -n "$(daemon_pids)" ] || fail "the daemon died with the app"
        # shellcheck disable=SC2086
        "$copy" cli $cli_probe >/dev/null || fail "the daemon stopped answering after the app was killed"
    fi
    stop_all
    echo "smoke: $app $mode passed"
}

# inner IMAGE MODE...: runs inside the container, where the AppImage is in
# /appimage.
inner() {
    local image=/appimage/$1
    shift
    [ -f "$image" ] || fail "$image isn't there"
    Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
    export DISPLAY=:99
    sleep 2
    local mode
    for mode in "$@"; do
        run_mode "$mode" "$image"
    done
}

# main: on the host, starts the container; inside it, runs the checks.
main() {
    if [ -n "$inside" ]; then
        shift
        inner "$@"
        return
    fi
    [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || fail "needs x86-64 Linux with Docker"
    local root version file
    root=$(cd "$(dirname "$0")/../.." && pwd)
    version=$("$root/packaging/version.sh")
    file=$name-$version-x86_64.AppImage
    [ -f "$root/target/appimage/$file" ] || fail "build $root/target/appimage/$file first"
    local docker_options=() modes=(extract)
    if [ -e /dev/fuse ]; then
        docker_options=(--device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined)
        modes=(fuse extract)
    else
        echo "smoke: this host has no /dev/fuse, so the FUSE path isn't tested"
    fi
    docker run --rm "${docker_options[@]}" \
        --volume "$root/target/appimage:/appimage:ro" \
        --volume "$root/packaging/appimage/smoke.sh:/smoke.sh:ro" \
        ubuntu:24.04@sha256:73b999393d07f2bf65a40373778a44dc9a6d54ad7718d29247d8ff9413c4d6a8 \
        bash -c "export DEBIAN_FRONTEND=noninteractive; apt-get update -q >/dev/null \
            && apt-get install -y -q --no-install-recommends ${host_packages[*]} >/dev/null \
            && /smoke.sh --inner $app $file ${modes[*]}"
}

main "$@"
