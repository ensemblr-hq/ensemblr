# A sandbox shows what its level reaches, and can't change what runs outside it later

`concierge-sandbox` describes each level below Full access as rules on paths. A path is shown read-only, shown writable, left out, or replaced by an empty directory of the sandbox's own, and the deepest rule above a path decides. bubblewrap builds the sandbox from a walk of the real file system, starting at `/`. A subtree one rule covers is bound in one piece. A directory whose contents are decided differently becomes an empty tmpfs, and each of its entries is bound, left out or walked in turn. Links are made again inside the sandbox, so replacing one there never changes the original. Claude Code's deny rules, layer one in ADR 0004, come from the same rules: file tools may read what the sandbox shows, less what an MCP server's exception adds, and may write the level's workspace.

Every level below Full access:

- reads the system: `/usr`, `/etc`, `/nix`, `/opt`, the `/bin` and `/lib` directories, and NixOS's links in `/run`;
- reads the user's tools: the directories on the login shell's `PATH`, the one `claude` is in, and the usual homes of toolchains and version managers such as `~/.cargo`, `~/.nvm` and `~/.nix-profile`;
- writes caches such as `~/.cache`, `~/.npm` and Cargo's registry;
- writes Claude Code's state in `~/.claude` and reads its configuration there: settings, hooks, plugins, skills, agents, commands, rules and `CLAUDE.md`. `~/.claude.json`, which lists the user's own MCP servers, is read-only;
- writes the Scratch and the Project directory, and gets an empty `/tmp` and `/run` of its own;
- doesn't see secrets: `~/.ssh`, GnuPG, the keyrings, `pass`, cloud and Kubernetes credentials, token files such as `~/.netrc`, `~/.npmrc` and `gh`'s `hosts.yml`, and browser and mail profiles;
- doesn't see the daemon's data directory, apart from its own Scratch and Project directory, or the directory of the daemon's socket.

Sandboxed and Folder access read `~/.config` and see nothing else of the home directory. Folder access adds the Task's Folders, writable. Home access shows the whole home directory, writable, except the secrets and what starts programs outside the sandbox, which stays read-only: shell startup files, `~/.gitconfig`, autostart entries, user systemd units, `environment.d`, desktop entries and Concierge's own settings.

Claude Code's login state in `~/.claude` comes in with the rest of that directory. The daemon passes its path to bubblewrap and never opens it (ADR 0001).

## Considered options

- **A writable bind with what's out of reach hidden under a tmpfs.** It's simpler, but bubblewrap can't mount over a link. Where dotfiles are links, as home-manager makes them, a sandbox could replace `~/.bashrc` or `~/.claude/settings.json` with a file of its own, which then runs unsandboxed the next time the user opens a shell or starts Claude Code.
- **Letting `claude` write all of `~/.claude`.** Claude Code has to write its transcripts, its history and its credentials when it refreshes them. Its settings, hooks and plugins are configuration, and a sandbox that could write them could plant a hook that runs at Full access.

## Consequences

- At Home access, a new file made directly in the home directory, or directly in a directory that also holds a protected entry, such as `~/.config` or `~/.local/share`, lands in the sandbox's tmpfs and is gone when `claude` stops. Edits to existing files, and new files anywhere else, are kept. Claude saves new files in the Scratch anyway (ADR 0014).
- From a sandbox, Claude Code can't update `~/.claude.json` or its own configuration, and a new file it makes at the top of `~/.claude` doesn't last. It works without them, and a plugin update waits for a `claude` at Full access or in the user's own terminal.
- Home access can still write the configuration of other programs that run commands, such as an editor's tasks or a window manager's startup lines. The read-only list covers what starts with the session, not every place a program reads a command from.
- A Folder the user attaches inside a protected or secret place is shown writable all the same: the user granted it.
- The rules list each directory they cross, so a Folder inside a large directory makes a long deny list. It goes to a file in the session directory rather than onto the command line.
