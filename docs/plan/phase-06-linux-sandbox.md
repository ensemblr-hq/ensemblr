# Phase 6: Access levels and the Linux sandbox

- Linear: [THE-242](https://linear.app/theswisscheese/issue/THE-242)
- Milestone: M1 Daemon core
- Depends on: [phase 5](phase-05-projects-folders-scratch.md)
- ADRs: 0001, 0004, 0006, 0016, 0017, 0018
- Crates: `concierge-sandbox` (Linux module), `concierge-daemon`

## Goal

Every Task runs at its Access level. Claude Code's permission rules enforce
it, and so does a bubblewrap sandbox around the whole `claude` process, so the
lower levels hold even when Claude Code's configuration is loosened.

## Work

- Layer one: generate Claude Code settings for each Access level and pass them
  with `--settings`. Sandboxed disallows Bash. Every level denies file tools
  outside its paths.
- Layer two: a bubblewrap profile for each level below Full access. Every
  profile can read tooling and config (`/nix/store`, `/usr`, `/etc`,
  `~/.claude`, `~/.config` and similar) and can write caches, Claude Code's
  own state, the Scratch and the Project directory. Folder access adds the
  Task's Folders. Home access adds the home directory except secrets. Below
  Home access, documents, desktop, downloads, `~/.ssh`, GnuPG and the keyrings
  stay out of reach.
- Network: give the sandbox its own empty network namespace and let it reach
  the outside only through a proxy the daemon owns. Folder access goes
  through an allowlist, Home access gets open network. Anthropic's
  `sandbox-runtime`, the code behind Claude Code's own sandbox, already does
  this with bubblewrap and a proxy bridge, so port its approach before writing
  our own.
- Unprivileged user namespaces are blocked on some systems (Ubuntu 24.04
  restricts them through AppArmor). Detect it, then fall back to Landlock or
  tell the user what to change. Decide which and record it in a new ADR.
- MCP servers and hooks run inside the same sandbox. Servers that need a path
  outside it get an explicit per-server exception in config. Never run an MCP
  server unsandboxed.
- `claude` still has to read its own login state. The sandbox exposes it to
  `claude` without the daemon ever reading it.
- Changing a Task's Access level stops its `claude`, starts it inside the new
  sandbox and resumes the same Claude Code session.
- An escape test suite for each level: read `~/.ssh`, write outside the
  Folders, reach a host off the allowlist, start a shell at Sandboxed, connect
  to the daemon socket. It runs in CI.

## Done when

- Every escape test fails at the levels that forbid it and succeeds at the
  levels that allow it.
- The user's own MCP servers and hooks start at every level, or show a
  per-server error that names the exception to add.
- Raising a Task from Folder access to Home access keeps the conversation.

## Decisions

- Unprivileged user namespaces are a requirement, with no Landlock fallback.
  The daemon looks for a `bwrap` that works when it starts. When none does,
  Tasks at Full access still run, and creating a Task below it, or lowering
  one to a level below it, is refused with a message that says what to change
  (ADR 0016).
- Sandboxed reaches only Anthropic's hosts. WebSearch works through the API.
  WebFetch can't reach other sites until the daemon offers a fetch of its
  own, outside the sandbox (ADR 0017).
- Folder access's default allowlist is package registries and GitHub, plus
  the hosts the user adds in `sandbox.json`. Below Home access only ports 80
  and 443 leave the sandbox (ADR 0017).
- No program in a sandbox can open a Unix socket: a seccomp filter on
  `claude` and everything it starts refuses them, so host agents and
  daemons stay out of reach (ADR 0017).
- What each level shows, and what stays read-only so nothing in a sandbox can
  change what runs outside it later: shell startup files, Claude Code's own
  settings, hooks and plugins, `~/.claude.json` (ADR 0018).
- The daemon reports the MCP servers that `init` lists as `failed` in one
  notice each time it starts `claude`, naming each server and the exception
  to add. A server that is still pending at `init`
  and fails later, and a hook that fails, get no notice yet.
