#!/bin/sh
# Runs a command with the Rust toolchain and native libraries of flake.nix.
# Arguments: the command line. Output and exit code: the command's.
# Without Nix (CI, other distributions) the command runs as it is.
#
# A flake read from a Git repository sees only tracked files, and "path:" on the repository root
# would copy target/ into the Nix store. So the three files of the shell are copied to their own
# directory, which also works before anything is staged.
set -eu
if [ -z "${APP_DEV_SHELL:-}" ] && command -v nix >/dev/null 2>&1; then
  root=$(cd "$(dirname "$0")/.." && pwd)
  shell="$root/target/dev-shell"
  mkdir -p "$shell"
  for file in flake.nix flake.lock rust-toolchain.toml; do
    cmp -s "$root/$file" "$shell/$file" || cp "$root/$file" "$shell/$file"
  done
  exec nix develop "path:$shell" --command "$@"
fi
exec "$@"
