# Access levels are enforced by an OS sandbox around the whole `claude` process

Every Task has one of four Access levels: Sandboxed, Folder access, Home access or Full access. The daemon enforces it in two layers. Claude Code's own permission rules and settings are generated from the level (for example, Sandboxed disallows the Bash tool entirely). For every level except Full access, the daemon also starts `claude` inside an OS sandbox it manages, scoped to the paths that level allows: bubblewrap or Landlock on Linux, Seatbelt (`sandbox-exec`) on macOS.

We don't rely on Claude Code's built-in sandbox alone because it only wraps the Bash tool. Read, Write, Edit, MCP servers and anything else the CLI does are limited only by its permission rules, and those are configuration that a user setting, a plugin or a CLI change can loosen. Wrapping the whole process means the lower levels hold even when that configuration is wrong. The cost is maintaining sandbox profiles on two platforms and fixing what breaks inside them. Likely trouble spots are keychain access for the CLI's own login, MCP servers that live outside the allowed paths, and tools that expect a normal home directory.

A Chat at Sandboxed or Folder access runs in its own Scratch. A Chat at Home or Full access runs in the home directory.

The MCP servers and hooks that `claude` starts run inside the same sandbox and follow the Task's Access level, exactly like Claude does. They still need to work, so every sandbox profile can always read tooling and config locations (`~/.claude`, `~/.config`, `/nix/store`, `/opt/homebrew` and similar) and write to caches and to Claude Code's own state. The user's personal data stays out of reach below Home access: documents, desktop, downloads, `~/.ssh` and the keychains. An MCP server that won't run within that gets an explicit per-server exception. We don't run MCP servers unsandboxed, because a filesystem MCP server would then be a way around the Access level.

Raising a Task's Access level partway through means restarting its `claude` process inside a wider sandbox and resuming the same Claude Code session. A running sandbox can't be widened in place.

ADR 0056 changes how MCP servers are handled: each is a Connector the user allows, sets to ask first or turns off, and an allowed Program on this computer runs outside the sandbox.
