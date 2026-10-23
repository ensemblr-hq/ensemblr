# The NixOS module for the Sync server: `services.concierge-server` (ADR
# 0065). It runs `concierge-server serve` as a hardened systemd service as the
# system user `concierge-server`, with a state directory for the SQLite
# database, and writes the server's TOML config from `settings`. `self` is this
# flake, for the default package.
#
# The server speaks plain HTTP. Put a reverse proxy with TLS in front of it
# (packaging/server/README.md has a Caddy example); it listens on loopback
# unless `settings.listen` says otherwise.
#
# The server's admin commands open the database from the host, so the module
# installs a `concierge-server` wrapper that points them at this config and
# runs them as the service's user. It needs root to switch to that user. Run as
# root itself, SQLite could leave `-wal` and `-shm` files the service can't
# write.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.concierge-server;
  inherit (lib)
    literalExpression
    mkEnableOption
    mkIf
    mkOption
    types
    ;

  settingsFormat = pkgs.formats.toml { };

  # Where the service's LoadCredential puts the SMTP password: systemd names
  # the directory after the unit.
  credentialName = "smtp-password";
  credentialPath = "/run/credentials/concierge-server.service/${credentialName}";

  # `settings`, plus the password file when `smtpPasswordFile` names one.
  configFile = settingsFormat.generate "concierge-server.toml" (
    lib.recursiveUpdate cfg.settings (
      lib.optionalAttrs (cfg.smtpPasswordFile != null) {
        mail.smtp.password_file = credentialPath;
      }
    )
  );

  # What the admin wrapper reads: `settings` alone. The credential above
  # exists only inside the service, and the admin commands mail nothing.
  adminConfigFile = settingsFormat.generate "concierge-server-admin.toml" cfg.settings;

  # The port in `ip:port` or `[ip]:port`, for the firewall.
  port = lib.toInt (builtins.head (builtins.match ".*:([0-9]+)" cfg.settings.listen));

  user = "concierge-server";

  # Runs the package's binary against this module's config, as the service's
  # user, so every file it makes belongs to the service. Not the package itself
  # in `systemPackages`: both would put a `concierge-server` on the PATH.
  admin = pkgs.writeShellScriptBin "concierge-server" ''
    if [ "$(id -u)" != 0 ]; then
      echo "concierge-server: run it as root, which switches to the service's user, ${user}" >&2
      exit 1
    fi
    umask 077
    export CONCIERGE_SERVER_CONFIG=${adminConfigFile}
    exec ${pkgs.util-linux}/bin/runuser -u ${user} -- ${cfg.package}/bin/concierge-server "$@"
  '';
in
{
  options.services.concierge-server = {
    enable = mkEnableOption "Concierge's Sync server";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.concierge-server;
      defaultText = literalExpression "concierge.packages.\${pkgs.stdenv.hostPlatform.system}.concierge-server";
      description = "The Sync server package, built from the flake's revision.";
    };

    settings = mkOption {
      type = types.submodule {
        freeformType = settingsFormat.type;

        options = {
          listen = mkOption {
            type = types.str;
            default = "127.0.0.1:8470";
            example = "0.0.0.0:8470";
            description = ''
              The address the server listens on, as `ip:port`, such as
              `[::1]:8470`. It speaks plain HTTP, so keep it on loopback and
              put a reverse proxy with TLS in front of it, unless the proxy
              is on another host.
            '';
          };

          database = mkOption {
            type = types.str;
            default = "/var/lib/concierge-server/concierge.db";
            description = ''
              The SQLite database. The service can write only below its state
              directory, `/var/lib/concierge-server`, and the admin commands
              refuse a database that isn't there, so the service has to have
              started once.
            '';
          };
        };
      };
      default = { };
      example = literalExpression ''
        {
          address = "https://sync.example.com";
          accounts = {
            sign_ups = true;
            allowed_domains = [ "example.com" ];
          };
          mail = {
            transport = "smtp";
            smtp = {
              host = "smtp.example.com";
              port = 587;
              security = "starttls";
              username = "concierge@example.com";
              from = "Concierge <concierge@example.com>";
            };
          };
        }
      '';
      description = ''
        The server's config file, as Nix. Every key of the TOML config goes
        here: `accounts`, `mail`, `published`, `limits` and the rest. The
        example config, `apps/concierge/crates/concierge-server/config.example.toml`, says
        what each does. Don't put the SMTP password here: it would end up in
        the Nix store; use `smtpPasswordFile`.
      '';
    };

    smtpPasswordFile = mkOption {
      type = types.nullOr (
        types.pathWith {
          inStore = false;
          absolute = true;
        }
      );
      default = null;
      example = "/run/secrets/concierge-smtp-password";
      description = ''
        A file with the SMTP server's password, outside the Nix store. The
        service reads it through systemd's `LoadCredential`, so only root
        needs to read it, and sets `mail.smtp.password_file` to where systemd
        puts the copy.
      '';
    };

    configFile = mkOption {
      type = types.path;
      readOnly = true;
      internal = true;
      default = configFile;
      description = "The config file the service reads, written from `settings`.";
    };

    openFirewall = mkOption {
      type = types.bool;
      default = false;
      description = ''
        Whether to open the TCP port of `settings.listen` in the firewall.
        Leave it off when a reverse proxy on this host is the only way in.
      '';
    };
  };

  config = mkIf cfg.enable {
    assertions = [
      {
        assertion = builtins.match ".*:([0-9]+)" cfg.settings.listen != null;
        message = "services.concierge-server.settings.listen must end in a port, like 127.0.0.1:8470.";
      }
      {
        # The server's default transport is SMTP, which needs `[mail.smtp]`,
        # and it stops at start-up without it.
        assertion = (cfg.settings.mail.transport or "smtp") == "log" || cfg.settings ? mail.smtp;
        message = "services.concierge-server.settings.mail.smtp must be set, unless settings.mail.transport is \"log\".";
      }
    ];

    users.users.${user} = {
      isSystemUser = true;
      group = user;
      description = "Concierge Sync server";
    };
    users.groups.${user} = { };

    environment.systemPackages = [ admin ];

    networking.firewall.allowedTCPPorts = mkIf cfg.openFirewall [ port ];

    systemd.services.concierge-server = {
      description = "Concierge Sync server";
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];

      serviceConfig = {
        ExecStart = "${cfg.package}/bin/concierge-server serve --config ${configFile}";
        Restart = "on-failure";
        RestartSec = "5s";

        # The database, in /var/lib/concierge-server. A static user rather than
        # a dynamic one, so the admin wrapper can run as the same user.
        User = user;
        Group = user;
        StateDirectory = "concierge-server";
        StateDirectoryMode = "0700";
        UMask = "0077";

        LoadCredential = lib.optional (
          cfg.smtpPasswordFile != null
        ) "${credentialName}:${cfg.smtpPasswordFile}";

        # The server needs the network and its state directory, and nothing
        # else.
        CapabilityBoundingSet = "";
        NoNewPrivileges = true;
        PrivateTmp = true;
        PrivateDevices = true;
        PrivateUsers = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        ProtectProc = "invisible";
        ProcSubset = "pid";
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        RestrictAddressFamilies = [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
        ];
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        RemoveIPC = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [
          "@system-service"
          "~@privileged"
        ];
      };
    };
  };
}
