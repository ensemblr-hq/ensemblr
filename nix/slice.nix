# One program's share of the Concierge build, as symlinks into it, so the
# per-program packages need no build of their own.
{
  lib,
  runCommand,
  concierge,
}:

name:
{ mainProgram, paths }:

runCommand "${name}-${concierge.version}"
  {
    inherit (concierge) version;
    meta = concierge.meta // {
      inherit mainProgram;
    };
  }
  ''
    for path in ${lib.escapeShellArgs paths}; do
      mkdir -p "$out/$(dirname "$path")"
      ln -s ${concierge}/"$path" "$out/$path"
    done
  ''
