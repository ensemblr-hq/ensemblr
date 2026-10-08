# The home-manager module: `programs.concierge`. It installs the package,
# runs the daemon as a systemd user unit and starts the UI, hidden, with the
# graphical session. `self` is this flake, for the default package.
#
# The daemon unit takes its [Service] keys from the one unit template,
# crates/concierge-daemon/systemd/concierge-daemon.service, so every way of
# installing Concierge stops and restarts the daemon the same way.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.concierge;
  inherit (lib)
    literalExpression
    mkEnableOption
    mkIf
    mkOption
    types
    ;

  template = import ./unit-template.nix {
    inherit lib;
    path = ../crates/concierge-daemon/systemd/concierge-daemon.service;
  };

  daemon = "${cfg.package}/bin/concierge-daemon";

  # A systemd unit can only replace PATH, not extend it, so a short script
  # appends to the PATH the user manager gives the unit and then becomes the
  # daemon.
  daemonWithPath = pkgs.writeShellScript "concierge-daemon-path" ''
    export PATH="''${PATH:+$PATH:}${lib.makeBinPath cfg.daemon.extraPath}"
    exec ${daemon} "$@"
  '';

  environment = {
    CONCIERGE_LOG = cfg.logLevel;
  }
  // lib.optionalAttrs (cfg.daemon.shell != null) { SHELL = cfg.daemon.shell; }
  // cfg.daemon.environment;

  # systemd reads `Environment="NAME=value"` with C-style escapes.
  quote = value: ''"${lib.replaceStrings [ "\\" "\"" ] [ "\\\\" "\\\"" ] value}"'';
in
{
  options.programs.concierge = {
    enable = mkEnableOption "Concierge: its daemon, CLI and Linux app";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.concierge;
      defaultText = literalExpression "concierge.packages.\${pkgs.stdenv.hostPlatform.system}.concierge";
      description = "The Concierge package, built from the flake's revision.";
    };

    logLevel = mkOption {
      type = types.str;
      default = "info";
      example = "info,concierge_daemon=debug";
      description = ''
        What the daemon logs to the journal: `CONCIERGE_LOG`, in tracing's
        target syntax.
      '';
    };

    daemon = {
      extraPath = mkOption {
        type = types.listOf types.package;
        default = [ ];
        example = literalExpression "[ pkgs.git pkgs.ripgrep ]";
        description = ''
          Packages whose `bin` directories go at the end of the daemon's
          `PATH`. The daemon finds `claude` and the tools it runs through
          the login shell's `PATH` first; this covers what that shell does
          not have.
        '';
      };

      environment = mkOption {
        type = types.attrsOf types.str;
        default = { };
        example = {
          CONCIERGE_WEBHOOK_PORT = "48000";
        };
        description = ''
          Extra environment variables for the daemon. systemd expands
          specifiers in the values, so write a literal `%` as `%%`.
        '';
      };

      shell = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = literalExpression ''"''${pkgs.fish}/bin/fish"'';
        description = ''
          The login shell the daemon reads `PATH` from to find `claude`, as
          `SHELL`. Null keeps the `SHELL` the user's systemd manager has,
          and without one the daemon uses `/bin/sh`.
        '';
      };
    };

    ui.autostart = mkOption {
      type = types.bool;
      default = true;
      description = ''
        Whether to start `concierge-linux --hidden` with the graphical
        session, for the tray icon and the global hotkey.
      '';
    };
  };

  config = mkIf cfg.enable {
    assertions = [
      {
        assertion = pkgs.stdenv.hostPlatform.isLinux;
        message = "programs.concierge is for Linux; the Mac app ships on its own.";
      }
    ];

    home.packages = [ cfg.package ];

    systemd.user.services.concierge-daemon = {
      Unit = {
        inherit (template.Unit) Description;
        # A switch never stops a running daemon, and with it every running
        # Task; the new build takes over at the next login or restart.
        X-SwitchMethod = "keep-old";
      };
      Service = {
        inherit (template.Service)
          Type
          KillMode
          TimeoutStopSec
          Restart
          RestartSec
          ;
        ExecStart = if cfg.daemon.extraPath == [ ] then daemon else "${daemonWithPath}";
        Environment = lib.mapAttrsToList (name: value: quote "${name}=${value}") environment;
      };
      Install.WantedBy = [ template.Install.WantedBy ];
    };

    systemd.user.services.concierge-ui = mkIf cfg.ui.autostart {
      Unit = {
        Description = "Concierge app";
        After = [
          "graphical-session.target"
          "concierge-daemon.service"
        ];
        PartOf = [ "graphical-session.target" ];
        # A switch doesn't restart the app either: that would close an open
        # Main window or Quick panel. The new build starts at the next login.
        X-SwitchMethod = "keep-old";
      };
      Service = {
        ExecStart = "${cfg.package}/bin/concierge-linux --hidden";
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };
  };
}
