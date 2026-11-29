#!/usr/bin/env bash
# Smoke-tests target/appimage/<App>-<version>-x86_64.AppImage in a clean
# ubuntu:24.04 container with a virtual display (ADR 0024):
#
#   1. the app starts and is still running after 20 seconds,
#   2. the CLI prints its version,
#   3. the daemon starts and is still running after 5 seconds.
#
# Usage: packaging/appimage/smoke.sh [concierge|ensemblr]
#
# It needs Docker and a built AppImage; `just appimage-smoke` and
# `just ensemblr-appimage-smoke` run it, and the release workflow can too. The
# container has no FUSE, so the AppImage runs with
# APPIMAGE_EXTRACT_AND_RUN=1. Exits 0 on a pass, 1 on a failure.
set -euo pipefail

inside=
if [ "${1-}" = --inner ]; then
    inside=1
    shift
fi
app=${1:-concierge}
root=$(cd "$(dirname "$0")/../.." 2>/dev/null && pwd || true)

case "$app" in
concierge) name=Concierge cli=concierge ;;
ensemblr) name=Ensemblr cli=ensemblr ;;
*)
    echo "smoke: unknown app '$app'; use concierge or ensemblr" >&2
    exit 1
    ;;
esac

# The libraries a desktop has and the AppImage leaves to the host (build.sh):
# the GPU stack, here Mesa's software Vulkan and GL, and PipeWire.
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
    ca-certificates
)

# inner APP NAME CLI: runs inside the container, where the AppImage is
# mounted at /appimage.
inner() {
    local app=$1 name=$2 cli=$3
    local image
    image=$(ls /appimage/"$name"-*-x86_64.AppImage)
    export APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1
    export HOME=/tmp/smoke-home XDG_RUNTIME_DIR=/tmp/smoke-run
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
    chmod 700 "$XDG_RUNTIME_DIR"

    echo "smoke: $cli version"
    "$image" cli --version

    echo "smoke: daemon"
    "$image" daemon &
    local daemon=$!
    sleep 5
    kill -0 "$daemon" || { echo "smoke: the daemon exited" >&2; exit 1; }
    kill "$daemon"
    wait "$daemon" || true

    echo "smoke: app under Xvfb for 20 s"
    Xvfb :99 -screen 0 1280x800x24 &
    local xvfb=$!
    export DISPLAY=:99
    sleep 2
    dbus-run-session -- "$image" &
    local pid=$!
    sleep 20
    if ! kill -0 "$pid"; then
        echo "smoke: the app exited within 20 s" >&2
        exit 1
    fi
    pkill -P "$pid" || true
    kill "$pid" || true
    kill "$xvfb" || true
    echo "smoke: $app passed"
}

main() {
    if [ -n "$inside" ]; then
        inner "$app" "$name" "$cli"
        return
    fi
    local version
    version=$("$root/packaging/version.sh")
    ls "$root/target/appimage/$name-$version-x86_64.AppImage" >/dev/null
    docker run --rm \
        --volume "$root/target/appimage:/appimage:ro" \
        --volume "$root/packaging/appimage/smoke.sh:/smoke.sh:ro" \
        ubuntu:24.04@sha256:73b999393d07f2bf65a40373778a44dc9a6d54ad7718d29247d8ff9413c4d6a8 \
        bash -c "export DEBIAN_FRONTEND=noninteractive; apt-get update -q >/dev/null \
            && apt-get install -y -q --no-install-recommends ${host_packages[*]} >/dev/null \
            && /smoke.sh --inner $app $name $cli"
}

main "$@"
