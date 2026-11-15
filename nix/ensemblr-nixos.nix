# The NixOS module for Ensemblr: `programs.ensemblr.fleet`. The daemon runs
# as the user's own service from the Home Manager module
# (`homeManagerModules.ensemblr`), which can't touch the system firewall. A
# NixOS Machine in a Fleet drops the other members' connections to its port
# until the firewall lets them in (ADR 0190, 0192), so this module only opens
# that port. `self` is this flake, unused, for the same shape as the others.
_self:
{ config, lib, ... }:

let
  inherit (lib)
    mkEnableOption
    mkIf
    mkOption
    types
    ;
  cfg = config.programs.ensemblr.fleet;
in
{
  options.programs.ensemblr.fleet = {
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

  config = mkIf cfg.openFirewall {
    networking.firewall.allowedTCPPorts = [ cfg.port ];
  };
}
