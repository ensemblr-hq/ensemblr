# Evaluates Ensemblr's NixOS module without NixOS: a stub declares the one
# option it sets. `just flake-check` (`nix flake check --no-build`) catches a
# broken module without building anything.
{
  lib,
  runCommand,
  module,
}:

let
  stub = {
    options.networking.firewall.allowedTCPPorts = lib.mkOption {
      type = lib.types.listOf lib.types.port;
      default = [ ];
    };
  };

  evaluate =
    fleet:
    (lib.evalModules {
      modules = [
        stub
        module
        { programs.ensemblr.fleet = fleet; }
      ];
    }).config;

  closed = evaluate { };
  open = evaluate { openFirewall = true; };
  moved = evaluate {
    openFirewall = true;
    port = 7363;
  };

  checks = {
    "the firewall stays closed by default" = closed.networking.firewall.allowedTCPPorts == [ ];
    "openFirewall opens the Release channel's Fleet port" =
      open.networking.firewall.allowedTCPPorts == [ 7362 ];
    "a changed port is the one opened" = moved.networking.firewall.allowedTCPPorts == [ 7363 ];
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (
  failed == [ ]
) "Ensemblr's NixOS module failed: ${lib.concatStringsSep "; " failed}";
runCommand "ensemblr-nixos-module" { } "touch $out"
