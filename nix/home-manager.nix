# The home-manager module: `programs.concierge`. It installs the package,
# runs the daemon as a systemd user unit and starts the UI, hidden, with the
# graphical session. `self` is this flake, for the default package.
#
# It also puts "Send to Concierge" where other apps look for it (ADR 0039):
# the package brings the Open with entry and the Dolphin, Nemo and Thunar
# menus; the module links Nautilus's script, the browser extension and its
# native messaging host, and on request installs KDE's Share menu plugin.
#
# The daemon unit takes its [Service] keys from the one unit template,
# apps/concierge/crates/concierge-daemon/systemd/concierge-daemon.service, so every way of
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
  system = pkgs.stdenv.hostPlatform.system;
  inherit (lib)
    literalExpression
    mkEnableOption
    mkIf
    mkOption
    types
    ;

  template = import ./unit-template.nix {
    inherit lib;
    path = ../apps/concierge/crates/concierge-daemon/systemd/concierge-daemon.service;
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

  # The browser extension, and the native messaging host's manifests
  # pointing at this package's host.
  browser = cfg.share.browserPackage.override {
    hostPath = "${cfg.package}/libexec/concierge/browser-host";
  };
  hostManifest = "dev.ensemblr.concierge.json";
  hostOf = kind: "${browser}/share/concierge/browser/host/${kind}/${hostManifest}";
  # Where each browser looks for native messaging hosts, under the home
  # directory (Firefox) or the XDG config directory (the Chromium family).
  chromiumHosts = {
    chromium = "chromium/NativeMessagingHosts";
    google-chrome = "google-chrome/NativeMessagingHosts";
    brave = "BraveSoftware/Brave-Browser/NativeMessagingHosts";
  };
  chromiumBrowsers = lib.filter (name: chromiumHosts ? ${name}) cfg.share.browsers;

  # The Share menu plugin runs this package's app by its store path, so it
  # works whatever PATH Plasma and the app that hosts the menu have.
  kdePlugin =
    if cfg.share.kde.package ? override then
      cfg.share.kde.package.override { conciergeApp = "${cfg.package}/bin/concierge-app"; }
    else
      cfg.share.kde.package;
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
        Whether to start `concierge-app --hidden` with the graphical
        session, for the tray icon and the global hotkey. The app's
        Settings › General shows this choice and names this option, but
        can't change it.
      '';
    };

    share = {
      nautilus = mkOption {
        type = types.bool;
        default = true;
        description = ''
          Whether to put "Send to Concierge" in Nautilus's Scripts menu. Open
          with and the Dolphin, Nemo and Thunar menus come with the package.
        '';
      };

      browsers = mkOption {
        type = types.listOf (
          types.enum [
            "firefox"
            "chromium"
            "google-chrome"
            "brave"
          ]
        );
        default = [
          "firefox"
          "chromium"
          "google-chrome"
          "brave"
        ];
        description = ''
          The browsers whose "Send to Concierge" extension may reach the app:
          each gets the native messaging host's manifest. The extension
          itself is linked to `$XDG_DATA_HOME/concierge/browser` and loaded
          by hand; docs/linux-share.md says how.
        '';
      };

      browserPackage = mkOption {
        type = types.package;
        default = self.packages.${system}.concierge-browser;
        defaultText = literalExpression "concierge.packages.\${pkgs.stdenv.hostPlatform.system}.concierge-browser";
        description = ''
          The browser extension. It takes the host's path as `hostPath`
          through `override`.
        '';
      };

      kde = {
        enable = mkEnableOption ''
          "Send to Concierge" in KDE's Share menu, the one Spectacle, Gwenview
          and Okular show. It is a Qt plugin, so the flake's nixpkgs must
          follow the one your Plasma comes from
        '';

        package = mkOption {
          type = types.package;
          default = self.packages.${system}.concierge-purpose;
          defaultText = literalExpression "concierge.packages.\${pkgs.stdenv.hostPlatform.system}.concierge-purpose";
          description = "The Purpose plugin for KDE's Share menu.";
        };
      };
    };
  };

  config = mkIf cfg.enable {
    assertions = [
      {
        assertion = pkgs.stdenv.hostPlatform.isLinux;
        message = "programs.concierge is for Linux; the Mac app ships on its own.";
      }
    ];

    home.packages = [ cfg.package ] ++ lib.optional cfg.share.kde.enable kdePlugin;

    xdg.dataFile = {
      "nautilus/scripts/Send to Concierge" = mkIf cfg.share.nautilus {
        source = "${cfg.package}/share/concierge/nautilus/Send to Concierge";
      };
      # A path that stays put across updates, for the browser's "Load
      # unpacked", which remembers where it loaded from.
      "concierge/browser" = mkIf (cfg.share.browsers != [ ]) {
        source = "${browser}/share/concierge/browser";
      };
    };

    home.file.".mozilla/native-messaging-hosts/${hostManifest}" =
      mkIf (lib.elem "firefox" cfg.share.browsers)
        {
          source = hostOf "firefox";
        };

    xdg.configFile = lib.listToAttrs (
      map (name: {
        name = "${chromiumHosts.${name}}/${hostManifest}";
        value.source = hostOf "chromium";
      }) chromiumBrowsers
    );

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

    # The unit is always there, so the app can tell Nix decides whether it
    # opens at login (ADR 0143); only `ui.autostart` makes the graphical
    # session want it.
    systemd.user.services.concierge-ui = {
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
        ExecStart = "${cfg.package}/bin/concierge-app --hidden";
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install.WantedBy = lib.optional cfg.ui.autostart "graphical-session.target";
    };
  };
}
