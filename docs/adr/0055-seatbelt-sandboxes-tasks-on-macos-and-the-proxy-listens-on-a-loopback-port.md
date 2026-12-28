# Seatbelt sandboxes Tasks on macOS, and the proxy listens on a loopback port

Amended by ADR 0296: only a Claude Code Task's sandbox opens the login keychain. The text below is kept as the record of the earlier decision.

ADR 0004 picked Seatbelt (`sandbox-exec`) for macOS. The Linux sandbox that ADR 0016, 0017, 0018 and 0054 describe leans on namespaces: bubblewrap builds a file system out of mounts, shows a directory empty or under a layer of its own, gives the sandbox an empty network that `concierge-sandbox-init` bridges to the proxy, and pins every directory above a protected entry by making it a mount point. Seatbelt has none of that. It is a policy: for each operation on a path, a socket or a system service, a rule allows or denies it. The process sees the machine's real file system and network, minus what the rules deny. Phase 13 (THE-248) has to get the same guarantees out of rules.

## Decision

**`sandbox-exec` runs `claude` under a profile built from the same `Reach` as on Linux.** The profile starts with `(deny default)` and allows what the level reaches. Seatbelt decides a path by the last rule that matches it, and `Reach`'s rules go out in path order, a directory's before those under it, so the deepest rule decides on both platforms. A path shown read-only gets an allow for reading and a deny for writing, a writable one an allow for both, and one left out a deny. The daemon passes the profile with `-p` and runs only `/usr/bin/sandbox-exec`, never one from the `PATH`. The probe runs `/usr/bin/true` under a profile that denies everything but the system; it fails when the daemon itself runs inside a sandbox, since Seatbelt can't nest.

**What Linux shows empty is out of reach.** Seatbelt can't make a directory of the sandbox's own, so `/tmp`, `/private/var/tmp`, `/private/var/folders`, the entries of `~/.claude` that record other sessions (shell snapshots, session environments, todos, plans, file history, debug logs and the rest of `CLAUDE_FRESH`), and every entry of `~/.claude/projects` but the Task's own are denied outright. Each sandbox gets a `tmp` directory in its session directory instead, as `TMPDIR` and as `CLAUDE_CODE_TMPDIR`. Without the second, Claude Code writes to `/tmp/claude-<uid>`, which every session on the machine shares. The directory goes when the sandbox does.

**Caches are read-only.** There is no layer to take a sandbox's writes, so `~/.cache`, `~/Library/Caches` and the rest of `CACHES` can be read but not written. `Sandbox::overlays` is false.

**No directory above a path a rule decides can be moved or replaced.** For every rule's path, and every protected entry, each directory above it gets `(deny file-write-unlink file-write-create (literal ...))`. A sandbox can't rename `~/.config` to read a secret under another name, or move a Folder's `.git` aside and plant a `config` in a new one. This takes the place of bubblewrap's pinned mount points.

**Directories above what's shown can be looked up, not listed.** They get `file-read-metadata` on the directory itself, so path lookups and `realpath` work, while `ls ~` at Sandboxed is refused.

**The proxy listens on a port of `127.0.0.1` for each sandbox, and the sandbox can connect to nothing else.** `Proxy::start_on_loopback` lets the system pick the port. The profile allows outbound connections to `localhost:<proxy port>` and to each port an MCP server's exception forwards (ADR 0054), and no others. The variables that point at the proxy carry its port. macOS runs no init: there is no namespace to bridge into, and the exceptions' ports are the machine's own. A sandbox may listen on `127.0.0.1` and accept connections there, so the user's browser reaches a development server it starts.

**No Unix socket is reachable.** The profile allows no `AF_UNIX` socket and no connection to a socket path, which keeps the daemon's socket, the Nix daemon's, SSH agents and editors out, as the seccomp filter does on Linux. A connected socket pair still works.

**The login keychain is reachable at every level below Full access.** Claude Code on macOS keeps its login in the keychain and reads it with the `security` command, which needs the keychain's services and the login keychain's file. The profile allows `com.apple.SecurityServer` and `com.apple.securityd.xpc`, reading and writing `~/Library/Keychains/login.keychain-db` and the copies `security` writes beside it, and reading the lock files there. The rest of `~/Library/Keychains` is a secret like any other. Writing is needed because Claude Code saves a refreshed login.

**System services follow `sandbox-runtime`'s macOS profile, less what reaches other apps.** Logging, user and group lookups, fonts and the temporary-directory helper are allowed. Launch Services, distributed notifications and the power management client that can put the machine to sleep are not. The trust service `com.apple.trustd.agent`, which Go and Swift ask about certificates, is allowed only where the level's network is open: it fetches what a certificate points at, which would get around an allowlist. Processes see and signal only their own sandbox's processes.

**macOS adds its own entries to the lists.** Secrets: the keychains, the browsers', mail and chat apps', password managers' and editors' data under `~/Library`, and the Claude app's. Startup: `~/Library/LaunchAgents`, `~/Library/Preferences`, services and scripts, and the hotkey, menu bar and window manager tools that run commands from their configuration. Caches: `~/Library/Caches`. Tools: `~/Library/Python`. The Linux lists stay as they are.

## Considered options

- **The init and its bridge, as on Linux.** Without a network namespace every sandbox's `127.0.0.1:3128` is the same port, so two Tasks would collide, and the init would need Unix sockets the profile otherwise denies.
- **A home directory or `CLAUDE_CONFIG_DIR` of the sandbox's own, to recreate the empty directories.** Setting `CLAUDE_CONFIG_DIR` changes the keychain item Claude Code looks for, so it would find no login. A home directory of its own breaks Home access, whose writes must land in the real one, and every tool that expects the user's.
- **Letting the sandbox connect to every port on `127.0.0.1`, so it reaches the servers it starts.** That also reaches every service on the machine's loopback, the daemon's webhook port among them.
- **The login keychain read-only.** Claude Code couldn't save a refreshed login. If the server rotates refresh tokens, the next refresh with the old one fails and every session on the machine is signed out.
- **The keychain out of reach.** No Task below Full access could sign in.
- **`sandbox-runtime`'s own default of reading everywhere.** It doesn't match Linux: Sandboxed would read the whole home directory.

## Consequences

- Claude Code below Full access can't write the session state Linux gives it fresh. The likely effects are a Bash tool without the user's shell snapshot, plan mode unable to save a plan, and no file checkpoints. None of this was checked against a live login: the Mac used for phase 13 had an expired one.
- A server a sandbox starts answers other apps but not the sandbox: `curl localhost:3000` from inside fails.
- What the keychain's access rules let the `security` command read without asking, a sandbox can read, such as a CLI token another tool saved with `security`. Other items make macOS ask the user. On Linux the sandbox reads and writes Claude Code's own credentials file and nothing else's.
- Processes a sandbox starts can outlive `claude`: there is no process namespace to end with it. They keep the profile, and lose the network when the proxy stops.
- POSIX shared memory and semaphores are shared with the user's other processes.
- `sandbox-exec` is deprecated in its manual page, but Claude Code's own sandbox and `sandbox-runtime` run on it, and macOS 27 still ships it.
- The escape suite runs on macOS. The tests of the init's filter and of pid 1 are Linux's alone. Two tests are macOS's alone: the login keychain is reachable and no other keychain is, and a missing startup file can't be made under another case, which a Mac's file system treats as the same name.
