# A sandbox reaches the network only through a proxy the daemon owns

Every sandbox below Full access gets an empty network namespace, with loopback and nothing else. The daemon runs an HTTP proxy for each sandboxed `claude`, on a Unix socket in a private session directory next to its own socket, and bubblewrap shows that directory read-only at `/run/concierge/session`. The first program in the sandbox is `concierge-sandbox-init`. It listens on `127.0.0.1:3128` inside the namespace, passes each connection on to the proxy's socket, and then runs `claude`. `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY`, in upper and lower case, point at that port, and `NODE_USE_ENV_PROXY=1` makes Node's own `fetch` use them too. This is the approach of Anthropic's `sandbox-runtime`, which bridges with socat. Our bridge is a small Rust binary, so there's nothing extra to install, and it listens before `claude` starts.

The proxy answers `CONNECT` for HTTPS and absolute-form requests for plain HTTP. It decides by host name:

- Sandboxed reaches the hosts Claude Code itself needs: `anthropic.com`, `claude.ai`, `claude.com` and their subdomains.
- Folder access adds package registries and GitHub (npm, PyPI, crates.io, Go's module proxy, RubyGems, Maven Central, JSR, `github.com` and `*.githubusercontent.com`), and the hosts the user lists under `network.allow` in `sandbox.json`.
- Home access reaches any host.

An MCP server's exception in `sandbox.json` can add hosts at every level below Full access. On an allowlist, a name that resolves only to the machine's own addresses (loopback, link-local or unspecified) is refused unless the user listed `localhost` or the address itself, so a wildcard entry can't be pointed at a service on the user's machine. A refused host gets a 403 whose body names the host, the Task's Access level and the setting to change.

Each proxy serves at most 256 connections at once, so a sandbox can't run the daemon out of file descriptors. A connection beyond that gets a 503 and is closed.

## How Sandboxed limits the web to search and fetch

WebSearch runs on Anthropic's servers, so it works at Sandboxed through the API. WebFetch runs inside `claude`, and at the network the proxy can't tell its requests from those of an MCP server or a hook. Opening the web to Sandboxed would open it to all of them, and a fetch alone can carry data out in its URL. So at Sandboxed the proxy allows only Anthropic's hosts, and WebFetch can't reach other sites. Giving Sandboxed its fetch back needs a fetch the daemon makes itself, outside the sandbox, offered to Claude as a tool. That is follow-up work.

## Considered options

- **Telling WebFetch apart by process.** The bridge could look up which process opened each connection and give `claude` a wider rule than its children. But `claude` and everything it starts run as the same user in the same sandbox, and a child that can trace its parent or write its memory would get the wider rule too.
- **Home access on the host's network.** It's open anyway, but sharing the host's namespace would expose abstract Unix sockets, where the X server and the D-Bus session bus listen, and the session bus can start programs outside any sandbox. Home access gets the same empty namespace, with a proxy that allows every host.
- **socat for the bridge**, as `sandbox-runtime` does. It's one more program every user needs, and starting it in the background beside `claude` races `claude`'s first connection.

## Consequences

- Only HTTP and HTTPS leave a sandbox. Git over SSH, other TCP protocols and UDP don't, there's no DNS inside, and a program that ignores the proxy variables reaches nothing. There's no SOCKS proxy yet.
- The proxy connects directly. A user whose network needs an upstream proxy, set as `HTTPS_PROXY` in their shell, runs Tasks at Full access until the proxy can chain to it.
- Home access reaches HTTP services on the user's own machine through the proxy, as an open network implies.
- The proxy decides by the name in `CONNECT` and never sees inside the TLS tunnel. A client can name an allowed host there and then ask for another site behind the same CDN in the TLS handshake or the `Host` header, if the CDN serves both from one front (domain fronting). An allowlist that includes a shared CDN, such as `*.githubusercontent.com`, limits where a sandbox connects, not which sites behind that CDN it talks to.
- Nix's daemon is another way out: it fetches URLs and runs builds for whoever reaches its socket. ADR 0018 keeps the socket out of every sandbox.
- Claude Code's telemetry to Datadog is refused below Home access. Claude Code carries on without it.
- A remote MCP server, such as an `http` server at `mcp.linear.app`, needs its host in an exception below Home access. The notice that names a server that didn't start says where to add it.
- Every variable of the login shell's environment (ADR 0013) still reaches `claude` in the sandbox, API keys and tokens included. The sandbox sets the proxy variables over the user's own, unsets those that point at things it can't reach (the session bus, the display, the SSH and GPG agents, `XDG_RUNTIME_DIR`), and turns off Claude Code's self-update.
