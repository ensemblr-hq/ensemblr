# Evaluates the NixOS module without NixOS: a stub declares the options the
# module sets, and the checks below read what it wrote. They happen at
# evaluation, so `just flake-check` (`nix flake check --no-build`) catches a
# broken module without building anything, the generated files included.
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
      environment.systemPackages = lib.mkOption {
        type = lib.types.listOf lib.types.package;
        default = [ ];
      };
      users.users = lib.mkOption {
        type = lib.types.attrsOf lib.types.anything;
        default = { };
      };
      users.groups = lib.mkOption {
        type = lib.types.attrsOf lib.types.anything;
        default = { };
      };
      networking.firewall.allowedTCPPorts = lib.mkOption {
        type = lib.types.listOf lib.types.port;
        default = [ ];
      };
      systemd.services = lib.mkOption {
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
          services.concierge-server = {
            enable = true;
          }
          // settings;
        }
      ];
    }).config;

  plain = evaluate { settings.mail.transport = "log"; };
  unmailed = evaluate { };
  custom = evaluate {
    settings = {
      listen = "[::]:9000";
      accounts.allowed_domains = [ "example.com" ];
    };
    smtpPasswordFile = "/run/secrets/smtp";
    openFirewall = true;
  };
  broken = evaluate { settings.listen = "localhost"; };

  serviceOf = config: config.systemd.services.concierge-server.serviceConfig;
  credential = "/run/credentials/concierge-server.service/smtp-password";
  # What a generated file says: pkgs.formats.toml keeps the value it writes
  # on the derivation, and writeShellScriptBin its text. A regex can't hold a
  # store path's context, so the wrapper's text and its needle drop it.
  configOf = config: config.services.concierge-server.configFile.value;
  admin = builtins.unsafeDiscardStringContext (lib.head plain.environment.systemPackages).text;
  plainConfig = builtins.unsafeDiscardStringContext "${plain.services.concierge-server.configFile}";

  checks = {
    "the module's assertions hold" = lib.all (assertion: assertion.assertion) plain.assertions;
    "mail has to go somewhere" = !(lib.all (a: a.assertion) unmailed.assertions);
    "a listen address without a port is refused" = !(lib.all (a: a.assertion) broken.assertions);
    "the service runs the package's binary on the generated config" =
      (serviceOf plain).ExecStart
      == "${package}/bin/concierge-server serve --config ${plain.services.concierge-server.configFile}";
    "the service starts at boot and restarts on failure" =
      plain.systemd.services.concierge-server.wantedBy == [ "multi-user.target" ]
      && (serviceOf plain).Restart == "on-failure";
    "the service runs as the static user concierge-server, with a state directory" =
      !((serviceOf plain) ? DynamicUser)
      && (serviceOf plain).User == "concierge-server"
      && (serviceOf plain).Group == "concierge-server"
      && (serviceOf plain).StateDirectory == "concierge-server"
      && plain.users.users.concierge-server.isSystemUser
      && plain.users.users.concierge-server.group == "concierge-server"
      && plain.users.groups ? concierge-server;
    "the service is hardened" =
      (serviceOf plain).ProtectSystem == "strict"
      && (serviceOf plain).NoNewPrivileges
      && (serviceOf plain).CapabilityBoundingSet == ""
      &&
        (serviceOf plain).RestrictAddressFamilies == [
          "AF_INET"
          "AF_INET6"
          "AF_UNIX"
        ]
      && lib.elem "@system-service" (serviceOf plain).SystemCallFilter;
    "listens on loopback unless told otherwise" =
      plain.services.concierge-server.settings.listen == "127.0.0.1:8470"
      && plain.services.concierge-server.settings.database == "/var/lib/concierge-server/concierge.db";
    "the firewall stays closed by default" = plain.networking.firewall.allowedTCPPorts == [ ];
    "the firewall opens the listen port, IPv6 address or not" =
      custom.networking.firewall.allowedTCPPorts == [ 9000 ];
    "there is no credential without an SMTP password file" = (serviceOf plain).LoadCredential == [ ];
    "the SMTP password goes in through LoadCredential" =
      (serviceOf custom).LoadCredential == [ "smtp-password:/run/secrets/smtp" ];
    "the admin wrapper is installed, and the package itself is not" =
      lib.length plain.environment.systemPackages == 1
      && (lib.head plain.environment.systemPackages).name != package.name;
    "the generated config holds the settings, and no password file without one" =
      (configOf plain).listen == "127.0.0.1:8470"
      && (configOf plain).database == "/var/lib/concierge-server/concierge.db"
      && !(lib.hasAttrByPath [ "mail" "smtp" "password_file" ] (configOf plain));
    "the generated config holds custom settings and the password file" =
      (configOf custom).listen == "[::]:9000"
      && (configOf custom).accounts.allowed_domains == [ "example.com" ]
      && (configOf custom).mail.smtp.password_file == credential;
    # It switches to the service's user instead of running as root, so the
    # files it makes belong to the service, and never reads the credential.
    "the admin wrapper runs as the service's user, umask 077, without the credential" =
      lib.hasInfix "runuser -u concierge-server -- " admin
      && lib.hasInfix "umask 077" admin
      && lib.any (
        line:
        builtins.match "[[:space:]]*export CONCIERGE_SERVER_CONFIG=[^ ]*-concierge-server-admin\\.toml" line
        != null
      ) (lib.splitString "\n" admin)
      && !(lib.hasInfix "CONCIERGE_SERVER_CONFIG=${plainConfig}" admin);
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (failed == [ ]) "the NixOS module failed: ${lib.concatStringsSep "; " failed}";
runCommand "concierge-nixos-module" { } "touch $out"
