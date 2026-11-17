# The NixOS module for Ensemblr: `programs.ensemblr.fleet` and
# `programs.ensemblr.portRange`. The daemon runs as the user's own service
# from the Home Manager module (`homeManagerModules.ensemblr`), which can't
# touch the system firewall. A NixOS Machine in a Fleet drops the other
# members' connections to its port until the firewall lets them in (ADR 0190,
# 0192), and a dev server on a Workspace's port is out of reach from other
# devices the same way (ADR 0196), so this module only opens those ports.
# `self` is this flake, unused, for the same shape as the others.
_self:
{ config, lib, ... }:

let
  inherit (lib)
    mkEnableOption
    mkIf
    mkMerge
    mkOption
    types
    ;
  cfg = config.programs.ensemblr;
in
{
  options.programs.ensemblr = {
    fleet = {
      openFirewall = mkEnableOption "the Fleet's port in the firewall, so the other Machines in the Fleet reach this one";

      port = mkOption {
        type = types.port;
        default = 7362;
        description = ''
          The port this Machine's Environment listens on for the Fleet: 7362
          for Release, 7363 for Dev. Change it here too when the Environment's
          Fleet settings change it.
        '';
      };
    };

    portRange = {
      openFirewall = mkEnableOption "the Workspaces' ports in the firewall, so other devices reach their dev servers";

      from = mkOption {
        type = types.port;
        default = 41000;
        description = ''
          The first port Workspaces get. Keep it and `to` the same as the
          Home Manager module's `programs.ensemblr.portRange`, which gives
          the daemon the range; its default is 41000-41999.
        '';
      };

      to = mkOption {
        type = types.port;
        default = 41999;
        description = "The last port Workspaces get, included.";
      };
    };
  };

  config = mkMerge [
    (mkIf cfg.fleet.openFirewall {
      networking.firewall.allowedTCPPorts = [ cfg.fleet.port ];
    })
    (mkIf cfg.portRange.openFirewall {
      assertions = [
        {
          assertion = cfg.portRange.from > 0 && cfg.portRange.from <= cfg.portRange.to;
          message = "programs.ensemblr.portRange needs 0 < from <= to.";
        }
      ];
      networking.firewall.allowedTCPPortRanges = [ { inherit (cfg.portRange) from to; } ];
    })
  ];
}
