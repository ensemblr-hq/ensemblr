# Agent processes don't reach the daemon's socket

Amends ADR 0175 and ADR 0195.

The daemon's socket admits any process of the user's, and the client name a process sends at the handshake is only its own claim. Every request on it is open to whoever connects: `ExportSignIn` hands back an Infisical Machine Identity's client secret and the `gh` token, `WriteInfisical` records a project as approved, `AcceptWeakSecretStore` moves credentials to the weaker file store, `ensemblr session approve` answers an agent's own tool call, and `SetPermissionMode`, `SetSessionModes` and `AnswerConfirmation` lift Plan Mode, Approval required and AFK. Sessions aren't sandboxed, so an agent's shell can run the `ensemblr` CLI or a short script against the socket. `fleet.sock` copies bytes it doesn't read, so the same script can send `ExportSignIn` to another Machine's daemon, which sees only a Fleet peer. On macOS that skips the keychain prompt the daemon's own keychain access would raise for another program (ADR 0125, ADR 0191).

Agents never need the socket. Their control tools go over HTTP with a token per Session (ADR 0111), Claude Code's hooks and permission questions travel over its stdio, Codex's hook over a FIFO, and Pi's extension over HTTP.

## Decision

**The daemon marks what an agent starts, and both its sockets turn a marked process away.** The mark is the variable `ENSEMBLR_AGENT`, whose value is `<who>@<the issuing daemon's socket>`: `session:<id>`, `workspace:<id>` for an interactive Harness in a Workspace's shell, or `concierge`. The daemon sets it:

- on every Session's Harness, whether or not the control server is listening;
- on every terminal a control call starts, of every kind: a shell, the setup script, a run script;
- on the setup script of a Child worktree a Session cuts, with that Session's mark;
- on every job a control call queues.

Terminals and scripts the user starts from the app, and the setup scripts the daemon runs for a new Workspace or a Child worktree the user cut, carry none. The daemon already removes every inherited `ENSEMBLR_*` variable from the processes it starts, so a daemon an agent's CLI happened to start passes no mark on to the user's shells.

When a client connects to `daemon.sock`, the daemon reads the environment its program started with: `/proc/<pid>/environ` on Linux, `sysctl(KERN_PROCARGS2)` on macOS. A mark naming this daemon's socket gets the handshake reply `Rejected { reason: "agent_process" }` and nothing else, and the client says "agents reach Ensemblr through its control tools, not its socket". `fleet.sock` closes such a connection without an answer, and the daemon logs both. The read runs on a blocking thread in the connection's own task, so a client stuck in the kernel holds up only its own connection. The CLI adds, from its own `ENSEMBLR_AGENT`, whose mark it carries ("this process was started by Ensemblr Session <id>") and that a terminal outside it is clean. It names no way to shed the mark, since the agent it refused reads the same stderr. The name holds none of `TOKEN`, `KEY` and `SECRET`, which Codex leaves out of the shells it starts.

A mark another daemon issued is admitted. A development or test daemon (ADR 0218's scratch places) listens on its own socket, so `just ensemblr …`, `just ensemblr-app` and the daemon's tests keep working when an agent runs them.

`write_terminal` refuses a line that runs the `ensemblr` CLI, with nothing typed. A Root may type into any Dock shell, including one the user opened, which carries no mark. The match is the program's basename, behind the wrappers and inside `bash -c`, `sh -c` and `nix develop -c`, as ADR 0235's.

This is a guard against the model's habits, not a boundary, like ADR 0197 and ADR 0235. A same-user process on Linux can read the Secret Service directly, and `gh auth token` prints the `gh` token to anyone.

## Considered options

- **A confirmation in the app for sensitive requests from any client but a verified app.** The answer to a confirmation travels over the same socket, so it needs the daemon to verify the app's process: a path and tracer check on Linux, a code signature on macOS. That costs a new card in eleven languages and a click for every CLI use. It leaves every request outside its list open, and an AppImage mounts at a new path each launch. It is a real boundary only for a signed Mac build.
- **Refusing processes that descend from anything the daemon started.** A double fork reparents a process to launchd on macOS, and the user's Dock shells descend from the daemon too. An inherited variable survives both reparenting and `setsid`.
- **A list of sensitive requests instead of the whole connection.** The list would have to grow with every request, and agents have no use for the rest of the socket either.

## Consequences

- An agent's shell, a script it writes, a job it queues and a terminal it starts can't use the CLI or the socket, on this Machine or through the Fleet. The user's own CLI, from a terminal outside Ensemblr or a Dock shell they opened, works as before.
- What still gets through: a program started with the variable removed (`env -u ENSEMBLR_AGENT`, `env -i`); a shell an agent started that the daemon reopens after a restart, which comes back unmarked; a script that dials the socket typed into a shell the user opened; an interactive Harness the user runs in a Dock shell, whose own process carries no mark. Deleting the variable inside a running program doesn't help, since the kernel keeps the environment the program started with.
- A long-lived process an agent starts passes the mark to everything it starts later: a tmux server, an editor opened with `code .`, the app opened with `gtk-launch`. A terminal the user opens inside one is refused, and the CLI says whose mark it carries and how to get a clean shell. A program started through the service manager, `systemd-run --user` or `launchctl`, begins from a clean environment and so sheds the mark.
- A client whose environment can't be read is admitted, with a warning in the log, so a failure to read never locks the app out.
- An app an agent started is refused like any other client. It shows `failures-agent-process` from its catalogue, in all eleven languages, logs the refusal and quits instead of retrying. Quitting lets go of the single instance, so the user's next launch starts a fresh app rather than forwarding to the refused one.
