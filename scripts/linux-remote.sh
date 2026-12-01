#!/usr/bin/env bash
# Runs a Linux check in a private ~/ensemblr-ci/run-* directory on the host.
# The host holds one lock across the copy, check and cleanup. KEEP retains
# the sources after the check, but target/ always goes. The host also runs
# the household's services on the same disk, so a check builds without debug
# info, needs 120 GB free to start and stops once less than 60 GB is left.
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

# Prints a Bash function that validates the scratch root passed as its argument.
root_guard() {
    cat <<'GUARD'
# Refuses ROOT unless this user owns it and nobody else can write to it.
check_root() {
    local root=$1 mode
    if [[ ! -d $root || -L $root || ! -O $root ]] ||
        ! mode=$(stat -c %a -- "$root") ||
        [[ ! $mode =~ ^[0-7]{3,4}$ ]] || (( (8#$mode & 022) != 0 )); then
        echo "linux-remote: unsafe scratch root $root (expected a directory you own with no group or other write access)" >&2
        exit 125
    fi
}
GUARD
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
if [[ ! -e $root && ! -L $root ]]; then mkdir -m 700 -- "$root" || [[ -d $root ]]; fi
check_root "$root"
if [[ $1 == check ]] && ! systemd-run --user --scope --quiet -p RuntimeMaxSec=3h true; then
    echo "linux-remote: a working systemd-run --user --scope is required" >&2
    exit 125
fi
echo "linux-remote: waiting for the host lock (if another run is active)" >&2
cd -- "$root"
check_root .
[[ . -ef $root && ! -L $root && ! -L .lock ]] || exit 125
flock -o -w 10800 .lock bash --noprofile --norc -s -- "$@" 3<&0 <<'LOCKED'
set -euo pipefail
action=$1 keep=$2 sandbox=$3 sshd=$4
readonly start_gb=120 floor_gb=60

# Requires at least $1 GB free on the file system of path $2 and on a
# separate Nix store. Exits 125 if space is low or cannot be checked.
require_space() {
    local gb=$1 work=$2 work_device store_device path free
    local paths=("$work")
    if ! work_device=$(stat -Lc %d -- "$work") || ! store_device=$(stat -Lc %d -- /nix/store); then
        echo "linux-remote: could not identify the file systems for $work and /nix/store" >&2
        exit 125
    fi
    if [[ $work_device != "$store_device" ]]; then paths+=(/nix/store); fi
    for path in "${paths[@]}"; do
        free=$(df -B1 --output=avail -- "$path" | tail -n 1) || free=
        if [[ ! $free =~ ^[[:space:]]*([0-9]+)[[:space:]]*$ ]] || (( BASH_REMATCH[1] < gb * 1024 * 1024 * 1024 )); then
            echo "linux-remote: stopping: less than $gb GB free on $path, or free space could not be read" >&2
            exit 125
        fi
    done
}

# Waits for the client to authorize work, or returns failure on disconnect.
await_ready() {
    local message
    while IFS= read -r -t 65 message <&3; do
        case "$message" in ready) return 0 ;; pulse) ;; *) break ;; esac
    done
    return 125
}

# Reports whether the exact systemd scope named by UNIT is inactive or gone.
scope_inactive() {
    local state
    state=$(systemctl --user show --property=ActiveState --value "$1" 2>/dev/null) && [[ $state == inactive ]]
}

# Refuses deletion at ROOT if mountinfo is unreadable, malformed or lists
# a mount at or below ROOT. The second argument lets fixtures supply mountinfo.
check_mounts() {
    local root=$1 mountinfo line mount
    local -a fields
    if ! mountinfo=$(cat -- "${2:-/proc/self/mountinfo}") || [[ -z $mountinfo ]]; then
        echo "linux-remote: keeping $root (could not read mountinfo)" >&2
        return 125
    fi
    while IFS= read -r line; do
        read -ra fields <<< "$line"
        mount=${fields[4]-}
        if [[ ${#fields[@]} -lt 10 || ${fields[${#fields[@]}-4]} != - ||
            ! ${fields[0]} =~ ^[0-9]+$ || ! ${fields[1]} =~ ^[0-9]+$ ||
            ! ${fields[2]} =~ ^[0-9]+:[0-9]+$ ||
            ! $mount =~ ^/([^\\]|\\(040|011|012|134))*$ ]]; then
            echo "linux-remote: keeping $root (could not decode mountinfo)" >&2
            return 125
        fi
        mount=${mount//\\040/ }
        mount=${mount//\\011/$'\t'}
        mount=${mount//\\012/$'\n'}
        mount=${mount//\\134/\\}
        if [[ $mount == "$root" || $mount == "$root/"* ]]; then
            printf 'linux-remote: keeping %s (mount at %q)\n' "$root" "$mount" >&2
            return 125
        fi
    done <<< "$mountinfo"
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
            if [[ -O $dir && ! -L $dir/.copy.lock ]] &&
                scope_inactive "ensemblr-ci-$dir.scope" &&
                check_mounts "$(pwd -P)/$dir" &&
                flock -on "$dir/.copy.lock" find "$dir" -xdev -depth -delete; then
                continue
            else
                echo "linux-remote: keeping $PWD/$dir (owner, scope or transfer could not be verified)" >&2
                status=125
            fi
        fi
    done
    exit "$status"
fi

require_space "$start_gb" .
dir=$(mktemp -d run-XXXXXXXX)
scope=
scope_ready=
check_pid=

# Stops this run's check and removes its build products and, unless KEEP
# was set, its sources. The lock stays with the parent until this exits.
# Scope commands must also work after SSH has closed its output.
cleanup() {
    trap '' HUP INT TERM
    if [[ -n $check_pid ]]; then
        await_scope
        if ! scope_inactive "$scope" &&
            { [[ -z $scope_ready ]] ||
                { ! systemctl --user stop "$scope" >/dev/null 2>&1 && ! scope_inactive "$scope"; }; }; then
            echo "linux-remote: could not stop $scope; keeping $PWD/$dir" >&2
            exit 125
        fi
        wait "$check_pid" 2>/dev/null || true
    fi
    if [[ -L $dir || ! -d $dir || ! -O $dir || -L $dir/.copy.lock ]]; then
        echo "linux-remote: refusing to clean unsafe directory $PWD/$dir" >&2
        exit 125
    fi
    check_mounts "$(pwd -P)/$dir" || exit 125
    if ! flock -o "$dir/.copy.lock" bash --noprofile --norc -ec '
        rm -f -- "$1/.copy-receive" "$1/.scope-ready"
        if [[ -n $2 ]]; then
            rm -f -- "$1/.copy.lock"
            set -- "$1/target"
        fi
        if [[ -e $1 || -L $1 ]]; then find "$1" -xdev -depth -delete; fi
    ' bash "$dir" "$keep"; then
        echo "linux-remote: could not clean $PWD/$dir" >&2
        exit 125
    fi
}

# Waits until this run's scope is registered or its launcher has exited.
await_scope() {
    while [[ ! -f $dir/.scope-ready && -z $scope_ready ]] && launcher_running; do sleep 0.1; done
    if [[ -f $dir/.scope-ready ]]; then scope_ready=1; fi
}

# Reports whether Bash still has this run's launcher as a running job.
launcher_running() {
    local pid
    for pid in $(jobs -pr); do
        [[ $pid != "$check_pid" ]] || return 0
    done
    return 1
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
check_mounts "$(pwd -P)/$dir" || exit 125
flock -o "$dir/.copy.lock" rm -f -- "$dir/.copy-receive" "$dir/.copy.lock"

export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
if [[ -n $sandbox ]]; then export CONCIERGE_REQUIRE_SANDBOX=1; fi
if [[ -n $sshd ]]; then export ENSEMBLR_REQUIRE_SSHD=1; fi
scope=ensemblr-ci-$dir.scope
interrupted=
trap 'interrupted=1' HUP INT TERM
require_space "$start_gb" "$dir"
systemd-run --user --quiet --scope --collect "--unit=$scope" -p RuntimeMaxSec=3h bash --noprofile --norc -c '
    touch -- "$1/.scope-ready" || exit 125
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
trap 'exit 130' HUP INT TERM
[[ -z $interrupted ]] || exit 130
await_scope
while launcher_running; do
    IFS= read -r -t 65 message <&3 && [[ $message == pulse ]] || exit 130
    require_space "$floor_gb" "$dir"
done
status=0
wait "$check_pid" || status=$?
case "$status" in
    0|42|129|130|143|255) exit "$status" ;;
    *) exit 125 ;;
esac
LOCKED
REMOTE
)
    printf 'bash --noprofile --norc -c %s bash %s %s %s %s' "$(quote "$(root_guard)"$'\n'"$script")" "$action" \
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
# pins and validates its working directory, then takes the transfer lock.
# openrsync tokenizes this command before SSH rejoins it, so its words need no quoting.
# The flags are -a without -p: a Mac's symlinks have mode 755, and rsync 3.5 fails
# on Linux, which can't change a symlink's mode. The folder is new, so each file
# still gets its source's mode, less the host's umask.
copy_tree() {
    local dir=$1 receiver
    # shellcheck disable=SC2016 # the receiving shell expands the user ID
    receiver='cd ensemblr-ci && test . -ef ~/ensemblr-ci && test ! -L ~/ensemblr-ci && test x. = x$(find . -maxdepth 0 -type d -uid $(id -u) ! -perm /022 -print)'
    receiver+=" && test -d $dir && test -O $dir && test ! -L $dir && test ! -L $dir/.copy.lock && test -f $dir/.copy-receive && test ! -L $dir/.copy-receive && exec flock -o $dir/.copy.lock bash --noprofile --norc $dir/.copy-receive"
    rsync -rltgoD --timeout=30 --delete --filter=':- .gitignore' --exclude=.git --exclude=/target --exclude=/.context \
        --exclude=/.copy-receive --exclude=/.copy.lock --exclude=/.scope-ready \
        --rsync-path="$receiver" -e "ssh ${ssh_options[*]}" ./ "$host:$dir/" &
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
