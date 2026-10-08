# A sandbox reaches the network only through a proxy the daemon owns

Every sandbox below Full access gets an empty network namespace, with loopback and nothing else. The daemon runs an HTTP proxy for each sandboxed `claude`, on a Unix socket in a private session directory next to its own socket, and bubblewrap shows that directory read-only at `/run/concierge/session`. The first program in the sandbox is `concierge-sandbox-init`. It listens on `127.0.0.1:3128` inside the namespace, passes each connection on to the proxy's socket, and runs `claude` in a second process that can't open Unix sockets (see below). `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY`, in upper and lower case, point at that port, and `NODE_USE_ENV_PROXY=1` makes Node's own `fetch` use them too. This is the approach of Anthropic's `sandbox-runtime`, which bridges with socat. Our bridge is a small Rust binary, so there's nothing extra to install, and it listens before `claude` starts.

The proxy answers `CONNECT` for HTTPS and absolute-form requests for plain HTTP. It decides by host name and port:

- Sandboxed reaches the hosts Claude Code itself needs: `anthropic.com`, `claude.ai`, `claude.com` and their subdomains.
- Folder access adds package registries and GitHub (npm, PyPI, crates.io, Go's module proxy, RubyGems, Maven Central, JSR, `github.com` and `*.githubusercontent.com`), and the hosts the user lists under `network.allow` in `sandbox.json`.
- Home access reaches any host on any port.

Below Home access only ports 80 and 443 leave the sandbox, whatever the host. An allowlist names hosts for the web, and a host the web reaches on 443 may also run SSH, SMTP or a database on another port.

An MCP server's exception in `sandbox.json` can add hosts at every level below Full access. On an allowlist, a name that resolves only to the machine's own addresses (loopback, link-local or unspecified) is refused unless the user listed `localhost` or the address itself, so a wildcard entry can't be pointed at a service on the user's machine. A refused host gets a 403 whose body names the host, the Task's Access level and the setting to change. A refused port gets a 403 that names the port.

## No program in a sandbox opens a Unix socket

The trees a sandbox shows hold the Unix sockets of programs that run outside it. On one developer's machine, `~/.cache` held the socket of Biome's daemon, and at Home access the home directory showed the 1Password SSH agent, Codex's IPC socket, Zed's socket and the agents under `~/.keychain`. A program that connects to an SSH agent can sign in to the user's servers, and at Home access the proxy carries SSH to any port. Finding these sockets and hiding them doesn't work: `~/.config` alone can hold hundreds of thousands of entries, and a program can create a socket after the sandbox starts.

So, as in Anthropic's `sandbox-runtime`, a seccomp filter makes `socket(AF_UNIX, ...)` fail with `EPERM` for `claude` and everything it starts, MCP servers and hooks included. The filter also refuses `io_uring`, which can create a socket without calling `socket`. `socketpair` stays allowed for stream and seqpacket pairs: Node and libuv use stream pairs for a child's stdio, and those connect only their own two ends. A datagram pair is refused, with the `SOCK_CLOEXEC` and `SOCK_NONBLOCK` flags masked off before the check, because either end of one can `sendto` any named datagram socket it can see. The filter checks the architecture of each call, so a 32-bit program is killed on its first system call.

The bridge itself needs a Unix socket to reach the proxy, so `concierge-sandbox-init` runs as two processes. The first binds the port, makes itself non-dumpable so that nothing in the sandbox can trace it and use its access, and starts itself again. That second process installs the filter and then executes `claude`, which keeps the filter and passes it to every process it starts. The first waits for `claude` and exits with its code. It runs as pid 1 of the sandbox (`bwrap --as-pid-1`) and is non-dumpable, so there's no unfiltered process in the sandbox that anything could trace, and it reaps the processes `claude` leaves behind. `concierge-sandbox-init --check` installs the filter and then tries to open a Unix socket, so the daemon's probe fails clearly on a system where seccomp doesn't work.

Each proxy serves at most 256 connections at once, so a sandbox can't run the daemon out of file descriptors. A connection beyond that gets a 503 and is closed.

## How Sandboxed limits the web to search and fetch

WebSearch runs on Anthropic's servers, so it works at Sandboxed through the API. WebFetch runs inside `claude`, and at the network the proxy can't tell its requests from those of an MCP server or a hook. Opening the web to Sandboxed would open it to all of them, and a fetch alone can carry data out in its URL. So at Sandboxed the proxy allows only Anthropic's hosts, and WebFetch can't reach other sites. Giving Sandboxed its fetch back needs a fetch the daemon makes itself, outside the sandbox, offered to Claude as a tool. That is follow-up work.

## Considered options

- **Telling WebFetch apart by process.** The bridge could look up which process opened each connection and give `claude` a wider rule than its children. But `claude` and everything it starts run as the same user in the same sandbox, and a child that can trace its parent or write its memory would get the wider rule too.
- **Home access on the host's network.** It's open anyway, but sharing the host's namespace would expose abstract Unix sockets, where the X server and the D-Bus session bus listen, and the session bus can start programs outside any sandbox. Home access gets the same empty namespace, with a proxy that allows every host.
- **socat for the bridge**, as `sandbox-runtime` does. It's one more program every user needs, and starting it in the background beside `claude` races `claude`'s first connection.
- **Hiding Unix sockets from the sandbox's view.** A scan of every shown tree is too slow at Home access, and it can't see a socket created later.
- **The filter in the bridge's own process**, with the bridge on threads beside `claude` as before. The filter applies to a whole process from the moment it's installed, so the bridge couldn't reach the proxy either.

## Consequences

- Only HTTP and HTTPS leave a sandbox, and below Home access only on ports 80 and 443. Git over SSH, other TCP protocols and UDP don't, there's no DNS inside, and a program that ignores the proxy variables reaches nothing. There's no SOCKS proxy yet.
- A service on another port, such as a registry on 8443 or a development server the user allowlisted as `localhost`, needs Home access.
- MCP servers and tools that talk to a local daemon over a Unix socket don't work below Full access. Docker is the common one (`/var/run/docker.sock`), along with SSH and GPG agents, editor daemons and anything on the session bus. Such a server needs a Task at Full access.
- 32-bit programs don't run in a sandbox.
- The proxy connects directly. A user whose network needs an upstream proxy, set as `HTTPS_PROXY` in their shell, runs Tasks at Full access until the proxy can chain to it.
- Home access reaches HTTP services on the user's own machine through the proxy, as an open network implies.
- The proxy decides by the name in `CONNECT` and never sees inside the TLS tunnel. A client can name an allowed host there and then ask for another site behind the same CDN in the TLS handshake or the `Host` header, if the CDN serves both from one front (domain fronting). An allowlist that includes a shared CDN, such as `*.githubusercontent.com`, limits where a sandbox connects, not which sites behind that CDN it talks to.
- Nix's daemon is another way out: it fetches URLs and runs builds for whoever reaches its socket. ADR 0018 keeps the socket out of every sandbox.
- Claude Code's telemetry to Datadog is refused below Home access. Claude Code carries on without it.
- A remote MCP server, such as an `http` server at `mcp.linear.app`, needs its host in an exception below Home access. The notice that names a server that didn't start says where to add it.
- Every variable of the login shell's environment (ADR 0013) still reaches `claude` in the sandbox, API keys and tokens included. The sandbox sets the proxy variables over the user's own, unsets those that point at things it can't reach (the session bus, the display, the SSH and GPG agents, `XDG_RUNTIME_DIR`), and turns off Claude Code's self-update.
