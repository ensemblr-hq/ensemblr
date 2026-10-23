# A NixOS VM test of the Sync server's module. It runs the service as the
# module configures it, with Mailpit as the SMTP server so the code really
# travels over SMTP, signed in to with a user and a password that reach the
# server through `smtpPasswordFile` and systemd's LoadCredential. It signs two
# Machines in through the HTTP API (apps/concierge/crates/concierge-sync/src/wire.rs), then
# switches to a configuration with sign-ups closed, and runs the admin wrapper
# on the host.
#
# It builds the server and boots a VM, which needs KVM: `just server-test`
# builds it, `nix flake check --no-build` only evaluates it, and `just check`
# doesn't run it.
{
  testers,
  module,
}:

testers.runNixOSTest {
  name = "concierge-server";

  nodes.server =
    { lib, pkgs, ... }:
    {
      imports = [ module ];

      services.concierge-server = {
        enable = true;
        # Outside the Nix store, as the option requires; only root reads it.
        smtpPasswordFile = "/etc/concierge-smtp-password";
        settings = {
          address = "https://sync.example.com";
          accounts = {
            sign_ups = true;
            allowed_domains = [ "example.com" ];
          };
          mail = {
            transport = "smtp";
            smtp = {
              host = "127.0.0.1";
              port = 1025;
              security = "none";
              username = "concierge";
              from = "Concierge <concierge@example.com>";
            };
          };
        };
      };

      environment.etc."concierge-smtp-password" = {
        text = "hunter2-battery-staple\n";
        mode = "0400";
      };

      # Catches the mail; its API on port 8025 hands the test the code. It
      # takes mail only from a client that signs in, so a code that arrives
      # proves the server's credential reached it. Its auth file's password is
      # the one above, without the newline.
      services.mailpit.instances.default = {
        "smtp-auth-file" = "/etc/mailpit-auth";
        "smtp-auth-allow-insecure" = true;
      };
      environment.etc."mailpit-auth".text = "concierge:hunter2-battery-staple\n";

      # The same server with sign-ups closed, which the test switches to.
      specialisation.closed.configuration.services.concierge-server.settings.accounts.sign_ups =
        lib.mkForce false;

      environment.systemPackages = [ pkgs.curl ];
    };

  testScript = ''
    import json
    import re

    ADA = "ada@example.com"
    LAPTOP = "5b0a3a2e-3b7c-4a0e-9d5e-0f6b2a0c1d11"
    DESKTOP = "9c1f6d4e-7a52-4b8a-8a3e-2d4f6e8a0b22"

    def api(method, path, body=None, token=None):
        """Calls the server and returns the status and the decoded body."""
        command = f"curl -sS -X {method} -w '\\n%{{http_code}}' http://127.0.0.1:8470{path}"
        if body is not None:
            command += f" -H 'Content-Type: application/json' -d '{json.dumps(body)}'"
        if token is not None:
            command += f" -H 'Authorization: Bearer {token}'"
        text = server.succeed(command)
        payload, _, status = text.rpartition("\n")
        return int(status), (json.loads(payload) if payload.strip() else None)

    def mailed_code():
        """The six digits in the newest message Mailpit holds."""
        message = json.loads(server.succeed("curl -sS http://127.0.0.1:8025/api/v1/message/latest"))
        digits = re.findall(r"\b(\d{6})\b", message["Text"])
        assert digits, f"no code in the mail: {message['Text']!r}"
        return digits[0]

    def sign_in(machine, name):
        status, sent = api("POST", "/v1/codes", {"email": ADA})
        assert status == 200, (status, sent)
        status, signed_in = api(
            "POST",
            "/v1/sign-in",
            {"email": ADA, "code": mailed_code(), "machine": machine, "machine_name": name},
        )
        assert status == 200, (status, signed_in)
        return sent, signed_in

    start_all()
    server.wait_for_unit("mailpit-default.service")
    server.wait_for_unit("concierge-server.service")
    server.wait_for_open_port(1025)
    server.wait_for_open_port(8470)

    with subtest("the server says what it is"):
        status, info = api("GET", "/v1/server")
        assert status == 200 and info["api"] == 1, (status, info)

    with subtest("the SMTP server refuses mail from a client that doesn't sign in"):
        server.fail(
            "curl -sS --url smtp://127.0.0.1:1025 --mail-from a@example.com "
            "--mail-rcpt b@example.com -T /dev/null"
        )

    with subtest("the credential reaches the service"):
        config = server.succeed("systemctl cat concierge-server.service | grep -o '/nix/store/[^ ]*\\.toml'").strip()
        server.succeed(f"grep -qx 'password_file = \"/run/credentials/concierge-server.service/smtp-password\"' {config}")
        server.succeed("systemctl show -p User -p Group concierge-server.service | grep -c concierge-server | grep -qx 2")

    with subtest("an address outside the allowed domains is refused"):
        status, error = api("POST", "/v1/codes", {"email": "mallory@evil.test"})
        assert status == 403 and error["kind"] == "domain_not_allowed", (status, error)

    with subtest("a first Machine signs up with the code mailed over SMTP"):
        sent, signed_in = sign_in(LAPTOP, "laptop")
        assert sent["new_account"] is True, sent
        assert signed_in["account"]["email"] == ADA, signed_in
        laptop_token = signed_in["token"]
        status, state = api("GET", "/v1/account", token=laptop_token)
        assert status == 200, (status, state)
        assert [m["id"] for m in state["machines"]] == [LAPTOP], state

    with subtest("a wrong token is refused"):
        status, error = api("GET", "/v1/account", token="not-a-token")
        assert status == 401 and error["kind"] == "signed_out", (status, error)

    with subtest("a second Machine signs in to the same Account"):
        sent, signed_in = sign_in(DESKTOP, "desktop")
        assert sent["new_account"] is False, sent
        desktop_token = signed_in["token"]
        status, state = api("GET", "/v1/account", token=laptop_token)
        assert [m["id"] for m in state["machines"]] == [LAPTOP, DESKTOP], state

    with subtest("one Machine signs the other out"):
        status, signed_out = api("DELETE", f"/v1/machines/{DESKTOP}", token=laptop_token)
        assert status == 200 and signed_out == {"account_deleted": False}, (status, signed_out)
        status, error = api("GET", "/v1/account", token=desktop_token)
        assert status == 401, (status, error)
        status, state = api("GET", "/v1/account", token=laptop_token)
        assert [m["id"] for m in state["machines"]] == [LAPTOP], state

    with subtest("with sign-ups closed, a new address is refused and the Account still signs in"):
        server.succeed("/run/booted-system/specialisation/closed/bin/switch-to-configuration test")
        server.wait_for_unit("concierge-server.service")
        server.wait_for_open_port(8470)
        status, error = api("POST", "/v1/codes", {"email": "bob@example.com"})
        assert status == 403 and error["kind"] == "sign_ups_closed", (status, error)
        status, error = api("POST", "/v1/codes", {"email": "mallory@evil.test"})
        assert status == 403 and error["kind"] == "domain_not_allowed", (status, error)
        sent, signed_in = sign_in("0e7d2c4b-6f1a-4d3b-8c5e-1a2b3c4d5e66", "tablet")
        assert sent["new_account"] is False, sent
        status, state = api("GET", "/v1/account", token=signed_in["token"])
        assert status == 200 and len(state["machines"]) == 2, (status, state)

    with subtest("the admin wrapper lists and removes the Account"):
        listing = server.succeed("concierge-server accounts list")
        assert ADA in listing, listing
        server.succeed(f"concierge-server accounts remove {ADA}")
        assert ADA not in server.succeed("concierge-server accounts list")
        status, error = api("GET", "/v1/account", token=laptop_token)
        assert status == 401, (status, error)

    with subtest("the admin wrapper leaves no file the service can't write"):
        # With the service running it owns the -wal and -shm files, so stop it
        # first: the wrapper then makes them itself, and they must come out
        # owned by the service's user, not root.
        server.succeed("systemctl stop concierge-server.service")
        server.succeed("concierge-server accounts list")
        server.succeed("test -f /var/lib/concierge-server/concierge.db")
        server.succeed("test -z \"$(find /var/lib/concierge-server ! -user concierge-server)\"")
        server.succeed("systemctl start concierge-server.service")
        server.wait_for_open_port(8470)
        status, info = api("GET", "/v1/server")
        assert status == 200 and info["api"] == 1, (status, info)
        server.succeed("test -z \"$(find /var/lib/concierge-server ! -user concierge-server)\"")

    with subtest("the admin wrapper refuses anyone but root"):
        server.succeed("useradd -m nobody-admin")
        server.fail("su nobody-admin -c 'concierge-server accounts list'")
  '';
}
