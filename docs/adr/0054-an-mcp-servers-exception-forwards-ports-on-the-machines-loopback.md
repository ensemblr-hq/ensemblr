# An MCP server's exception forwards ports on the machine's loopback

Mailspring runs an MCP server inside the app, at `http://127.0.0.1:2587/mcp`, and Claude Code knows it as `plugin:hm:mailspring`. A Run of the AA Triage Automation at Home access reported that the server didn't start, while the same server worked at Full access (THE-273). ADR 0017 gives every sandbox an empty network namespace, and `concierge-sandbox-init` bridged only `127.0.0.1:3128`, the proxy's port. `NO_PROXY` lists `localhost`, `127.0.0.1` and `::1`, so `claude` dialled `127.0.0.1:2587` itself, on the sandbox's own loopback, where nothing listens. Home access's open policy would have let the request through the proxy, but it never got there. Any HTTP MCP server an app runs on the machine's loopback fails the same way, and so does a hook or tool that talks to a local service.

## Decision

**An exception lists the ports it needs under `ports`.** `{"mcpServers": {"plugin:hm:mailspring": {"ports": [2587]}}}` in `sandbox.json` forwards port 2587. The key sits next to the `read`, `write` and `hosts` an exception already has. `Config` refuses port 0 and port 3128, which is the proxy's own, with an error that names the file, the server and `ports`. A negative number, one above 65535, or anything that isn't a number makes the file invalid, as a bad host does.

**`Reach::ports` holds the forwarded ports, the same at every level below Full access.** They are every exception's ports, each once, in order. A server that needs its port at Folder access needs it at Home access too, because Home access's open policy can't help a request that never reaches the proxy.

**The init listens on each forwarded port and tunnels it through the proxy.** Its ports argument is the proxy's port followed by the forwarded ones, separated by commas: `3128,2587`. Before it starts the program, it listens on `127.0.0.1:<port>` in the sandbox for each one. For each connection it opens the proxy's socket, sends `CONNECT 127.0.0.1:<port>` and waits up to 45 seconds for the answer, which the proxy gives within 30. On a 200 it copies both ways, starting with whatever the server sent along with the answer. Any other answer closes the connection and puts the status line on the Task's stderr. A forwarded port the init can't listen on gets a warning on stderr and the program starts anyway; only the proxy's own port is worth failing for.

**The proxy lets a tunnel to a forwarded port on `127.0.0.1` through at every level.** `Proxy::start` takes the forwarded ports beside the policy, and a request for one of them on `127.0.0.1` passes whatever the policy says. The same port asked for as `localhost` or `::1`, and every other loopback port, goes through the policy as before, so below Home access they stay refused.

**`NO_PROXY` keeps loopback.** A server the sandbox starts listens on the sandbox's own `127.0.0.1`, and `curl localhost:3000` still reaches it there. Only the forwarded ports lead to the machine.

**The notice says how.** When MCP servers don't start, the notice gives an example with `ports` for a server at `http://127.0.0.1:<port>`, after the one with `read`, `write` and `hosts`, at every level below Full access.

## Considered options

- **Taking loopback out of `NO_PROXY`.** Mailspring would work at Home access with nothing to configure. But every loopback connection would then go to the machine, so a development server the sandbox starts would stop answering on `localhost`, and Folder access would still refuse port 2587.
- **Forwarding every port, or every port something on the machine listens on.** It needs nothing in `sandbox.json`. But a port the init holds is one a server inside the sandbox can't use, and the set of listening ports changes while a Task runs.
- **`CONNECT localhost:<port>`, so a server that listens only on `::1` works too.** `localhost` already means something at Folder access, where the user can allowlist it for ports 80 and 443. Asking for `127.0.0.1` keeps the forwarding rule to one address the proxy never has to resolve.
- **Forwarded ports inside `NetworkPolicy`.** The policy is either `Open` or an allowlist. Giving both cases ports would change every place that builds or matches one, for a rule that only the proxy and the init use.
- **A `--forward <port>` flag for the init.** It reads better in `ps`. A list in the port argument keeps the command line's three fixed arguments, and the old form with one port still works.

## Consequences

- Mailspring below Full access needs `{"mcpServers": {"plugin:hm:mailspring": {"ports": [2587]}}}` written by hand. Settings' Network section and `concierge network` don't show or edit `ports` yet; editing hosts there keeps the key.
- A forwarded port widens the sandbox of every Task below Full access, Sandboxed included, as an exception's hosts do. Anything in the sandbox can talk to the app behind the port, not only the MCP server that needed it.
- A server inside the sandbox can't listen on a forwarded port, because the init holds it.
- The init listens on `127.0.0.1` only. A client in the sandbox that dials `[::1]:<port>` isn't forwarded, and neither is a server on the machine that listens only on `::1`.
- ADR 0017 sends a service on the machine's loopback to Home access. A forwarded port reaches it from every level, and it's the only way a client that follows `NO_PROXY` gets there at all.
