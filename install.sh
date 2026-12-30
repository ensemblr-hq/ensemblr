#!/bin/sh
# Installs Ensemblr or Concierge on Linux for the current user, from the last
# release, with no package manager and no root (ADR 0318).
#
#   curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh
#
# `usage` lists the arguments, which follow `sh -s --`. Running it again
# updates the installation.
#
# Everything lives under ~/.local/lib/<app>, with the command in ~/.local/bin:
#
# - An app is its AppImage, which needs FUSE and updates itself in place.
# - `--headless` is Ensemblr's AppImage unpacked into a folder per version,
#   with `current` pointing at one of them. It needs no FUSE. An update leaves
#   the version a daemon still runs from alone, so its agents keep working.
#
# Every file written outside ~/.local/lib carries `marker`, or Concierge's own
# `concierge_marker`. A file without one is never replaced or removed: Nix or
# the user put it there. ~/.local/lib/<app> is this script's to empty only when
# it holds `owned`, which `download` writes once every check has passed.
#
# The last line calls `main`, so a download cut short runs nothing.
set -eu

releases=https://github.com/ensemblr-hq/ensemblr/releases
guide=https://github.com/ensemblr-hq/ensemblr/blob/master/docs/linux-install.md
minimum_glibc=2.39
marker="# Installed by Ensemblr's install.sh"
concierge_marker='Installed by the Concierge AppImage'
owned=.installed-by-install.sh
unit=ensemblr-daemon.service

# say TEXT: prints TEXT.
say() {
    printf '%s\n' "$1"
}

# fail TEXT: prints TEXT as an error and exits 1.
fail() {
    printf 'install.sh: %s\n' "$1" >&2
    exit 1
}

# usage: prints the arguments.
usage() {
    cat <<'EOF'
Usage: install.sh [ensemblr | concierge] [--headless] [--uninstall]

  ensemblr      Install Ensemblr, the app and its CLI. The default.
  concierge     Install Concierge, the app and its CLI.
  --headless    Install only Ensemblr's daemon and CLI, for a server.
  --uninstall   Remove what this script installed. Your data stays.
EOF
}

# has COMMAND: succeeds when COMMAND is on PATH.
has() {
    command -v "$1" >/dev/null 2>&1
}

# check_host: fails unless a release can run on this machine.
check_host() {
    case $(uname -s) in
    Linux) ;;
    Darwin) fail "this script is for Linux. On a Mac, run: brew install --cask ensemblr-hq/tap/$app" ;;
    *) fail "this script is for Linux" ;;
    esac
    [ "$(uname -m)" = x86_64 ] || fail "releases are built for x86-64 only. Nix builds the apps for ARM: $guide"
    glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null) || fail "$title needs glibc, and this system uses another C library"
    glibc=${glibc#glibc }
    [ "$(printf '%s\n' "$minimum_glibc" "$glibc" | sort -V | head -n 1)" = "$minimum_glibc" ] ||
        fail "$title needs glibc $minimum_glibc or later, as in Ubuntu 24.04, Debian 13 or Fedora 40. This system has $glibc"
    for tool in curl sha256sum; do
        has "$tool" || fail "$tool is missing. Install it and run this again"
    done
}

# claim FILES: fails when one of FILES exists and neither this script nor
# Concierge's AppImage wrote it.
claim() {
    for claimed in "$@"; do
        if [ -e "$claimed" ] || [ -L "$claimed" ]; then
            grep -qF -e "$marker" -e "$concierge_marker" "$claimed" 2>/dev/null ||
                fail "$claimed was installed another way, so it stays as it is. Remove it first to install with this script"
        fi
    done
}

# discard FILE: removes FILE if this script wrote it.
discard() {
    if grep -qxF "$marker" "$1" 2>/dev/null; then rm -f "$1"; fi
}

# read_release: finds the last release's AppImage in its checksums, and sets
# `file`, `version` and the `checksum` line.
read_release() {
    sums=$(curl -fsSL "$releases/latest/download/SHA256SUMS") || fail "couldn't read the last release at $releases"
    checksum=$(printf '%s\n' "$sums" | grep -E "^[0-9a-f]{64}  $asset-[0-9.]+-x86_64\.AppImage\$") ||
        fail "the last release at $releases has no $title for Linux"
    file=${checksum#*  }
    version=${file#"$asset"-}
    version=${version%-x86_64.AppImage}
}

# download: fetches `file` into `work`, on the installation's own file system
# so that it can be moved into place, and checks it.
download() {
    mkdir -p "$lib"
    : >"$lib/$owned"
    work=$(mktemp -d "$lib/.install.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    trap 'exit 1' HUP INT PIPE TERM
    say "Downloading $title $version"
    curl -fL --progress-bar -o "$work/$file" "$releases/download/v$version/$file" || fail "the download failed"
    (cd "$work" && printf '%s\n' "$checksum" | sha256sum -c >/dev/null 2>&1) ||
        fail "$file doesn't match the release's checksum, so nothing was installed"
    chmod +x "$work/$file"
}

# write_command WORDS: writes the command in ~/.local/bin, which runs WORDS
# with its own arguments.
write_command() {
    mkdir -p "$bin"
    rm -f "$command"
    printf '#!/bin/sh\n%s\nexec %s "$@"\n' "$marker" "$1" >"$command"
    chmod +x "$command"
}

# write_desktop_entry: puts Ensemblr's own desktop entry where desktops look,
# starting the installed AppImage. Its icon stays beside the AppImage.
write_desktop_entry() {
    (cd "$work" && "./$file" --appimage-extract 'usr/share/*' >/dev/null) || fail "couldn't unpack $file"
    cp "$work/squashfs-root/usr/share/icons/hicolor/512x512/apps/dev.ensemblr.app.png" "$lib/icon.png"
    mkdir -p "${entry%/*}"
    {
        say "$marker"
        grep -v '^Exec=\|^Icon=' "$work/squashfs-root/usr/share/applications/${entry##*/}"
        say "Exec=\"$image\""
        say "Icon=$lib/icon.png"
    } >"$work/entry"
    mv -f "$work/entry" "$entry"
}

# install_app: installs the app's AppImage, its command and its menu entry.
# Concierge's AppImage writes its own entries and its daemon's unit.
install_app() {
    [ ! -e "$lib/current" ] || fail "the headless Ensemblr is installed here. Remove it first with --uninstall, which keeps your data"
    claim "$command"
    if [ "$app" = ensemblr ]; then
        claim "$entry"
    else
        claim "$concierge_unit" "$data"/applications/dev.ensemblr.concierge*.desktop \
            "$config/autostart/dev.ensemblr.concierge.desktop" \
            "$data/icons/hicolor/scalable/apps/dev.ensemblr.concierge.svg"
    fi
    updating=
    if [ -e "$image" ]; then updating=1; fi
    read_release
    download
    "$work/$file" cli --version >/dev/null ||
        fail "the AppImage doesn't start here. It needs FUSE: install fuse3 with your package manager and run this again. See $guide#what-the-distribution-has-to-provide"
    if [ "$app" = ensemblr ]; then write_desktop_entry; fi
    mv -f "$work/$file" "$image"
    write_command "\"$image\" cli"
    if [ "$app" = concierge ]; then
        "$image" --install || fail "Concierge couldn't set itself up. Fix what it says above and run this again. See $guide#what-the-distribution-has-to-provide"
    fi
    say "$title $version is installed. Open it from your applications menu."
    [ -n "$updating" ] || return 0
    restart='ensemblr daemon stop'
    if [ "$app" = concierge ]; then restart='systemctl --user restart concierge-daemon'; fi
    say "If an older $title is running, quit it. Once its agents are idle, run this and open it again:"
    say "  $restart"
}

# in_use PATTERN: succeeds when a process runs a program whose path matches.
in_use() {
    for running in /proc/[0-9]*/exe; do
        # shellcheck disable=SC2254 # A pattern is what the caller passes.
        case $(readlink "$running" 2>/dev/null) in
        $1) return 0 ;;
        esac
    done
    return 1
}

# start_unit: writes the daemon's systemd user unit, starts it, and keeps it
# running after logout. Without systemd the app or the CLI starts the daemon.
# The unit is the packaged one with a path of its own; the script's test
# compares them.
start_unit() {
    if ! has systemctl; then
        say "There is no systemd here, so the daemon starts when the app or the CLI first needs it."
        return
    fi
    mkdir -p "${unit_file%/*}"
    cat >"$unit_file" <<EOF
$marker

[Unit]
Description=Ensemblr daemon

[Service]
Type=simple
ExecStart=%h/.local/lib/ensemblr/current/usr/bin/ensemblr-daemon
KillMode=mixed
TimeoutStopSec=30
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
EOF
    if ! { systemctl --user daemon-reload && systemctl --user enable --now "$unit"; } 2>/dev/null; then
        say "Couldn't start the daemon's service. Log in as this user directly, not through su or sudo, and run:"
        say "  systemctl --user enable --now $unit"
    fi
    user=$(id -un)
    if [ "$(loginctl show-user "$user" --property=Linger 2>/dev/null)" != Linger=yes ] &&
        ! loginctl --no-ask-password enable-linger "$user" >/dev/null 2>&1; then
        say "To keep the daemon running after you log out, run:"
        say "  sudo loginctl enable-linger $user"
    fi
}

# install_headless: installs the daemon and the CLI from the unpacked AppImage.
install_headless() {
    [ ! -e "$image" ] || fail "the Ensemblr app is installed here, and it has the daemon and the CLI already"
    claim "$command"
    claim "$unit_file"
    read_release
    if [ ! -d "$lib/$version" ]; then
        download
        (cd "$work" && "./$file" --appimage-extract >/dev/null) || fail "couldn't unpack $file"
        "$work/squashfs-root/usr/bin/ensemblr" --version >/dev/null || fail "Ensemblr doesn't start here"
        mv "$work/squashfs-root" "$lib/$version"
    fi
    ln -sfn "$version" "$lib/current"
    write_command "\"$lib/current/usr/bin/ensemblr\""
    start_unit
    say "Ensemblr $version is installed, without the app."
    for old in "$lib"/[0-9]*; do
        [ "$old" != "$lib/$version" ] || continue
        if in_use "$old/*"; then
            say "The daemon still runs ${old##*/}. Once its agents are idle, run:"
            say "  ensemblr daemon stop && ensemblr daemon start"
        else
            rm -rf "$old"
        fi
    done
    say "If this machine has no keyring, run this once so the daemon can keep sign-ins:"
    say "  ensemblr secrets use-file-store"
}

# say_path: says what to do when the command isn't on PATH. The app looks for
# it over SSH the way a login shell does.
say_path() {
    case ":$PATH:" in
    *":$bin:"*) return 0 ;;
    esac
    if "${SHELL:-/bin/sh}" -lc "command -v $app" </dev/null >/dev/null 2>&1; then
        say "Log in again to have \`$app\` on your PATH."
    else
        say "Add $bin to the PATH in your shell's profile to have \`$app\` there."
    fi
}

# uninstall: stops the daemon and removes what this script installed.
uninstall() {
    [ -e "$lib/$owned" ] || fail "this script hasn't installed $title here"
    if [ "$app" = concierge ]; then
        { [ -e "$image" ] && "$image" --uninstall; } || [ ! -e "$concierge_unit" ] ||
            fail "couldn't remove Concierge's service and menu entries, so nothing was removed. Install it again first"
    else
        { grep -qxF "$marker" "$command" 2>/dev/null && "$command" daemon stop; } ||
            ! in_use '*/usr/bin/ensemblr-daemon' || fail "the daemon didn't stop, so nothing was removed"
        if grep -qxF "$marker" "$unit_file" 2>/dev/null; then
            systemctl --user disable --now "$unit" 2>/dev/null || :
            rm -f "$unit_file"
            systemctl --user daemon-reload 2>/dev/null || :
        fi
        discard "$entry"
        if grep -qF "$image" "$autostart" 2>/dev/null; then rm -f "$autostart"; fi
    fi
    discard "$command"
    rm -rf "$lib"
    say "$title is removed. Its data and settings stay where they were: $guide"
}

# main ARGUMENTS: reads the arguments and does what they ask. Exits 2 when it
# doesn't know one.
main() {
    app=ensemblr
    title=Ensemblr
    asset=Ensemblr
    do=install_app
    for argument in "$@"; do
        case $argument in
        ensemblr) ;;
        concierge)
            app=concierge
            title=Concierge
            asset=EnsemblrConcierge
            ;;
        --headless) [ "$do" = uninstall ] || do=install_headless ;;
        --uninstall) do=uninstall ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            usage >&2
            exit 2
            ;;
        esac
    done
    [ "$app-$do" != concierge-install_headless ] || fail "only Ensemblr has a headless installation"
    if [ "$(id -u)" = 0 ] && [ -n "${SUDO_USER-}" ]; then
        fail "run this without sudo: it installs for your own user"
    fi

    data=${XDG_DATA_HOME:-$HOME/.local/share}
    config=${XDG_CONFIG_HOME:-$HOME/.config}
    bin=$HOME/.local/bin
    command=$bin/$app
    entry=$data/applications/dev.ensemblr.app.desktop
    autostart=$config/autostart/dev.ensemblr.app.desktop
    unit_file=$config/systemd/user/$unit
    concierge_unit=$config/systemd/user/concierge-daemon.service
    lib=$HOME/.local/lib/$app
    [ "$do" = uninstall ] || check_host
    if [ -d "$lib" ]; then
        # The kernel names a running program by its real path, which `in_use` reads.
        lib=$(cd "$lib" && pwd -P)
        # An empty folder is nobody's, and rmdir removes no other.
        [ -e "$lib/$owned" ] || rmdir "$lib" 2>/dev/null ||
            fail "$lib was there before this script, so it stays as it is. Move it first to install with this script"
    fi
    image=$lib/$asset.AppImage

    "$do"
    [ "$do" = uninstall ] || say_path
}

main "$@"
