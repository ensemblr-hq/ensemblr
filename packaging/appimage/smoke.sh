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
#   3. Ensemblr only: the app started exactly one daemon, whose environment has
#      no ARGV0, OWD, APPIMAGE_EXTRACT_AND_RUN or NO_CLEANUP, keeps APPIMAGE and
#      APPDIR, and has the caller's TMPDIR. The daemon is reached with a
#      connect-only `cli --socket` call, which can't start a replacement. In
#      extraction modes, Linear's configured command leaves the app's files in
#      place. Then
#      the app is killed. The daemon must have the same PID, an executable
#      that isn't "(deleted)", readable usr/bin files in a folder other than the
#      app's, and answer the same connect-only call on the same socket.
#      Concierge's app leaves its daemon to systemd, which the container has no
#      use for, so there the daemon is started by hand and must stay up for 5
#      seconds.
#
# The modes are `fuse`, the AppImage mounting itself, when the host has
# /dev/fuse to give the container; `extract`, APPIMAGE_EXTRACT_AND_RUN=1 with
# NO_CLEANUP=1; and `flag`, the AppImage runtime's
# --appimage-extract-and-run argument, which
# sets no variable. Without /dev/fuse on the host `fuse` is skipped, and it says
# so.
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
concierge) name=Concierge asset=EnsemblrConcierge app_binary=concierge-app daemon_binary=concierge-daemon cli_probe=defaults ;;
ensemblr) name=Ensemblr asset=Ensemblr app_binary=ensemblr-app daemon_binary=ensemblr-daemon cli_probe="project list" ;;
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
    python3
    iproute2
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

# one_daemon: prints the process id of the one daemon running; fails when there
# are none or several.
one_daemon() {
    local pids
    pids=$(daemon_pids)
    [ -n "$pids" ] || fail "no daemon is running"
    [ "$(printf '%s\n' "$pids" | wc -l)" -eq 1 ] || fail "more than one daemon is running: $pids"
    printf '%s\n' "$pids"
}

# daemon_socket PID: prints the path of the unix socket process PID listens on.
daemon_socket() {
    ss -xlnp | awk -v pid="pid=$1," '$5 ~ /\/daemon\.sock$/ && index($0, pid) { print $5; exit }'
}

# environment PID: prints process PID's environment, one NAME=value per line.
environment() {
    tr '\0' '\n' <"/proc/$1/environ"
}

# check_environment LABEL PID: fails when process PID has a runtime variable
# AppRun should have removed, or lacks APPIMAGE, APPDIR or the caller's TMPDIR.
check_environment() {
    local label=$1 env
    env=$(environment "$2")
    if printf '%s\n' "$env" | grep -Eq '^(ARGV0|OWD|APPIMAGE_EXTRACT_AND_RUN|NO_CLEANUP)='; then
        fail "the $label has a runtime variable in its environment"
    fi
    printf '%s\n' "$env" | grep -q '^APPIMAGE=' || fail "the $label lost APPIMAGE"
    printf '%s\n' "$env" | grep -q '^APPDIR=' || fail "the $label lost APPDIR"
    printf '%s\n' "$env" | grep -qx "TMPDIR=$TMPDIR" || fail "the $label doesn't have the caller's TMPDIR"
}

# check_files LABEL PID: fails if the Ensemblr process runs from a deleted
# executable or any of the three packaged binaries is unreadable.
check_files() {
    local label=$1 exe bin file
    exe=$(readlink "/proc/$2/exe") || fail "cannot read the $label executable"
    case "$exe" in
    *" (deleted)") fail "the $label runs from a deleted file: $exe" ;;
    esac
    [ -r "$exe" ] || fail "the $label executable is unreadable: $exe"
    bin=$(dirname "$exe")
    for file in "$bin/$app_binary" "$bin/$daemon_binary" "$bin/ensemblr"; do
        [ -r "$file" ] || fail "the $label's $file can't be read"
    done
}

# probe IMAGE SOCKET FLAGS...: a connect-only CLI call against SOCKET, which
# starts no daemon; fails when nothing answers.
probe() {
    local image=$1 socket=$2
    shift 2
    # shellcheck disable=SC2086
    timeout 60 "$image" "$@" cli $cli_probe --socket "$socket" >/dev/null || fail "nothing answers on $socket"
}

# check_linear_extracted SOCKET APP_PID BIN: runs the configured Linear command
# without an issue so it exits at usage validation, then checks the running app.
check_linear_extracted() {
    local socket=$1 app_pid=$2 bin=$3
    timeout 60 "$bin/ensemblr" --socket "$socket" linear setup-script >/dev/null ||
        fail "could not set up Linear's custom script"
    env -u APPIMAGE_EXTRACT_AND_RUN -u NO_CLEANUP -u LINEAR_ISSUE_IDENTIFIER \
        python3 - "$HOME/.linear/coding-tools.json" <<'PYTHON'
import json
import subprocess
import sys

with open(sys.argv[1]) as config:
    entry = json.load(config)["openIssue"]
result = subprocess.run([entry["path"], *entry["args"]], timeout=60, check=False)
if result.returncode != 2:
    raise SystemExit(f"Linear command exited {result.returncode}, expected usage exit 2")
PYTHON
    check_files app "$app_pid"
}

# check_daemon_after_app_kill IMAGE SOCKET PID EXE APPDIR FLAGS...: the daemon
# is the one it was, from files that are still there, and still answers.
check_daemon_after_app_kill() {
    local image=$1 socket=$2 pid=$3 exe=$4 app_dir=$5
    shift 5
    [ "$(one_daemon)" = "$pid" ] || fail "the daemon is not process $pid after the app was killed"
    [ "$(readlink "/proc/$pid/exe")" = "$exe" ] || fail "the daemon's executable changed"
    [ "$(dirname "$exe")" != "$app_dir" ] || fail "the daemon runs from the app's own copy of the image"
    check_files daemon "$pid"
    [ "$(daemon_socket "$pid")" = "$socket" ] || fail "the daemon no longer listens on $socket"
    probe "$image" "$socket" "$@"
}

# check_ensemblr_daemon IMAGE LAUNCHER FLAGS...: the Ensemblr half of a mode,
# once the app has run for 20 s: the daemon's environment and files, then the
# app is killed and the daemon has to outlive it.
check_ensemblr_daemon() {
    local image=$1 launcher=$2 pid socket exe app_pid app_dir
    shift 2
    pid=$(one_daemon)
    socket=$(daemon_socket "$pid")
    [ -n "$socket" ] || fail "the daemon listens on no socket"
    exe=$(readlink "/proc/$pid/exe")
    app_pid=$(pgrep -f "/usr/bin/$app_binary( |\$)" | head -n 1)
    [ -n "$app_pid" ] || fail "no app process to kill"
    app_dir=$(dirname "$(readlink "/proc/$app_pid/exe")")
    check_environment "daemon" "$pid"
    check_environment "app" "$app_pid"
    check_files daemon "$pid"
    [ -f "${XDG_DATA_HOME:-$HOME/.local/share}/dev.ensemblr.app/store.sqlite3" ] ||
        fail "the daemon did not open its store under dev.ensemblr.app"
    if [ "${NO_CLEANUP:-}" = 1 ] || [ "${1-}" = --appimage-extract-and-run ]; then
        check_linear_extracted "$socket" "$app_pid" "$app_dir"
        NO_CLEANUP=1 probe "$image" "$socket" "$@"
        check_files app "$app_pid"
    else
        probe "$image" "$socket" "$@"
    fi
    kill "$app_pid"
    wait "$launcher" || true
    sleep 3
    check_daemon_after_app_kill "$image" "$socket" "$pid" "$exe" "$app_dir" "$@"
}

# run_mode MODE IMAGE: one pass of the checks above, with `fuse`, `extract` or
# `flag`.
run_mode() {
    local mode=$1 image=$2 flags=()
    echo "smoke: --- $app, $mode mode"
    export HOME=/tmp/smoke-$mode-home XDG_RUNTIME_DIR=/tmp/smoke-$mode-run TMPDIR=/tmp/smoke-$mode-tmp
    mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$TMPDIR" "/tmp/smoke-copy-$mode"
    chmod 700 "$XDG_RUNTIME_DIR"
    unset APPIMAGE_EXTRACT_AND_RUN NO_CLEANUP
    case "$mode" in
    extract)
        export APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1
        ;;
    flag)
        flags=(--appimage-extract-and-run)
        [ "$app" = ensemblr ] || export NO_CLEANUP=1
        ;;
    esac
    local copy=/tmp/smoke-copy-$mode/smoke-copy/$name.AppImage
    mkdir -p "$(dirname "$copy")"
    cp "$image" "$copy"

    echo "smoke: the CLI's version"
    "$copy" "${flags[@]}" cli --version

    if [ "$app" = concierge ]; then
        "$copy" "${flags[@]}" daemon &
        local hand=$!
        sleep 5
        kill -0 "$hand" || fail "the daemon exited within 5 s"
        local pid
        pid=$(one_daemon)
        check_environment "daemon" "$pid"
        environment "$pid" | grep -Fx "APPIMAGE=$copy" >/dev/null ||
            fail "the daemon's APPIMAGE does not point to $copy"
        kill "$hand" || true
        stop_all
    else
        [ -z "$(daemon_pids)" ] || fail "a daemon is running before the app started"
    fi

    echo "smoke: the app for 20 s"
    dbus-run-session -- "$copy" "${flags[@]}" &
    local launcher=$!
    sleep 20
    kill -0 "$launcher" || fail "the app exited within 20 s"
    if [ "$app" = ensemblr ]; then
        check_ensemblr_daemon "$copy" "$launcher" "${flags[@]}"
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
    file=$asset-$version-x86_64.AppImage
    [ -f "$root/target/appimage/$file" ] || fail "build $root/target/appimage/$file first"
    local docker_options=() modes=(extract flag)
    if [ -e /dev/fuse ]; then
        docker_options=(--device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined)
        modes=(fuse "${modes[@]}")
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
