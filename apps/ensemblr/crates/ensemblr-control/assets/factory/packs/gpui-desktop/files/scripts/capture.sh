#!/bin/sh
# Captures the app's window at 800x600, 1280x800 and 1920x1080, light and dark, on a private X
# server. gpui_kit::driver sends input, theme and size; ImageMagick takes the pixels, because
# GPUI cannot render a Linux window to an image. Run it through scripts/dev.sh.
#
# Arguments: the output directory, then optionally a state name (default "default") and a file of
# driver commands that bring the window into that state after each resize.
# Output: one line per driver command and its reply, and <state>-<theme>-<width>.png files.
# The screen is larger than the largest size, so a window that opens off-origin is not clipped.
# Exit codes: 0 all captured, 1 a command failed, a shot is blank or the
# wrong size, or the app exited.
set -eu

if [ -z "${CAPTURE_IN_XVFB:-}" ]; then
  if [ -n "${CAPTURE_VULKAN_ICD:-}" ]; then
    export VK_DRIVER_FILES="$CAPTURE_VULKAN_ICD"
  fi
  exec env -u WAYLAND_DISPLAY CAPTURE_IN_XVFB=1 xvfb-run -a -s "-screen 0 3840x2160x24" sh "$0" "$@"
fi

mkdir -p "$1"
out=$(cd "$1" && pwd)
state=${2:-default}
commands=${3:-}
app=$(sed -n 's/^name = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)

cargo build --features driver

tmp=$(mktemp -d)
mkfifo "$tmp/in"
GPUI_KIT_DRIVER=stdin "target/debug/$app" <"$tmp/in" >"$tmp/replies" &
pid=$!
exec 3>"$tmp/in"
trap 'exec 3>&-; kill "$pid" 2>/dev/null || true; rm -r "$tmp"' EXIT

sent=0
failed=0

# Sends one driver command and waits for its reply. Argument: the command line.
# Prints both; sets failed=1 on an error reply and exits 1 when the app is gone.
send() {
  sent=$((sent + 1))
  echo "$1" >&3
  until [ "$(grep -c '^{' "$tmp/replies")" -ge "$sent" ]; do
    kill -0 "$pid" 2>/dev/null || { echo "the app exited during: $1" >&2; exit 1; }
    sleep 0.1
  done
  reply=$(grep '^{' "$tmp/replies" | sed -n "${sent}p")
  echo "$1 -> $reply"
  case $reply in
    *'"ok":true'*) ;;
    *) failed=1 ;;
  esac
}

for theme in light dark; do
  send "appearance $theme"
  for dimensions in "800 600" "1280 800" "1920 1080"; do
    send "resize $dimensions"
    if [ -n "$commands" ]; then
      while IFS= read -r line <&4; do
        [ -z "$line" ] || send "$line"
      done 4<"$commands"
    fi
    send "wait 800"
    shot="$out/$state-$theme-${dimensions% *}.png"
    import -window "$app" "$shot" || failed=1
    [ "$(identify -format '%w %h' "$shot")" = "$dimensions" ] || { echo "clipped: $shot" >&2; failed=1; }
    [ "$(identify -format '%k' "$shot")" -gt 1 ] || { echo "blank: $shot" >&2; failed=1; }
  done
done
send "quit"
exit "$failed"
