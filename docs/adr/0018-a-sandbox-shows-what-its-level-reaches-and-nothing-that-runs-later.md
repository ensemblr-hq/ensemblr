# A sandbox shows what its level reaches, and can't change what runs outside it later

Amended by ADR 0301: on Linux, a new file in a Folder or the Project directory lasts or fails with an error.

`concierge-sandbox` describes each level below Full access as rules on paths. A path is shown read-only, shown writable, shown under an overlay that takes the sandbox's writes and drops them, left out, or replaced by an empty directory of the sandbox's own, and the deepest rule above a path decides. bubblewrap builds the sandbox from a walk of the real file system, starting at `/`. A subtree one rule covers is bound in one piece. A directory whose contents are decided differently becomes an empty tmpfs, and each of its entries is bound, left out or walked in turn. Links are made again inside the sandbox, so replacing one there never changes the original. Claude Code's deny rules, layer one in ADR 0004, come from the same rules: file tools may read what the sandbox shows, less what an MCP server's exception adds, and may write the level's workspace.

A rule can also name a path that isn't there yet. It goes on the nearest existing directory plus the next name on the way, and leaves that name out. The directory is then built entry by entry, so whatever a sandbox makes at that name lands in its tmpfs and is gone when `claude` stops.

Every level below Full access:

- reads the system: `/usr`, `/etc`, `/opt`, the `/bin` and `/lib` directories, NixOS's links in `/run`, and of `/nix` only the store and `/nix/var/nix/profiles`. The rest of `/nix` holds the Nix daemon's socket. The user is usually a trusted Nix user, so a sandbox that reached the socket could have the daemon fetch URLs and run builds outside the sandbox and its proxy;
- reads the user's tools: the directories on the login shell's `PATH`, the one `claude` is in, and the usual homes of toolchains and version managers such as `~/.cargo`, `~/.nvm` and `~/.nix-profile`;
- reads caches such as `~/.cache`, `~/.npm`, Cargo's registry and Go's modules through an overlay with a tmpfs on top, at Home access too. Writes land in the tmpfs and are gone when `claude` stops. A cache the sandbox could write would let it change an extracted crate's `build.rs` or a downloaded package, and the user's next build would run it outside the sandbox. Older bubblewraps, Ubuntu 24.04's among them, and older kernels can't mount an overlay in a user namespace. The daemon tries one when it probes bubblewrap; where that fails, each cache is an empty tmpfs instead, so tools download again and nothing lasts. A missing cache gets a rule too, so a sandbox can't make one at Home access;
- writes Claude Code's state in `~/.claude`, as described below, and reads its configuration there. `~/.claude.json`, which lists the user's own MCP servers, is read-only;
- writes the Scratch and the Project directory, and gets an empty `/tmp` and `/run` of its own;
- doesn't see secrets: `~/.ssh`, GnuPG, the keyrings and `keychain`'s agent files, `pass`, cloud and Kubernetes credentials, token files such as `~/.netrc`, `~/.npmrc` and `gh`'s `hosts.yml`, the configuration of `sops`, `age`, `rclone`, the 1Password CLI and Infisical, the logins of other coding agents (Codex, Gemini), Electrum's wallets, the tokens of GitHub Copilot and of the CLIs that keep them in `~/.config/configstore`, direnv's list of allowed directories, and the profiles and session stores of browsers, mail, chat apps (Slack, Discord, Signal, Element, Telegram, Teams), Zoom, Notion, Obsidian, Keybase, KDE Connect and the VS Code family of editors;
- doesn't see the daemon's data directory, apart from its own Scratch and Project directory, or the directory of the daemon's socket.

Sandboxed and Folder access read `~/.config` and see nothing else of the home directory. Folder access adds the Task's Folders, writable. Home access shows the whole home directory, writable, except the secrets and what starts programs outside the sandbox, which stays read-only: shell startup files and frameworks such as `~/.bashrc.d`, `~/.config/zsh` and Oh My Zsh, Starship's and direnv's configuration, `~/.gitconfig`, autostart entries, user systemd units, `environment.d`, Plasma's startup scripts, the configuration of tiling window managers and Wayland compositors (Hyprland, Sway, i3, niri, labwc, Openbox, river), desktop entries and Concierge's own settings. A missing one of these gets a rule too, so a sandbox can't make `~/.config/systemd/user/x.service` where there was none.

The startup rules apply wherever the home directory is writable, not only at Home access. A Folder that is the home directory, or holds it, makes the home directory writable at Folder access too, and the startup files in it stay read-only there as well. A startup entry that is itself a Folder stays writable, since the user granted it.

## Unix sockets

A Unix socket in a tree the sandbox is shown would let it talk to whatever listens there, outside the sandbox. The sandbox's init installs a seccomp filter that refuses Unix sockets to `claude` and everything it starts (ADR 0017), so no level below Full access connects to one, whatever the mounts show. The daemon's socket and the Nix daemon's are left out of the mounts as well.

## Claude Code's state

`~/.claude` is writable, apart from these entries:

- Configuration is read-only: settings, hooks, plugins, skills, agents, commands, rules, output styles, `CLAUDE.md`, the status line, and the workflows, routines, scheduled tasks, jobs and daemon settings Claude Code runs on its own. `~/.claude/local`, where Claude Code may install itself, is read-only too.
- What records other sessions, or what Claude Code reads back in sessions outside the sandbox, is replaced by an empty directory of the sandbox's own: `file-history`, `backups` (old copies of `~/.claude.json`, with the MCP servers' environment), `todos`, `shell-snapshots` and `session-env` (sourced before Bash runs), `ide` (lock files with their tokens), `sessions`, `paste-cache` and `debug`. `history.jsonl`, the prompts of every session, is left out.
- `projects`, which holds every session's transcript, is empty too, apart from two things. The working directory's own entry is writable whole, with its transcripts and auto-memory. And when the Task resumes a session, that session's transcript and its subagents' directory are writable in the entries of the Scratch, the Project directory and the home directory, so a Task whose new Access level moved its working directory keeps its conversation. Claude Code names an entry after the absolute working directory, with each character other than an ASCII letter or digit replaced by `-`. The daemon makes the working directory's entry before it starts the sandbox, since a missing entry isn't shown.

Entries Concierge doesn't know, such as plugin and hook state, stay writable. So does the login state, `.credentials.json`, which comes in with the rest of the directory. The daemon passes its path to bubblewrap and never opens it (ADR 0001).

## The Project directory and Folders

The Project directory is the working directory of every Task in its Project, Full access included, and the daemon owns it. Before a sandbox starts, the daemon makes its `.claude`, `.codex`, `.pi` and `.mcp.json` where they're missing, and they are bound read-only over it, so a new file in it lasts. A link among them keeps the directory built entry by entry and sealed (ADR 0301).

Folders are the user's own directories, and a tmpfs over one would lose the new files Claude makes in it. Instead, a short list of entries at the top of each writable Folder, and of the Project directory, is bound read-only over the rest after every other mount: `.git/hooks`, `.git/config`, `.gitmodules`, `.mcp.json`, `.envrc`, `.vscode`, `.idea`, and Claude Code's project settings, commands, agents and hooks in `.claude`. In a worktree or a submodule, `.git` is a file whose `gitdir:` line says which repository's hooks run, so a `.git` file is bound read-only too. A `.git` directory stays writable, or Git couldn't work. Their directories stay as they were, and file tools are denied them.

A read-only bind isn't enough on its own: a sandbox could move `.git` aside, make a new `.git` and write its own `config` in it. So before the read-only binds, every directory from the nearest one the sandbox built itself down to each protected entry is bound over itself, writable. A mount point can't be renamed, so neither `.git` nor any directory above it can be moved, and what's in them stays as writable as it was.

## The Scratch

A Chat below Home access runs in its Scratch, and so do the Task's later sessions, so Claude Code's project settings there carry over. A `.claude/settings.local.json` with allow rules of its own would skip the Approval mode in every later session. Before it builds the sandbox, the daemon makes empty `.claude`, `.codex` and `.pi` directories and a `.mcp.json` with no servers in the Scratch, and all are bound read-only, as in a Folder. The rest of the Scratch stays writable in one piece.

## Considered options

- **A writable bind with what's out of reach hidden under a tmpfs.** It's simpler, but bubblewrap can't mount over a link. Where dotfiles are links, as home-manager makes them, a sandbox could replace `~/.bashrc` or `~/.claude/settings.json` with a file of its own, which then runs unsandboxed the next time the user opens a shell or starts Claude Code.
- **Letting `claude` write all of `~/.claude`.** Claude Code has to write its transcripts, its history and its credentials when it refreshes them. Its settings, hooks and plugins are configuration, and a sandbox that could write them could plant a hook that runs at Full access. Its shell snapshots and session environments are sourced by other sessions, and its transcripts, history and backups hold what those sessions saw.
- **A tmpfs over every Folder, as over the Project directory.** It would catch new configuration files too, but every new file at a Folder's top level would vanish, and Folder access exists to make files there.

## Consequences

- At Home access, a new file made directly in the home directory, or directly in a directory that also holds a protected entry, such as `~/.config` or `~/.local/share`, lands in the sandbox's tmpfs and is gone when `claude` stops. Edits to existing files, and new files anywhere else, are kept. Claude saves new files in the Scratch anyway (ADR 0014).
- From a sandbox, Claude Code can't update `~/.claude.json` or its own configuration, and a new file it makes at the top of `~/.claude` doesn't last. It works without them, and a plugin update waits for a `claude` at Full access or in the user's own terminal.
- A sandboxed session's file checkpoints, todos, prompt history and shell snapshots are its own and vanish when `claude` stops. Rewinding to a checkpoint from before a restart doesn't work below Full access.
- Folder protection covers only entries that exist when the sandbox starts, at a Folder's top level, with no link on the way. A Folder without a `.mcp.json` can gain one, and a protected entry that's a link stays writable. A repository nested deeper in a Folder isn't protected.
- bubblewrap's arguments name paths, and bubblewrap resolves them when it mounts, after the daemon has walked the tree. A link swapped in between the two, by a sandbox already running on the same Folder or by the user, can point a protected bind somewhere else. Binding from a file descriptor opened during the walk (`--ro-bind-fd`) would close the gap.
- A sandbox can't rename a directory that holds a protected entry, from the entry's own directory up to the nearest directory the sandbox built. That includes a Folder deeper in the home directory at Home access.
- Caches read the same as outside, but a sandbox's downloads don't last, so a Task that builds the same project twice fetches twice. Where bubblewrap can't mount an overlay, caches start empty in every sandbox.
- Tasks that share a working directory share its Claude Code transcripts: the Tasks of one Project, which share its Instructions and Memory by design, and Home access Chats, which share the home directory's with the user's own sessions there. A Task can read and change those transcripts. Claude Code refuses a session file made ahead of time, so the sandbox can't give a new session a file of its own.
- Entries of `~/.claude` that Concierge doesn't know stay writable, so a hook's or a plugin's state file can carry text from a sandbox into later sessions, outside it too.
- Home access can still write the Git hooks of repositories elsewhere in the home directory, and the configuration of other programs that run commands, such as an editor's tasks. The read-only list covers what starts with the session, not every place a program reads a command from.
- Git can't change a Folder's `.git/config` below Full access, so `git config` and `git remote add` fail there.
- A Folder the user attaches inside a protected or secret place is shown writable all the same: the user granted it.
- The rules list each directory they cross, so a Folder inside a large directory makes a long deny list. It goes to a file in the session directory rather than onto the command line.
