# Ensemblr runs agents without a sandbox in v1

> Amended by ADR 0198: a Claude Code Session writes its memory folder, `~/.claude/projects/<project>/memory/`, without asking in Workspace trusted and Approval required.

Concierge runs a Task below Full access inside bubblewrap and seccomp on Linux and Seatbelt on macOS (ADR 0004, 0016, 0055). Folder access and Home access reach no Unix socket, hide a list of secrets, keep a list of protected paths read-only, and send the network through the daemon's proxy (ADR 0017). Ensemblr 0.2 runs agents unsandboxed and enforces its permission modes in the app (Ensemblr 0.2 ADR 0016). `ensemblr-sandbox` is shared (ADR 0102), so the question is whether an Ensemblr Workspace should run inside it.

## Decision

**Ensemblr v1 runs agents without a sandbox.** In a development Workspace, the sandbox breaks a lot of everyday work:

- Nix: there's no nix-daemon socket, so `nix develop` and `nix build` fail on multi-user Nix. Every run script in this repository starts with `nix develop -c`.
- SSH: there's no SSH agent, `~/.ssh` is hidden, and the network only goes through an HTTP proxy, so pushing, fetching and signing over SSH fail.
- Docker and Podman have no socket. There's no D-Bus, Wayland or X socket, so no keyring and no headed browser.
- `gh` and private registries: `~/.config/gh/hosts.yml`, `.npmrc`, `.netrc`, `.git-credentials` and `.cargo/credentials` are hidden.
- Protected paths are read-only: `.git/hooks`, `.git/config`, `.gitmodules`, `.envrc`, `.vscode`, `.idea`, `.mcp.json`, `.claude/settings*.json`, `.claude/commands`, `agents` and `hooks`. Agents couldn't edit them even when that is the task, and `husky` or `lefthook` couldn't install their hooks.
- Caches are read-only on macOS and thrown away per session on Linux. On Linux, a dev server the agent starts can't be opened from the user's browser.
- Nested sandboxes, such as this repository's own escape tests, Claude Code's sandbox and Chromium's, fail or skip.

It also can't protect against the main risk in a code repository. Everything in a worktree is code the user runs later: tests, the run scripts in `.ensemblr/settings.toml`, `package.json` scripts, Makefiles. A sandboxed agent can still write code that runs unsandboxed the moment the user presses ⌘R. ADR 0018 keeps a few paths that run later out of reach; in a repository, the whole tree runs later.

**The permission modes are enforced by the daemon.** Every Workspace is Workspace trusted (the default), Approval required or Read only. The daemon answers each Harness's permission requests by the mode, as Concierge answers them by Approval mode (ADR 0084). Workspace trusted allows what stays inside the worktree and asks at the boundaries: writes outside it, merges, settings. Approval required asks for every write. Read only refuses writes and also runs Plan Mode's classifier on every tool call, so a model that leaves its plan mode is still held (Ensemblr 0.2 ADR 0016, 0044).

**A sandboxed Workspace comes later, as an opt-in.** It is for code the user doesn't trust, such as reviewing a pull request from a fork. It gets a new Access level between Folder access and Home access:

- the worktree and the repository's `.git` writable, except hooks and config;
- caches writable;
- the network open through the proxy;
- the control port forwarded in (ADR 0054);
- the Workspace's port range forwarded out.

The four control tools that start processes, `start_terminal`, `write_terminal`, `run_queued` and `launch_harness`, start them inside the same sandbox, or they would be a way out.

**Concierge's sandbox and Access levels don't change.**

## Considered options

- **Sandbox every Workspace, as Concierge does.** That breaks the work listed above and protects little.
- **Sandbox by default with exceptions for sockets and secrets.** Once Nix, SSH, Docker and `gh` are let through, what remains blocks almost nothing an agent couldn't do through them.
- **No permission modes at all.** Approval required and Read only are what make an agent safe to point at an unfamiliar task, and AFK depends on them (Ensemblr 0.2 ADR 0060).

## Consequences

- The control server is reachable on loopback without forwarding in v1, and Plan Mode's classifier can always be asked.
- Every agent can reach everything the user can. The permission modes and the always-ask actions are the protection, and the UI has to say so plainly.
- The opt-in sandboxed Workspace needs its own phase, with escape tests like ADR 0016's.
