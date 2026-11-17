# Evaluates Ensemblr's NixOS module without NixOS: a stub declares the
# options it sets. `just flake-check` (`nix flake check --no-build`) catches a
# broken module without building anything.
{
  lib,
  runCommand,
  module,
}:

let
  stub = {
    options.assertions = lib.mkOption {
      type = lib.types.listOf lib.types.unspecified;
      default = [ ];
    };
    options.networking.firewall.allowedTCPPorts = lib.mkOption {
      type = lib.types.listOf lib.types.port;
      default = [ ];
    };
    options.networking.firewall.allowedTCPPortRanges = lib.mkOption {
      type = lib.types.listOf (lib.types.attrsOf lib.types.port);
      default = [ ];
    };
  };

  evaluate =
    settings:
    (lib.evalModules {
      modules = [
        stub
        module
        { programs.ensemblr = settings; }
      ];
    }).config;

  closed = evaluate { };
  open = evaluate { fleet.openFirewall = true; };
  moved = evaluate {
    fleet = {
      openFirewall = true;
      port = 7363;
    };
  };
  ranged = evaluate { portRange.openFirewall = true; };
  rangeMoved = evaluate {
    portRange = {
      openFirewall = true;
      from = 50000;
      to = 50999;
    };
  };
  reversed = evaluate {
    portRange = {
      openFirewall = true;
      from = 50999;
      to = 50000;
    };
  };

  ranges = config: config.networking.firewall.allowedTCPPortRanges;

  checks = {
    "the firewall stays closed by default" =
      closed.networking.firewall.allowedTCPPorts == [ ] && ranges closed == [ ];
    "openFirewall opens the Release channel's Fleet port" =
      open.networking.firewall.allowedTCPPorts == [ 7362 ];
    "a changed port is the one opened" = moved.networking.firewall.allowedTCPPorts == [ 7363 ];
    "the Fleet's port opens no Workspace ports" = ranges open == [ ];
    "portRange.openFirewall opens the daemon's default range" =
      ranges ranged == [
        {
          from = 41000;
          to = 41999;
        }
      ];
    "a changed range is the one opened" =
      ranges rangeMoved == [
        {
          from = 50000;
          to = 50999;
        }
      ];
    "a range holds its assertions" = lib.all (assertion: assertion.assertion) rangeMoved.assertions;
    "a reversed range is refused" = lib.any (assertion: !assertion.assertion) reversed.assertions;
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (
  failed == [ ]
) "Ensemblr's NixOS module failed: ${lib.concatStringsSep "; " failed}";
runCommand "ensemblr-nixos-module" { } "touch $out"
