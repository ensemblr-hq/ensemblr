#!/usr/bin/env bash
# Runs `just check` for the current tree on a shared Linux host over SSH, from
# a Mac, and cleans up after itself. The host is the household's server
# (BigTasty by default), so everything here is careful about what it touches.
#
# Usage: scripts/linux-remote.sh preflight
#        scripts/linux-remote.sh check [SHA]
#        scripts/linux-remote.sh clean
#
# Environment:
#   ENSEMBLR_LINUX_HOST  the SSH host; default bigtasty. Letters, digits and
#                        . _ @ - only, and never a leading dash.
#   LINUX_WORKTREE       the worktree to name the remote folder after, when
#                        this runs from a temporary copy of it (a signoff).
#   KEEP                 set to keep the copied sources; `target/` always goes.
#   CONCIERGE_REQUIRE_SANDBOX, ENSEMBLR_REQUIRE_SSHD   passed on when set.
#
# Every remote folder is ~/ensemblr-ci/<worktree name>-<hash of its path>,
# plus -signoff-<commit> for a signoff, built from [A-Za-z0-9._-] only, so no
# name needs quoting in any of the shells it passes through, and two worktrees
# with the same leaf name, or one with spaces in it, never share a folder.
# A deletion happens only after the folder's real path is checked to be inside
# ~/ensemblr-ci. A run holds a lock there, so heavy runs queue on the host
# instead of filling its disk side by side. The check runs on a terminal
# (ssh -tt), so Ctrl-C or a dropped connection hangs up on the remote build,
# and the cleanup kills whatever still runs from the folder before deleting it.
set -euo pipefail

host=${ENSEMBLR_LINUX_HOST:-bigtasty}
remote_root=ensemblr-ci
ssh_options=(-o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=4)

fail() {
    echo "linux-remote: $*" >&2
    exit 1
}

# validate_host: refuses a host that ssh could read as an option or a command.
validate_host() {
    [[ $host =~ ^[A-Za-z0-9][A-Za-z0-9._@-]*$ ]] || fail "'$host' isn't a plain SSH host name"
}

# preflight: exits 1 when the host doesn't answer, before anything is posted.
preflight() {
    validate_host
    ssh "${ssh_options[@]}" "$host" true || fail "$host is unreachable"
}

# folder_prefix: prints this worktree's remote folder name, without a commit.
folder_prefix() {
    local worktree=${LINUX_WORKTREE:-$(git rev-parse --show-toplevel)}
    local leaf hash
    leaf=$(basename "$worktree" | tr -c 'A-Za-z0-9._-' '-' | cut -c1-40)
    hash=$(printf '%s' "$worktree" | cksum | cut -d' ' -f1)
    printf '%s-%s' "$leaf" "$hash"
}

# remove_remote PREFIX KEEP: on the host, ends every process whose working
# directory is in the folders named PREFIX and PREFIX-signoff-*, then deletes
# their `target/`, and the folders too unless KEEP is not empty. Refuses a
# folder that isn't inside ~/ensemblr-ci once its links are resolved.
remove_remote() {
    local prefix=$1 flag=0
    [ -z "$2" ] || flag=1
    # The script is quoted, so the host's shell never sees these expansions.
    # shellcheck disable=SC2016
    ssh "${ssh_options[@]}" "$host" bash -s -- "$prefix" "$flag" <<'REMOTE' ||
set -euo pipefail
prefix=$1 keep=$2
kill_in() {
    local signal=$1 folder=$2 entry cwd
    for entry in /proc/[0-9]*; do
        cwd=$(readlink "$entry/cwd" 2>/dev/null || true)
        case "$cwd" in
        "$folder" | "$folder"/*) kill "-$signal" "${entry#/proc/}" 2>/dev/null || true ;;
        esac
    done
}
case "$prefix" in '' | . | .. | *[!A-Za-z0-9._-]*) echo "bad folder name" >&2; exit 1 ;; esac
root=$HOME/ensemblr-ci
[ -d "$root" ] || exit 0
root=$(realpath -- "$root")
for folder in "$root/$prefix" "$root/$prefix"-signoff-*; do
    [ -d "$folder" ] || continue
    [ ! -L "$folder" ] || { echo "refusing the link $folder" >&2; continue; }
    real=$(realpath -- "$folder")
    case "$real" in "$root"/?*) ;; *) echo "refusing $real, outside $root" >&2; continue ;; esac
    kill_in TERM "$real"
    sleep 3
    kill_in KILL "$real"
    sleep 1
    rm -rf -- "$real/target"
    [ "$keep" = 1 ] || rm -rf -- "$real"
done
REMOTE
        echo "linux-remote: could not clean $host:$remote_root/$prefix*" >&2
}

# The folder and the ssh process of a run, which the cleanup reads at exit.
dir=
ssh_pid=

# cleanup: stops the remote build, then removes what it left.
cleanup() {
    trap - EXIT INT TERM HUP
    [ -z "$ssh_pid" ] || kill "$ssh_pid" 2>/dev/null || true
    [ -z "$dir" ] || remove_remote "$dir" "${KEEP-}"
}

# check_tree [SHA]: copies the current directory to the host and runs
# `just check` there; with SHA, the folder is that commit's own. Exits with
# the check's status.
check_tree() {
    local sha=${1-} prefix
    prefix=$(folder_prefix)
    dir=$prefix
    if [ -n "$sha" ]; then
        [[ $sha =~ ^[0-9a-f]{7,64}$ ]] || fail "'$sha' isn't a commit id"
        dir=$prefix-signoff-${sha:0:12}
    fi
    local env_prefix=""
    [ -z "${CONCIERGE_REQUIRE_SANDBOX-}" ] || env_prefix+="CONCIERGE_REQUIRE_SANDBOX=1 "
    [ -z "${ENSEMBLR_REQUIRE_SSHD-}" ] || env_prefix+="ENSEMBLR_REQUIRE_SSHD=1 "

    trap cleanup EXIT
    trap 'exit 130' INT TERM HUP

    ssh "${ssh_options[@]}" "$host" mkdir -p "$remote_root/$dir"
    rsync -a --delete --filter=':- .gitignore' --exclude=.git --exclude=/target \
        -e "ssh ${ssh_options[*]}" ./ "$host:$remote_root/$dir/"

    local remote_command
    # shellcheck disable=SC2016
    remote_command="bash -lc 'exec 9>\$HOME/$remote_root/.lock && flock 9 && cd \$HOME/$remote_root/$dir && (test -d .git || git init -q) && git add -A && ${env_prefix}nix develop -c just check'"
    ssh -tt "${ssh_options[@]}" "$host" "$remote_command" </dev/null &
    ssh_pid=$!
    local status=0
    wait "$ssh_pid" || status=$?
    ssh_pid=""
    return "$status"
}

main() {
    local command=${1-}
    shift || true
    validate_host
    case "$command" in
    preflight) preflight ;;
    check)
        preflight
        check_tree "$@"
        ;;
    clean)
        preflight
        remove_remote "$(folder_prefix)" ""
        ;;
    *) fail "usage: linux-remote.sh preflight | check [SHA] | clean" ;;
    esac
}

main "$@"
