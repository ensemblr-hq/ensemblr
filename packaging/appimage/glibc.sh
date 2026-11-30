#!/bin/sh

# Shows message $1 using the first dialog program on PATH, if any.
show_glibc_warning() {
    title='AppImage cannot start'
    if command -v zenity >/dev/null 2>&1; then
        zenity --error --title="$title" --text="$1"
    elif command -v kdialog >/dev/null 2>&1; then
        kdialog --title "$title" --error "$1"
    elif command -v xmessage >/dev/null 2>&1; then
        xmessage -center "$1"
    elif command -v notify-send >/dev/null 2>&1; then
        notify-send "$title" "$1"
    fi
}

# Requires glibc version $1, with recovery instructions $2. Argument $3 is
# the launch mode. Unreadable versions pass through. Older versions exit 1.
# The system's own getconf comes first, because one on PATH, as in a Nix
# shell, can report another glibc. NixOS has none in /usr/bin.
check_glibc() {
    getconf=/usr/bin/getconf
    [ -x "$getconf" ] || getconf='getconf'
    detected=$("$getconf" GNU_LIBC_VERSION 2>/dev/null) || return 0
    case "$detected" in
        'glibc '*.*) found=${detected#glibc } ;;
        *) return 0 ;;
    esac
    major=${found%%.*}
    minor=${found#*.}
    minor=${minor%%.*}
    case "$major:$minor" in
        *[!0123456789:]* | :* | *: | *:*:*) return 0 ;;
    esac
    if [ "$major" -gt "${1%.*}" ] ||
        { [ "$major" -eq "${1%.*}" ] && [ "$minor" -ge "${1#*.}" ]; }; then
        return 0
    fi
    warning="This AppImage needs glibc $1 or later (found $found). $2"
    printf '%s\n' "$warning" >&2
    case $3 in
        daemon | cli) ;;
        *)
            if [ -n "${DISPLAY-}${WAYLAND_DISPLAY-}" ] && ! [ -t 0 ] && ! [ -t 1 ] && ! [ -t 2 ]; then
                show_glibc_warning "$warning" || :
            fi
            ;;
    esac
    exit 1
}
