# Evaluates the home-manager module without home-manager: a stub declares the
# options the module sets, and the checks below read what it wrote. All of it
# happens at evaluation, so `just flake-check` (`nix flake check --no-build`)
# catches a broken module without building anything.
{
  lib,
  pkgs,
  runCommand,
  module,
  # The flake's package, which the module must default to.
  package,
}:

let
  stub = {
    options = {
      assertions = lib.mkOption {
        type = lib.types.listOf lib.types.unspecified;
        default = [ ];
      };
      home.packages = lib.mkOption {
        type = lib.types.listOf lib.types.package;
        default = [ ];
      };
      systemd.user.services = lib.mkOption {
        type = lib.types.attrsOf lib.types.anything;
        default = { };
      };
    };
  };

  evaluate =
    settings:
    (lib.evalModules {
      modules = [
        stub
        module
        {
          _module.args.pkgs = pkgs;
          programs.concierge = {
            enable = true;
          }
          // settings;
        }
      ];
    }).config;

  plain = evaluate { };
  custom = evaluate {
    logLevel = "debug";
    ui.autostart = false;
    daemon = {
      shell = "/bin/zsh";
      extraPath = [ pkgs.hello ];
      environment.GREETING = ''say "hi"'';
    };
  };

  daemonOf = config: config.systemd.user.services.concierge-daemon;
  ui = plain.systemd.user.services.concierge-ui;

  checks = {
    "the module's assertions hold" = lib.all (assertion: assertion.assertion) plain.assertions;
    "the package is installed" = plain.home.packages == [ package ];
    "the daemon runs the package's binary" =
      (daemonOf plain).Service.ExecStart == "${package}/bin/concierge-daemon";
    "the daemon logs at info" = (daemonOf plain).Service.Environment == [ ''"CONCIERGE_LOG=info"'' ];
    "the daemon starts at login" = (daemonOf plain).Install.WantedBy == [ "default.target" ];
    "the daemon stops the template's way" =
      (daemonOf plain).Service.KillMode == "mixed" && (daemonOf plain).Service.TimeoutStopSec == "30";
    "a switch leaves a running daemon alone" = (daemonOf plain).Unit.X-SwitchMethod == "keep-old";
    "the app starts hidden" = ui.Service.ExecStart == "${package}/bin/concierge-linux --hidden";
    "the app starts with the graphical session" = ui.Install.WantedBy == [ "graphical-session.target" ];
    "a switch leaves a running app alone" = ui.Unit.X-SwitchMethod == "keep-old";
    "the app can be left out" = !(custom.systemd.user.services ? concierge-ui);
    "the environment is quoted and complete" =
      lib.sort lib.lessThan (daemonOf custom).Service.Environment == [
        ''"CONCIERGE_LOG=debug"''
        ''"GREETING=say \"hi\""''
        ''"SHELL=/bin/zsh"''
      ];
    "extra PATH entries go through a script" =
      (daemonOf custom).Service.ExecStart != "${package}/bin/concierge-daemon"
      && lib.hasPrefix builtins.storeDir (daemonOf custom).Service.ExecStart;
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (
  failed == [ ]
) "the home-manager module failed: ${lib.concatStringsSep "; " failed}";
runCommand "concierge-home-manager-module" { } "touch $out"
