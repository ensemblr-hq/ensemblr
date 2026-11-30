#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ensemblr-appimage.XXXXXX")
trap 'find "$scratch" -depth -delete' EXIT

mkdir -p "$scratch/bin" "$scratch/app dir/usr/bin"
cat >"$scratch/bin/getconf" <<'STUB'
#!/bin/sh
[ "$1" = GNU_LIBC_VERSION ] || exit 1
[ -n "$HOST_GLIBC" ] || exit 1
printf '%s\n' "$HOST_GLIBC"
STUB
cat >"$scratch/dialog" <<'STUB'
#!/bin/sh
printf '%s\n' "${0##*/}" "$@" >"$DIALOG_LOG"
STUB
cat >"$scratch/program" <<'STUB'
#!/bin/sh
printf '%s\n' "${0##*/}" "$@"
STUB
mkdir "$scratch/system"
sed "s|/usr/bin/getconf|$scratch/system/getconf|" "$root/packaging/appimage/glibc.sh" >"$scratch/app dir/glibc.sh"
grep -Fq "$scratch/system/getconf" "$scratch/app dir/glibc.sh"
chmod +x "$scratch/bin/getconf" "$scratch/dialog" "$scratch/program"
export APPDIR="$scratch/app dir" DIALOG_LOG="$scratch/dialog.log"
unset DISPLAY WAYLAND_DISPLAY

for app in concierge ensemblr; do
    run="$root/packaging/appimage/AppRun"
    if [ "$app" = ensemblr ]; then run+=.ensemblr; fi
    cp "$scratch/program" "$APPDIR/usr/bin/$app-app"
    cp "$scratch/program" "$APPDIR/usr/bin/$app"
    status=0
    HOST_GLIBC='glibc 2.9' PATH="$scratch/bin" /bin/sh "$run" >"$scratch/out" 2>"$scratch/err" || status=$?
    if [ "$status" != 1 ]; then
        echo "$app let an older glibc start (exit $status)" >&2
        exit 1
    fi
    grep -Fq 'glibc 2.39 or later' "$scratch/err"
    grep -Fq 'found 2.9' "$scratch/err"
    if [ "$app" = ensemblr ]; then
        grep -Fq 'https://github.com/ensemblr-hq/ensemblr-electron/releases/tag/v0.2.6' "$scratch/err"
    fi
    [ ! -e "$DIALOG_LOG" ]
    for host_glibc in 'glibc 2.39' 'glibc 2.100' 'glibc 3.0' 'glibc 2.39.1' 'glibc 2.39:bad' 'musl' ''; do
        [ "$(HOST_GLIBC="$host_glibc" PATH="$scratch/bin" /bin/sh "$run" cli '--with space')" = "$(printf '%s\n' "$app" '--with space')" ]
    done
    for system_glibc in 2.36 2.39; do
        printf '#!/bin/sh\necho "glibc %s"\n' "$system_glibc" >"$scratch/system/getconf"
        chmod +x "$scratch/system/getconf"
        path_glibc='glibc 2.39'
        expected=1
        if [ "$system_glibc" = 2.39 ]; then path_glibc='glibc 2.36' expected=0; fi
        status=0
        HOST_GLIBC="$path_glibc" PATH="$scratch/bin" /bin/sh "$run" cli >"$scratch/out" 2>"$scratch/err" || status=$?
        if [ "$status" != "$expected" ]; then
            echo "$app did not use the system's getconf (glibc $system_glibc, exit $status)" >&2
            exit 1
        fi
    done
    rm "$scratch/system/getconf"
    for dialog in notify-send xmessage kdialog zenity; do
        cp "$scratch/dialog" "$scratch/bin/$dialog"
        status=0
        DISPLAY=:1 HOST_GLIBC='glibc 2.36' PATH="$scratch/bin" /bin/sh "$run" </dev/null >"$scratch/out" 2>"$scratch/err" || status=$?
        [ "$status" = 1 ]
        [ "$(head -n 1 "$DIALOG_LOG")" = "$dialog" ]
        grep -Fq 'found 2.36' "$DIALOG_LOG"
    done
    mv "$DIALOG_LOG" "$scratch/previous-dialog.log"
    status=0
    DISPLAY=:1 HOST_GLIBC='glibc 2.36' PATH="$scratch/bin" /bin/sh "$run" cli </dev/null >"$scratch/out" 2>"$scratch/err" || status=$?
    [ "$status" = 1 ]
    [ ! -e "$DIALOG_LOG" ]
    rm "$scratch/bin/"{notify-send,xmessage,kdialog,zenity}
done

cat >"$scratch/bin/file" <<'STUB'
#!/bin/sh
case $2 in
    *.elf) echo 'ELF 64-bit LSB shared object' ;;
    *) echo 'ASCII text' ;;
esac
STUB
cat >"$scratch/bin/readelf" <<'STUB'
#!/bin/sh
cat "$2"
STUB
chmod +x "$scratch/bin/"{file,readelf}
export PATH="$scratch/bin:$PATH"
symbols="$root/packaging/appimage/glibc-symbols.sh"
elf="$APPDIR/usr/bin/test library.elf"
cat >"$elf" <<'VINFO'
Version definition section '.gnu.version_d' contains 1 entry:
  0x0010: Rev: 1  Flags: BASE  Index: 1  Cnt: 1  Name: GLIBC_9.99
Version needs section '.gnu.version_r' contains 1 entry:
  0x0000: Version: 1  File: libc.so.6  Cnt: 3
  0x0010:   Name: GLIBC_2.3.4  Flags: none  Version: 4
  0x0020:   Name: GLIBC_2.39  Flags: none  Version: 3
  0x0030:   Name: GLIBC_ABI_DT_RELR  Flags: none  Version: 2
VINFO
"$symbols" "$root/packaging/appimage/AppRun" "$APPDIR"
printf '  0x0040:   Name: GLIBC_2.40  Flags: none  Version: 5\n' >>"$elf"
if "$symbols" "$root/packaging/appimage/AppRun.ensemblr" "$APPDIR" 2>"$scratch/err"; then
    echo 'build check accepted GLIBC_2.40' >&2
    exit 1
fi
grep -Fq 'requires GLIBC_2.40' "$scratch/err"

echo 'AppImage shell tests: passed'
