# Home Manager module for the Nix-managed Ensemblr release channel. It keeps
# a running daemon and app in place across a switch; the new build takes over
# after their next restart, so agents and open windows are not interrupted.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.ensemblr;
  inherit (lib)
    literalExpression
    mkEnableOption
    mkIf
    mkOption
    types
    ;

  template = import ./unit-template.nix {
    inherit lib;
    path = ../apps/ensemblr/crates/ensemblr-daemon/systemd/ensemblr-daemon.service;
  };
  daemon = "${cfg.package}/bin/ensemblr-daemon";
  daemonWithPath = pkgs.writeShellScript "ensemblr-daemon-path" ''
    export PATH="''${PATH:+$PATH:}${lib.makeBinPath cfg.daemon.extraPath}"
    exec ${daemon} "$@"
  '';
  environment =
    cfg.daemon.environment
    // lib.optionalAttrs (cfg.daemon.shell != null) { SHELL = cfg.daemon.shell; }
    // lib.optionalAttrs (cfg.portRange != null) {
      ENSEMBLR_PORT_RANGE = "${toString cfg.portRange.from}-${toString cfg.portRange.to}";
    }
    // {
      ENSEMBLR_LOG = cfg.logLevel;
    };
  ownedEnvironment = [
    "ENSEMBLR_BUILD_CHANNEL"
    "ENSEMBLR_BUILD_PACKAGE_MANAGER"
    "ENSEMBLR_LOG"
    "ENSEMBLR_PORT_RANGE"
  ];
  environmentIsUnowned = lib.all (name: !(cfg.daemon.environment ? ${name})) ownedEnvironment;
  # systemd reads `Environment="NAME=value"` with C-style escapes, and
  # expands `%` specifiers in it, so a value's `%` is written `%%`.
  quote = value: ''"${lib.replaceStrings [ "\\" "\"" "%" ] [ "\\\\" "\\\"" "%%" ] value}"'';
in
{
  options.programs.ensemblr = {
    enable = mkEnableOption "Ensemblr: its daemon, CLI and Linux app";

    package = mkOption {
      type = types.package;
      default =
        self.packages.${pkgs.stdenv.hostPlatform.system}.${
          if cfg.headless then "ensemblr-headless" else "ensemblr"
        };
      defaultText = literalExpression "ensemblr.packages.\${pkgs.stdenv.hostPlatform.system}.ensemblr (ensemblr-headless when headless)";
      description = "The Ensemblr package built from the flake's revision.";
    };

    headless = mkOption {
      type = types.bool;
      default = false;
      description = ''
        Run Ensemblr on a server with no display, for an app on another
        Machine to reach over SSH (ADR 0193). The package is
        `ensemblr-headless`: the daemon and the CLI, with no app and no
        GPUI libraries. There is no `ensemblr-ui` service, and
        `ui.autostart` must stay off.

        The daemon's user service stops when the last login ends unless
        lingering is on. Enable it with `loginctl enable-linger <user>`, or
        on NixOS with `users.users.<name>.linger = true`.

        With no keyring on the server, run `ensemblr secrets
        use-file-store` once, so the daemon keeps secrets in a file only
        you can read. The daemon keeps its data under
        `$XDG_DATA_HOME/dev.ensemblr.app` (default
        `~/.local/share/dev.ensemblr.app`).
      '';
    };

    logLevel = mkOption {
      type = types.str;
      default = "info";
      example = "info,ensemblr_daemon=debug";
      description = "The tracing filter the daemon writes to the journal.";
    };

    portRange = mkOption {
      type = types.nullOr (
        types.submodule {
          options = {
            from = mkOption {
              type = types.port;
              description = "The range's first port, above 0.";
            };
            to = mkOption {
              type = types.port;
              description = "The range's last port, included.";
            };
          };
        }
      );
      default = null;
      example = literalExpression "{ from = 50000; to = 50999; }";
      description = ''
        The ports new Workspaces get as `ENSEMBLR_PORT`, which dev servers
        listen on (ADR 0196). `null` leaves the daemon's own range,
        41000-41999. A Workspace keeps the port it has. On NixOS,
        `nixosModules.ensemblr`'s `programs.ensemblr.portRange` opens the
        same range in the firewall.
      '';
    };

    daemon = {
      extraPath = mkOption {
        type = types.listOf types.package;
        default = [ ];
        example = literalExpression "[ pkgs.git pkgs.gh pkgs.ripgrep ]";
        description = "Packages whose bin directories are appended to the daemon's PATH.";
      };
      environment = mkOption {
        type = types.attrsOf types.str;
        default = { };
        description = "Additional non-ownership environment variables for the daemon's user service.";
      };
      shell = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = literalExpression ''"''${pkgs.fish}/bin/fish"'';
        description = "The login shell from which the daemon discovers Harnesses and tools.";
      };
    };

    ui.autostart = mkOption {
      type = types.bool;
      default = !cfg.headless;
      defaultText = literalExpression "!config.programs.ensemblr.headless";
      description = ''
        Whether to start the app hidden with the graphical session. The
        app's Settings › General shows this choice as managed by Nix and
        can't change it.
      '';
    };
  };

  config = mkIf cfg.enable {
    assertions = [
      {
        assertion = pkgs.stdenv.hostPlatform.isLinux;
        message = "programs.ensemblr is for Linux; use the Mac bundle on macOS.";
      }
      {
        assertion = !(cfg.headless && cfg.ui.autostart);
        message = "programs.ensemblr.headless has no app, so ui.autostart must be off.";
      }
      {
        assertion = environmentIsUnowned;
        message = "programs.ensemblr owns its build identity, ENSEMBLR_LOG and ENSEMBLR_PORT_RANGE; use logLevel and portRange.";
      }
      {
        assertion =
          cfg.portRange == null || (cfg.portRange.from > 0 && cfg.portRange.from <= cfg.portRange.to);
        message = "programs.ensemblr.portRange needs 0 < from <= to.";
      }
    ];
    home.packages = [ cfg.package ];

    systemd.user.services.ensemblr-daemon = {
      Unit = {
        inherit (template.Unit) Description;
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

    # The unit is always there, so the app can tell Nix decides whether it
    # opens at login (ADR 0143); only `ui.autostart` makes the graphical
    # session want it.
    systemd.user.services.ensemblr-ui = mkIf (!cfg.headless) {
      Unit = {
        Description = "Ensemblr app";
        After = [
          "graphical-session.target"
          "ensemblr-daemon.service"
        ];
        PartOf = [ "graphical-session.target" ];
        X-SwitchMethod = "keep-old";
      };
      Service = {
        ExecStart = "${cfg.package}/bin/ensemblr-app --hidden";
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install.WantedBy = lib.optional cfg.ui.autostart "graphical-session.target";
    };
  };
}
