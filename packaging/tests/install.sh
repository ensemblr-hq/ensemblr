#!/usr/bin/env bash
# Runs install.sh against a made-up release and a made-up machine: `curl`,
# `uname`, `getconf`, `systemctl` and `loginctl` are stubs, and the AppImages
# are shell scripts. Nothing outside the scratch folder is touched.
# shellcheck disable=SC2016 # The stubs' bodies expand when they run.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
scratch=$(cd "$(mktemp -d "${TMPDIR:-/tmp}/ensemblr-install.XXXXXX")" && pwd -P)
trap 'find "$scratch" -depth -delete' EXIT

export LOG="$scratch/log" RELEASE="$scratch/release"
export HOST_SYSTEM=Linux HOST_MACHINE=x86_64 HOST_GLIBC='glibc 2.39' NO_FUSE=''
export SHELL=/bin/sh
unset XDG_DATA_HOME XDG_CONFIG_HOME SUDO_USER
mkdir -p "$scratch/bin" "$RELEASE"

# stub NAME: reads a command's body from stdin and puts it first on PATH.
stub() {
    { echo '#!/bin/sh'; cat; } >"$scratch/bin/$1"
    chmod +x "$scratch/bin/$1"
}
stub uname <<<'case $1 in -s) echo "$HOST_SYSTEM" ;; -m) echo "$HOST_MACHINE" ;; esac'
stub getconf <<<'[ -n "$HOST_GLIBC" ] && echo "$HOST_GLIBC"'
stub systemctl <<<'echo "systemctl $*" >>"$LOG"'
stub loginctl <<<'echo "loginctl $*" >>"$LOG"'
stub curl <<'STUB'
out=
for argument in "$@"; do
    if [ "$out" = next ]; then out=$argument; fi
    if [ "$argument" = -o ]; then out=next; fi
    url=$argument
done
echo "curl ${url##*/}" >>"$LOG"
if [ -n "$out" ]; then cp "$RELEASE/${url##*/}" "$out"; else cat "$RELEASE/${url##*/}"; fi
STUB
export PATH="$scratch/bin:$PATH"

# The program inside both AppImages: it logs how it was called.
cat >"$scratch/program" <<'STUB'
#!/bin/sh
echo "${0##*/} $*" >>"$LOG"
STUB
chmod +x "$scratch/program"
export PROGRAM="$scratch/program" DESKTOP="$root/packaging/linux/dev.ensemblr.app.desktop"

# release VERSION: publishes both AppImages of VERSION with their checksums.
release() {
    local asset
    find "$RELEASE" -type f -delete
    for asset in Ensemblr EnsemblrConcierge; do
        cat >"$RELEASE/$asset-$1-x86_64.AppImage" <<'STUB'
#!/bin/sh
case $1 in
--appimage-extract)
    usr=squashfs-root/usr
    mkdir -p "$usr/bin" "$usr/share/applications" "$usr/share/icons/hicolor/512x512/apps"
    cp "$PROGRAM" "$usr/bin/ensemblr"
    cp "$DESKTOP" "$usr/share/applications/"
    echo icon >"$usr/share/icons/hicolor/512x512/apps/dev.ensemblr.app.png"
    ;;
cli) [ -z "$NO_FUSE" ] || exit 127 ;;
esac
echo "AppImage $*" >>"$LOG"
STUB
        echo "# $1" >>"$RELEASE/$asset-$1-x86_64.AppImage"
    done
    (cd "$RELEASE" && sha256sum -- *.AppImage >SHA256SUMS)
}

# fresh: starts a case with an empty home, an empty log and release 1.2.3.
fresh() {
    HOME=$(mktemp -d "$scratch/home.XXXXXX")
    export HOME
    : >"$LOG"
    release 1.2.3
    lib=$HOME/.local/lib/ensemblr
    command=$HOME/.local/bin/ensemblr
    entry=$HOME/.local/share/applications/dev.ensemblr.app.desktop
    unit=$HOME/.config/systemd/user/ensemblr-daemon.service
}

# die TEXT: fails the test, with what the script printed last.
die() {
    echo "install test: $1" >&2
    cat "$scratch/out" >&2
    exit 1
}

# runs ARGUMENTS: runs the script as `curl | sh` does; it has to succeed.
runs() {
    /bin/sh -s -- "$@" <"$root/install.sh" >"$scratch/out" 2>&1 || die "'$*' failed"
}

# refuses TEXT ARGUMENTS: runs the script, which has to fail and say TEXT.
refuses() {
    local text=$1
    shift
    if /bin/sh -s -- "$@" <"$root/install.sh" >"$scratch/out" 2>&1; then die "'$*' didn't fail"; fi
    grep -Fq -- "$text" "$scratch/out" || die "'$*' didn't say '$text'"
}

# check TEXT COMMAND: fails the test with TEXT unless COMMAND succeeds.
check() {
    local text=$1
    shift
    "$@" || die "$text"
}

# keys FILE: prints a unit or desktop file without comments and blank lines.
keys() {
    grep -v '^#\|^$' "$1"
}

# --- Headless: the packaged unit, a command that runs, and no second download.
fresh
runs --headless
check 'current names the version' [ "$(readlink "$lib/current")" = 1.2.3 ]
diff <(keys "$root/apps/ensemblr/crates/ensemblr-daemon/systemd/ensemblr-daemon.service" |
    sed 's|@daemon@|%h/.local/lib/ensemblr/current/usr/bin/ensemblr-daemon|') <(keys "$unit")
check 'the download is gone' [ -z "$(find "$lib" -name '.install.*')" ]
check 'the unit starts' grep -qx 'systemctl --user enable --now ensemblr-daemon.service' "$LOG"
check 'lingering is on' grep -q 'loginctl .*enable-linger' "$LOG"
"$command" project 'with space'
check 'the command passes its arguments' grep -qx 'ensemblr project with space' "$LOG"
: >"$LOG"
runs --headless
if grep -q 'curl .*AppImage' "$LOG"; then die 'the same version was downloaded again'; fi

# --- An update removes the old version, unless something still runs from it.
release 1.2.4
runs --headless
check 'the update is current' [ "$(readlink "$lib/current")" = 1.2.4 ]
check 'the idle version is gone' [ ! -e "$lib/1.2.3" ]
if [ -e /proc/self/exe ]; then
    cp "$(readlink -f "$(command -v sleep)")" "$lib/1.2.4/sleep"
    "$lib/1.2.4/sleep" 60 &
    sleeper=$!
    until [ "$(readlink "/proc/$sleeper/exe")" = "$lib/1.2.4/sleep" ]; do :; done
    release 1.2.5
    runs --headless
    kill "$sleeper"
    check 'the running version stays' [ -d "$lib/1.2.4" ]
    check 'it says how to move on' grep -q 'still runs 1.2.4' "$scratch/out"
fi

# --- Headless and the app don't mix, and uninstall leaves nothing but data.
refuses 'headless Ensemblr is installed'
mkdir -p "$HOME/.local/share/dev.ensemblr.app"
runs --uninstall
check 'the daemon was stopped' grep -qx 'ensemblr daemon stop' "$LOG"
check 'the program files are gone' [ ! -e "$lib" ]
check 'the command is gone' [ ! -e "$command" ]
check 'the unit is gone' [ ! -e "$unit" ]
check 'the data stays' [ -d "$HOME/.local/share/dev.ensemblr.app" ]
refuses "hasn't installed Ensemblr" --uninstall
check 'a refused uninstall makes no folder' [ ! -e "$lib" ]
for order in '--headless --uninstall' '--uninstall --headless'; do
    runs --headless
    # shellcheck disable=SC2086 # Two arguments.
    runs $order
    check "'$order' removes it" [ ! -e "$lib" ]
done

# --- It also succeeds when the command's folder is on PATH already.
fresh
PATH="$HOME/.local/bin:$PATH" runs --headless

# --- The app: its entry differs from the packaged one only in what it starts.
fresh
runs
diff <(keys "$DESKTOP" | grep -v '^Exec=\|^Icon=') <(keys "$entry" | grep -v '^Exec=\|^Icon=')
check 'the entry has its icon' [ -s "$(sed -n 's/^Icon=//p' "$entry")" ]
check 'the entry starts the AppImage' grep -Fxq "Exec=\"$lib/Ensemblr.AppImage\"" "$entry"
"$command" project list
check 'the command reaches the CLI' grep -qx 'AppImage cli project list' "$LOG"
check 'no unit is written' [ ! -e "$unit" ]
refuses 'has the daemon and the CLI already' --headless
runs
mkdir -p "$HOME/.config/autostart"
echo "Exec=$lib/Ensemblr.AppImage --hidden" >"$HOME/.config/autostart/dev.ensemblr.app.desktop"
runs --uninstall
check 'nothing is left' [ -z "$(find "$HOME" -type f)" ]

# --- Concierge sets itself up and takes itself down.
runs concierge
check 'it set itself up' grep -qx 'AppImage --install' "$LOG"
runs concierge --uninstall
check 'it took itself down' grep -qx 'AppImage --uninstall' "$LOG"
check 'nothing of Concierge is left' [ -z "$(find "$HOME" -type f)" ]

# --- What another install put there is refused and stays as it was.
for file in .local/bin/ensemblr .config/systemd/user/ensemblr-daemon.service; do
    fresh
    mkdir -p "$HOME/${file%/*}"
    echo theirs >"$HOME/$file"
    refuses 'was installed another way' --headless
    check "$file is untouched" [ "$(cat "$HOME/$file")" = theirs ]
    check 'a refused installation makes no folder' [ ! -e "$lib" ]
done

# A command of somebody else's is never run, not even to stop the daemon.
fresh
mkdir -p "${command%/*}"
printf '#!/bin/sh\necho "theirs $*" >>"$LOG"\n' >"$scratch/theirs"
chmod +x "$scratch/theirs"
cp "$scratch/theirs" "$command"
refuses 'was installed another way' --headless
refuses "hasn't installed Ensemblr" --uninstall
rm "$command"
runs --headless
cp "$scratch/theirs" "$command"
runs --uninstall
check 'their command was not run' [ -z "$(grep theirs "$LOG")" ]
check 'their command stays' cmp -s "$scratch/theirs" "$command"

# --- Uninstall keeps the files a daemon runs from when it can't stop it.
if [ -e /proc/self/exe ]; then
    fresh
    runs --headless
    rm "$command"
    daemon=$lib/1.2.3/usr/bin/ensemblr-daemon
    cp "$(readlink -f "$(command -v sleep)")" "$daemon"
    (exec -a sleep "$daemon" 60) &
    sleeper=$!
    until [ "$(readlink "/proc/$sleeper/exe")" = "$daemon" ]; do :; done
    refuses "the daemon didn't stop" --uninstall
    kill "$sleeper"
    check 'its files stay' [ -e "$daemon" ]
fi
fresh
runs concierge
rm "$HOME/.local/lib/concierge/EnsemblrConcierge.AppImage"
mkdir -p "${unit%/*}"
echo '# Installed by the Concierge AppImage 1.2.3.' >"${unit%/*}/concierge-daemon.service"
refuses "couldn't remove Concierge's service" concierge --uninstall
check 'its command stays' [ -e "$HOME/.local/bin/concierge" ]
for file in .config/systemd/user/concierge-daemon.service .config/autostart/dev.ensemblr.concierge.desktop \
    .local/share/applications/dev.ensemblr.concierge.share.desktop; do
    fresh
    mkdir -p "$HOME/${file%/*}"
    echo theirs >"$HOME/$file"
    refuses 'was installed another way' concierge
    echo '# Installed by the Concierge AppImage 1.2.2.' >"$HOME/$file"
    runs concierge
done
for folder in 2026-backup .backup current/2026-backup; do
    fresh
    mkdir -p "$lib/$folder"
    refuses 'was there before this script' --headless
    refuses 'was there before this script' --uninstall
    check "$folder is untouched" [ -d "$lib/$folder" ]
done

# failed TEXT: checks that a failed install put no program in place, and that
# uninstalling clears what is left of it.
failed() {
    check "$1" [ ! -e "$lib/Ensemblr.AppImage" ]
    check "$1" [ ! -e "$lib/current" ]
    runs --uninstall
    check "$1" [ -z "$(find "$HOME" -type f)" ]
}

# --- A failed install leaves no program behind.
fresh
echo tampered >>"$RELEASE/Ensemblr-1.2.3-x86_64.AppImage"
refuses "doesn't match the release's checksum" --headless
failed 'a bad download is gone'
fresh
NO_FUSE=1 refuses 'needs FUSE'
failed 'an app that cannot start is gone'
fresh
mkdir -p "$HOME/.local/share"
echo 'not a folder' >"$HOME/.local/share/applications"
refuses ''
rm "$HOME/.local/share/applications"
runs
fresh
sed '$d' "$root/install.sh" | /bin/sh
check 'a script cut short does nothing' [ -z "$(find "$HOME" -mindepth 1)" ]

# --- Machines a release can't run on, and arguments that make no sense.
HOST_GLIBC='glibc 2.36' refuses 'needs glibc 2.39 or later'
HOST_GLIBC='' refuses 'uses another C library'
HOST_MACHINE=aarch64 refuses 'x86-64 only'
HOST_SYSTEM=Darwin refuses 'brew install --cask ensemblr-hq/tap/concierge' concierge
refuses 'only Ensemblr has a headless installation' concierge --headless
refuses 'Usage:' --server
HOST_GLIBC='glibc 2.100' runs --headless
