#!/usr/bin/env bash
# Runs a Linux check in a private ~/ensemblr-ci/run-* directory on the host.
# The host holds one lock across the copy, check and cleanup. KEEP retains
# the sources after the check, but target/ always goes.
#
# Usage: scripts/linux-remote.sh preflight | check | clean
set -euo pipefail

host=${ENSEMBLR_LINUX_HOST:-bigtasty}
ssh_options=(-o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=4)
scratch=
ssh_pid=
copy_pid=

# Prints the error arguments and exits with an incomplete check.
fail() {
    echo "linux-remote: $*" >&2
    exit 125
}

# Quotes one argument for the login shell on the other end of SSH.
quote() {
    printf "'%s'" "${1//\'/\'\\\'\'}"
}

# Prints the SSH command for ACTION. The host and client handshake on
# stdio. A check exits 42 if `just check` completed and failed.
host_command() {
    local action=$1 script
    # shellcheck disable=SC2016
    script=$(cat <<'REMOTE'
set -euo pipefail
umask 077
root=$HOME/ensemblr-ci
[[ ! -L $root ]] || { echo "linux-remote: refusing symlink $root" >&2; exit 125; }
mkdir -p -- "$root"
[[ -d $root && -O $root && ! -L $root && ! -L $root/.lock ]] || exit 125
echo "linux-remote: waiting for the host lock (if another run is active)" >&2
cd -- "$root"
flock -o -w 10800 .lock bash --noprofile --norc -s -- "$@" 3<&0 <<'LOCKED'
set -euo pipefail
action=$1 keep=$2 sandbox=$3 sshd=$4

# Waits for the client to authorize work, or returns failure on disconnect.
await_ready() {
    local message
    while IFS= read -r -t 15 message <&3; do
        case "$message" in ready) return 0 ;; pulse) ;; *) break ;; esac
    done
    return 125
}

if [[ $action == clean ]]; then
    printf '%s\n' clean
    await_ready
    status=0
    for dir in run-????????; do
        [[ $dir =~ ^run-[a-zA-Z0-9]{8}$ ]] || continue
        if [[ -L $dir ]]; then
            echo "linux-remote: refusing symlink $PWD/$dir" >&2
            status=125
        elif [[ -d $dir ]]; then
            find "$dir" -xdev -depth -delete || status=125
        fi
    done
    exit "$status"
fi

dir=$(mktemp -d run-XXXXXXXX)
scope=
check_pid=
watcher_pid=

# Stops this run's check and removes its build products and, unless KEEP
# was set, its sources. The lock stays with the parent until this exits.
cleanup() {
    trap '' HUP INT TERM
    if [[ -n $watcher_pid ]]; then
        kill "$watcher_pid" 2>/dev/null || true
        wait "$watcher_pid" 2>/dev/null || true
    fi
    if [[ -n $check_pid ]]; then
        kill -TERM "$check_pid" 2>/dev/null || true
        if [[ -n $scope ]]; then
            systemctl --user stop "$scope" 2>/dev/null || true
        fi
        wait "$check_pid" 2>/dev/null || true
        kill -KILL -- "-$check_pid" 2>/dev/null || true
    fi
    if [[ -L $dir ]]; then
        echo "linux-remote: refusing to clean symlink $PWD/$dir" >&2
        return
    fi
    if ! flock -o "$dir/.copy.lock" bash --noprofile --norc -ec '
        rm -f -- "$1/.copy-receive"
        if [[ -n $2 ]]; then
            rm -f -- "$1/.copy.lock"
            set -- "$1/target"
        fi
        if [[ -e $1 || -L $1 ]]; then find "$1" -xdev -depth -delete; fi
    ' bash "$dir" "$keep"; then
        echo "linux-remote: could not clean $PWD/$dir" >&2
    fi
}

# Signals SUPERVISOR when the client stops sending heartbeats on fd 3.
watch_connection() {
    local supervisor=$1 message
    while IFS= read -r -t 15 message <&3 && [[ $message == pulse ]]; do :; done
    kill -TERM "$supervisor" 2>/dev/null || true
}

trap cleanup EXIT
trap 'exit 130' HUP INT TERM
cat > "$dir/.copy-receive" <<'RECEIVE'
set -euo pipefail
exec rsync "$@"
RECEIVE
printf '%s\n' "$dir"
await_ready
[[ -d $dir && ! -L $dir ]] || exit 125
flock -o "$dir/.copy.lock" rm -f -- "$dir/.copy-receive" "$dir/.copy.lock"

if [[ -n $sandbox ]]; then export CONCIERGE_REQUIRE_SANDBOX=1; fi
if [[ -n $sshd ]]; then export ENSEMBLR_REQUIRE_SSHD=1; fi
supervisor=(setsid timeout --kill-after=10s 3h)
if systemctl --user show --property=Version >/dev/null 2>&1; then
    scope=ensemblr-ci-$dir.scope
    supervisor+=(systemd-run --user --quiet --scope "--unit=$scope" -p RuntimeMaxSec=3h)
fi
"${supervisor[@]}" bash --noprofile --norc -c '
    cd -- "$1" && git init -q && git add -A || exit 125
    exec nix develop -c bash --noprofile --norc -c "
        status=0
        just check || status=\$?
        case \$status in
            0|129|130|143|255) exit \"\$status\" ;;
            *) exit 42 ;;
        esac
    "
' bash "$dir" </dev/null 3<&- &
check_pid=$!
watch_connection "$$" &
watcher_pid=$!
status=0
wait "$check_pid" || status=$?
case "$status" in
    0|42|129|130|143|255) exit "$status" ;;
    *) exit 125 ;;
esac
LOCKED
REMOTE
)
    printf 'bash --noprofile --norc -c %s bash %s %s %s %s' "$(quote "$script")" "$action" \
        "$(quote "${KEEP:+1}")" "$(quote "${CONCIERGE_REQUIRE_SANDBOX:+1}")" "$(quote "${ENSEMBLR_REQUIRE_SSHD:+1}")"
}

# Sends heartbeats until SSH closes. Sends ready once the copy is complete.
heartbeat() {
    local waiting=1
    while :; do
        if [[ -n $waiting && -f $scratch/ready ]]; then
            printf '%s\n' ready
            waiting=
        fi
        printf '%s\n' pulse
        sleep 2
    done
}

# Closes this run's SSH connection and removes the local handshake files.
cleanup_local() {
    trap '' HUP INT TERM
    if [[ -n $copy_pid ]]; then kill "$copy_pid" 2>/dev/null || true; fi
    if [[ -n $ssh_pid ]]; then kill "$ssh_pid" 2>/dev/null || true; fi
    if [[ -n $scratch ]]; then
        rm -f -- "$scratch/ready" "$scratch/output"
        rmdir -- "$scratch"
    fi
}

# Copies this tree to the validated host run name. The receiving rsync
# holds its own lock so the server waits for it before deleting the tree.
copy_tree() {
    local dir=$1 remote=ensemblr-ci/$1 receiver
    receiver="test ! -L ensemblr-ci && test ! -L $remote && test -f $remote/.copy-receive && exec flock -o $remote/.copy.lock bash --noprofile --norc $remote/.copy-receive"
    rsync -a --timeout=30 --delete --filter=':- .gitignore' --exclude=.git --exclude=/target --exclude=/.context \
        --exclude=/.copy-receive --exclude=/.copy.lock \
        --rsync-path="$receiver" -e "ssh ${ssh_options[*]}" ./ "$host:ensemblr-ci/$dir/" &
    copy_pid=$!
    wait "$copy_pid" || fail "could not copy sources to $host:ensemblr-ci/$dir"
    copy_pid=
}

# Runs ACTION after acquiring the host lock. On a check, copies the source
# tree first. Setup failures and SSH failures cannot masquerade as 42.
run_on_host() {
    local action=$1
    local dir command status=0
    mkdir -p .context
    scratch=$(mktemp -d .context/linux-remote.XXXXXXXX)
    trap cleanup_local EXIT
    trap 'exit 130' INT TERM HUP
    mkfifo "$scratch/output"
    command=$(host_command "$action")
    # shellcheck disable=SC2029
    ssh "${ssh_options[@]}" "$host" "$command" < <(heartbeat) > "$scratch/output" &
    ssh_pid=$!
    exec 3< "$scratch/output"
    if ! IFS= read -r dir <&3; then
        wait "$ssh_pid" || status=$?
        ssh_pid=
        [[ $status != 255 ]] || return 255
        fail "the host did not start $action"
    fi
    if [[ $action == check ]]; then
        [[ $dir =~ ^run-[a-zA-Z0-9]{8}$ ]] || fail "invalid run name from $host"
        copy_tree "$dir"
    else
        [[ $dir == clean ]] || fail "invalid cleanup acknowledgment from $host"
    fi
    touch "$scratch/ready"
    cat <&3 &
    wait "$!"
    wait "$ssh_pid" || status=$?
    ssh_pid=
    if [[ $action == clean && $status != 0 ]]; then
        echo "linux-remote: could not clean $host:ensemblr-ci" >&2
    fi
    return "$status"
}

# Runs the requested operation after rejecting host names with shell syntax.
main() {
    [[ $host =~ ^[A-Za-z0-9][A-Za-z0-9._@-]*$ ]] || fail "'$host' isn't a plain SSH host name"
    case "${1-}" in
        preflight) ssh "${ssh_options[@]}" "$host" bash --noprofile --norc -c true || fail "$host is unreachable" ;;
        check) run_on_host check ;;
        clean) run_on_host clean ;;
        *) fail "usage: linux-remote.sh preflight | check | clean" ;;
    esac
}

main "$@"
