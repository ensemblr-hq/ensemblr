# Reads a systemd unit file into `{ Section = { Key = "value"; }; }`. Enough
# for the daemon's unit template: one value per key, no line continuations.
{ lib, path }:

let
  lines = lib.splitString "\n" (builtins.readFile path);

  step =
    state: line:
    let
      section = builtins.match "\\[([A-Za-z]+)]" line;
      entry = builtins.match "([A-Za-z-]+)=(.*)" line;
    in
    if section != null then
      state // { current = builtins.head section; }
    else if entry != null then
      state
      // {
        units = lib.recursiveUpdate state.units {
          ${state.current}.${builtins.elemAt entry 0} = builtins.elemAt entry 1;
        };
      }
    else
      state;
in
(builtins.foldl' step {
  current = null;
  units = { };
} lines).units
