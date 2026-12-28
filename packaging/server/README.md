# Running the Sync server

`concierge-server` is the Sync server from ADR 0065. Your Machines sign in to
an Account on it with an emailed code. It is one binary that keeps its data in
SQLite, with files in a `blobs` directory beside the database, and speaks plain
HTTP, so you put a reverse proxy with TLS in front of it. By default it listens on `127.0.0.1:8470` only.

**The server can't read the events it holds.** Each Machine encrypts what it
sends, and the keys stay on the Account's Machines (ADR 0098). The server
still sees email addresses, Machine names, which events belong to the same
Task, who shares a Task with whom, and how big and how frequent things are.
It can't recover an Account either: someone who loses every Machine and the
Recovery key loses what the Account held, and the operator can't bring it
back.

The files Tasks store, such as Scratch files and Claude Code transcripts, and
Published copies are encrypted on the Machine too. A Published copy's key is in
its address after `#`, which a browser never sends to the server, so anyone
with the full address can read the copy.

Only Concierge uses the server. Ensemblr left it (ADR 0189).

The config file is documented key by key in
`crates/ensemblr-server/config.example.toml`. The server reads it from
`--config`, else from `CONCIERGE_SERVER_CONFIG`, else from
`/etc/concierge-server/config.toml`. A key it doesn't know stops it with an
error that names the key.

It logs to stderr, which Docker and journald collect. `CONCIERGE_SERVER_LOG` sets
the level, such as `info` (the default) or `info,ensemblr_server=debug`.

## Docker

A tag named `server-v<version>` publishes
`ghcr.io/ensemblr-hq/concierge-server:<version>` for linux/amd64. `:latest`
follows the highest version that isn't a pre-release.
To build the image from a checkout instead, run `just server-image`, which
makes `concierge-server:dev`.

The image runs as an unprivileged user (uid 65532), keeps the database in the
volume `/var/lib/concierge-server`, and expects the config at
`/etc/concierge-server/config.toml`. Inside a container the server has to
listen on `0.0.0.0`, or a published port can't reach it, so your config must
say so.

`config.toml`:

```toml
listen = "0.0.0.0:8470"
address = "https://sync.example.com"
# The proxy's address, or the range of the Docker network it reaches the
# container from. See "Rate limits behind Docker" below.
trusted_proxies = ["172.16.0.0/12"]

[accounts]
sign_ups = true
allowed_domains = ["example.com"]

[mail]
transport = "smtp"

[mail.smtp]
host = "smtp.example.com"
security = "starttls"
username = "concierge@example.com"
password_file = "/run/secrets/smtp-password"
from = "Concierge <concierge@example.com>"
```

`compose.yaml`:

```yaml
services:
  concierge-server:
    image: ghcr.io/ensemblr-hq/concierge-server:latest
    restart: unless-stopped
    ports:
      - "127.0.0.1:8470:8470"
    volumes:
      - ./config.toml:/etc/concierge-server/config.toml:ro
      - concierge-server-data:/var/lib/concierge-server
    secrets:
      - smtp-password

secrets:
  smtp-password:
    file: ./smtp-password

volumes:
  concierge-server-data:
```

A named volume takes its ownership from the image, so the server can write to
it. With a bind mount instead, make the directory writable for uid 65532:
`chown 65532:65532 ./data`.

The secret file has to be readable by uid 65532, the user the server runs as
in the container. Compose mounts a file secret with the file's own owner and
mode, so a `smtp-password` that only root can read makes the server stop at
start-up. `chown 65532 ./smtp-password && chmod 0400 ./smtp-password` fixes it.

Instead of a secret file, you can set `CONCIERGE_SERVER_SMTP_PASSWORD` in the
container's environment. It overrides `password_file`.

### TLS with Caddy

The server doesn't do TLS. This `Caddyfile` on the Docker host terminates it:

```
sync.example.com {
    reverse_proxy 127.0.0.1:8470
}
```

Put the same address in `address` in the config. The emails with codes name
the server by it; without it they say "a Concierge Sync server", and the server
warns at start. Then enter `https://sync.example.com` as the **Sync server**
in Concierge's **Settings**, under **Account**.

**Rate limits behind Docker.** The server limits code requests and sign-ins per
email address and per client IP. It reads the client's IP from
`X-Forwarded-For` only when the TCP peer is in `trusted_proxies`, which is
`["127.0.0.0/8", "::1"]` unless you set it. It never reads `X-Real-IP`, so
the proxy has to set `X-Forwarded-For`; Caddy does by default.
A request that Docker forwards to a published port reaches the container from
the bridge's gateway address, not from loopback, so with the default every
client counts as one IP and shares one limit. List the proxy's address, or the
Docker network's range (`172.16.0.0/12` covers Docker's default pools), in
`trusted_proxies`, as the example config does. List only addresses nothing
else can reach the port from: a client that is in the list can pick any IP it
likes. Or run the container with `network_mode: host` and leave `listen` at
`127.0.0.1:8470`, where the default already works.

## NixOS

Add this flake as an input and import its module:

```nix
{
  inputs.concierge.url = "github:ensemblr-hq/ensemblr";

  outputs = { nixpkgs, concierge, ... }: {
    nixosConfigurations.sync = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        concierge.nixosModules.default
        {
          services.concierge-server = {
            enable = true;
            smtpPasswordFile = "/run/secrets/concierge-smtp-password";
            settings = {
              address = "https://sync.example.com";
              accounts = {
                sign_ups = true;
                allowed_domains = [ "example.com" ];
              };
              mail.smtp = {
                host = "smtp.example.com";
                security = "starttls";
                username = "concierge@example.com";
                from = "Concierge <concierge@example.com>";
              };
            };
          };

          services.caddy = {
            enable = true;
            virtualHosts."sync.example.com".extraConfig = ''
              reverse_proxy 127.0.0.1:8470
            '';
          };
          networking.firewall.allowedTCPPorts = [ 80 443 ];
        }
      ];
    };
  };
}
```

`settings` is the config file as Nix, so every key in
`config.example.toml` goes there. `listen` and `database` default to
`127.0.0.1:8470` and `/var/lib/concierge-server/concierge.db`.

| Option | What it does |
| --- | --- |
| `enable` | Runs the service. |
| `package` | The server package. It defaults to the flake's own. |
| `settings` | The server's config, as Nix. |
| `smtpPasswordFile` | A file outside the Nix store with the SMTP password. systemd hands it to the service with `LoadCredential`, and the module points `mail.smtp.password_file` at the copy. |
| `openFirewall` | Opens the TCP port of `settings.listen`. Leave it off when a proxy on the same host is the only way in. |

The service runs as the system user and group `concierge-server`, with
`/var/lib/concierge-server` as its state directory and systemd's sandboxing
options. The database is `/var/lib/concierge-server/concierge.db`, with the files in
`blobs/` beside it, and the module's user owns both.

The package alone is `concierge.packages.<system>.concierge-server`. It isn't
part of the app's packages.

## Admin commands

The commands run on the server's host and open the database directly. There is
no admin role in the app.

```
concierge-server accounts list
concierge-server accounts remove <email>
concierge-server machines list [--account <email>]
concierge-server machines remove <machine id>
concierge-server published list
concierge-server unpublish <id>
```

Run `concierge-server --help` for the exact arguments.

- Docker: `docker compose exec concierge-server concierge-server accounts list`.
  The config is at the default path inside the container, so no `--config`.
- NixOS: the module installs a `concierge-server` wrapper that reads the same
  settings as the service and runs the command as the `concierge-server` user,
  so the files SQLite makes next to the database belong to the service. The
  wrapper needs root to switch to that user: use
  `sudo concierge-server accounts list`. The commands refuse a database that
  doesn't exist, so the service has to have started once.
- A removed Machine finds out the next time the server pings it, which is
  within about half a minute while it is connected.
- `accounts remove` deletes the Account with its Machines, events, files and
  Published copies, and removes the Tasks it started from the Accounts that
  share them. `machines remove` on an Account's last Machine deletes the Account
  the same way. Neither can be undone.

## Checks

- `just server` runs the server from a checkout with a throwaway config in
  `target/server/`. It logs codes instead of mailing them.
- `just server-test` boots a NixOS VM with the module and Mailpit, which wants
  an SMTP login, signs one Machine up and a second
  one in, closes sign-ups and runs the admin
  commands. It needs KVM.
- `just flake-check` evaluates the module and its check without building.
