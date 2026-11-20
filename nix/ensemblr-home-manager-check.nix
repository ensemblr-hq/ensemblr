# Evaluates `programs.ensemblr` without importing Home Manager. This check
# also builds a two-package profile to prove Ensemblr 0.2's priority-5 CLI
# wins the temporary collision with this package's priority-6 CLI.
{
  lib,
  pkgs,
  runCommand,
  module,
  package,
}:

let
  stub.options = {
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

  evaluate =
    settings:
    (lib.evalModules {
      modules = [
        stub
        module
        {
          _module.args.pkgs = pkgs;
          programs.ensemblr = {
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
      environment = {
        GREETING = ''say "hi"'';
        PS4 = "%Y> ";
        ENSEMBLR_DIRS = "/tmp/ensemblr";
      };
    };
  };
  ownershipOverride = evaluate {
    daemon.environment.ENSEMBLR_BUILD_CHANNEL = "dev";
  };
  ranged = evaluate {
    portRange = {
      from = 50000;
      to = 50999;
    };
  };
  reversed = evaluate {
    portRange = {
      from = 50999;
      to = 50000;
    };
  };
  rangeOverride = evaluate {
    daemon.environment.ENSEMBLR_PORT_RANGE = "50000-50999";
  };

  headless = evaluate { headless = true; };
  headlessWithApp = evaluate {
    headless = true;
    ui.autostart = true;
  };

  daemonOf = config: config.systemd.user.services.ensemblr-daemon;
  ui = plain.systemd.user.services.ensemblr-ui;

  legacy = runCommand "ensemblr-0.2-collision-probe" { meta.priority = 5; } ''
    mkdir -p $out/bin
    touch $out/bin/ensemblr
    chmod +x $out/bin/ensemblr
  '';
  collisionProfile = pkgs.buildEnv {
    name = "ensemblr-cutover-collision";
    paths = [
      package
      legacy
    ];
  };

  checks = {
    "the module's assertions hold" = lib.all (assertion: assertion.assertion) plain.assertions;
    "the package is installed" = plain.home.packages == [ package ];
    "Ensemblr 0.2 keeps the colliding CLI during cutover" = package.meta.priority == 6;
    "the daemon runs the package's binary" =
      (daemonOf plain).Service.ExecStart == "${package}/bin/ensemblr-daemon";
    "the daemon logs at info" = (daemonOf plain).Service.Environment == [ ''"ENSEMBLR_LOG=info"'' ];
    "the daemon starts at login" = (daemonOf plain).Install.WantedBy == [ "default.target" ];
    "the daemon stops the template's way" =
      (daemonOf plain).Service.KillMode == "mixed" && (daemonOf plain).Service.TimeoutStopSec == "30";
    "a switch leaves a running daemon alone" = (daemonOf plain).Unit.X-SwitchMethod == "keep-old";
    "the app starts hidden" = ui.Service.ExecStart == "${package}/bin/ensemblr-app --hidden";
    "the app starts with the graphical session" = ui.Install.WantedBy == [ "graphical-session.target" ];
    "a switch leaves a running app alone" = ui.Unit.X-SwitchMethod == "keep-old";
    "the app can be left out of login" =
      custom.systemd.user.services.ensemblr-ui.Install.WantedBy == [ ];
    "headless installs the daemon and CLI package" =
      map (installed: installed.pname) headless.home.packages == [ "ensemblr-headless" ];
    "headless has no app service" = !(headless.systemd.user.services ? ensemblr-ui);
    "headless installs no desktop files or icons" =
      let
        hook = (builtins.head headless.home.packages).postInstall;
      in
      !(lib.hasInfix "$out/share/applications" hook || lib.hasInfix "$out/share/icons" hook);
    "headless still runs the daemon" = headless.systemd.user.services ? ensemblr-daemon;
    "headless holds with the app off" = lib.all (assertion: assertion.assertion) headless.assertions;
    "headless refuses an app at login" = lib.any (
      assertion: !assertion.assertion
    ) headlessWithApp.assertions;
    "compiled ownership cannot be overridden" = lib.any (
      assertion: !assertion.assertion
    ) ownershipOverride.assertions;
    "a port range reaches the daemon" =
      lib.elem ''"ENSEMBLR_PORT_RANGE=50000-50999"'' (daemonOf ranged).Service.Environment
      && lib.all (assertion: assertion.assertion) ranged.assertions;
    "a reversed port range is refused" = lib.any (assertion: !assertion.assertion) reversed.assertions;
    "the port range is set only through portRange" = lib.any (
      assertion: !assertion.assertion
    ) rangeOverride.assertions;
    "the environment is quoted and complete" =
      lib.sort lib.lessThan (daemonOf custom).Service.Environment == [
        ''"ENSEMBLR_DIRS=/tmp/ensemblr"''
        ''"ENSEMBLR_LOG=debug"''
        ''"GREETING=say \"hi\""''
        ''"PS4=%%Y> "''
        ''"SHELL=/bin/zsh"''
      ];
    "extra PATH entries go through a script" =
      (daemonOf custom).Service.ExecStart != "${package}/bin/ensemblr-daemon"
      && lib.hasPrefix builtins.storeDir (daemonOf custom).Service.ExecStart;
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (
  failed == [ ]
) "the Ensemblr home-manager module failed: ${lib.concatStringsSep "; " failed}";
runCommand "ensemblr-home-manager-module" { } ''
  test "$(readlink -f ${collisionProfile}/bin/ensemblr)" = "${legacy}/bin/ensemblr"
  touch $out
''
