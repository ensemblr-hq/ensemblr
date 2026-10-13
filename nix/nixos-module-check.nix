# Evaluates the NixOS module without NixOS: a stub declares the options the
# module sets, and the checks below read what it wrote. They happen at
# evaluation, so `just flake-check` (`nix flake check --no-build`) catches a
# broken module without building anything. Building the check also reads the
# config files the module generates.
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
  };

  failed = lib.attrNames (lib.filterAttrs (_: passed: !passed) checks);
in
assert lib.assertMsg (failed == [ ]) "the NixOS module failed: ${lib.concatStringsSep "; " failed}";
runCommand "concierge-nixos-module" { } ''
  # What the generated files say, which evaluation can't read.
  plain=${plain.services.concierge-server.configFile}
  custom=${custom.services.concierge-server.configFile}

  grep -qx 'listen = "127.0.0.1:8470"' $plain
  grep -qx 'database = "/var/lib/concierge-server/concierge.db"' $plain
  ! grep -q password_file $plain

  grep -qx 'listen = "\[::\]:9000"' $custom
  grep -qx 'allowed_domains = \["example.com"\]' $custom
  grep -qx 'password_file = "${credential}"' $custom

  # The admin wrapper switches to the service's user instead of running as
  # root, so the files it makes belong to the service.
  admin=${lib.head plain.environment.systemPackages}/bin/concierge-server
  grep -q 'runuser -u concierge-server --' $admin
  ! grep -q 'CONCIERGE_SERVER_CONFIG=${plain.services.concierge-server.configFile}' $admin
  grep -q 'umask 077' $admin

  touch $out
''
