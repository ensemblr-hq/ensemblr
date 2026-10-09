//! The paths [`Reach`](crate::Reach) names. Absolute ones are the system's;
//! the rest are relative to the home directory, or to `~/.claude`, a
//! Folder or the Project directory where their name says so.

/// Top-level directories that hold the system's programs, libraries and
/// configuration. Of `/nix`, only the store and the profiles' links: the
/// rest holds the Nix daemon's socket, and a sandbox that reached it could
/// have the daemon fetch and build anything, outside the sandbox and its
/// proxy.
pub(crate) const SYSTEM: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/etc",
    "/opt",
    "/nix/store",
    "/nix/var/nix/profiles",
    "/snap",
];

/// Directories every sandbox gets empty and to itself.
pub(crate) const PRIVATE_SYSTEM: &[&str] = &["/tmp", "/run"];

/// Links in `/run` that NixOS keeps its programs and drivers behind.
pub(crate) const RUN_LINKS: &[&str] = &[
    "/run/current-system",
    "/run/booted-system",
    "/run/opengl-driver",
    "/run/opengl-driver-32",
];

/// Where tools keep themselves in a home directory: language toolchains,
/// version managers, Nix profiles, Claude Code's own installs.
pub(crate) const TOOLS: &[&str] = &[
    ".local/bin",
    ".local/lib",
    ".local/share/claude",
    ".local/share/fnm",
    ".local/share/mise",
    ".local/share/pnpm",
    ".local/share/uv",
    ".local/state/nix",
    ".nix-profile",
    ".asdf",
    ".bun",
    ".cargo",
    ".deno",
    ".dotnet",
    ".elan",
    ".ghcup",
    ".juliaup",
    ".npm-global",
    ".nvm",
    ".pyenv",
    ".rbenv",
    ".rustup",
    ".sdkman",
    ".volta",
];

/// Caches tools write to. A sandbox reads them and writes into a layer of
/// its own over them, which is gone when it stops: what it wrote there
/// would otherwise run in the user's next build outside the sandbox.
pub(crate) const CACHES: &[&str] = &[
    ".cache",
    ".npm",
    ".bun/install/cache",
    ".cargo/git",
    ".cargo/registry",
    ".gradle/caches",
    ".local/share/pnpm/store",
    ".m2/repository",
    ".yarn/berry/cache",
    "go/pkg/mod",
];

/// Entries of `~/.claude` that configure Claude Code rather than record its
/// state. A sandbox that could write them could plant a hook, a plugin or
/// a scheduled job that runs unsandboxed the next time Claude Code starts.
pub(crate) const CLAUDE_CONFIGURATION: &[&str] = &[
    "CLAUDE.md",
    "agents",
    "commands",
    "cowork_plugins",
    "daemon",
    "daemon.json",
    "hooks",
    "jobs",
    "keybindings.json",
    "launch.json",
    "local",
    "loop.md",
    "output-styles",
    "plugins",
    "policy-limits.json",
    "routines",
    "rules",
    "scheduled_tasks.json",
    "settings.json",
    "settings.local.json",
    "skills",
    "statusline.sh",
    "workflows",
];

/// Entries of `~/.claude` that record other sessions, or that Claude Code
/// reads back in sessions outside the sandbox: file and config backups,
/// plans, shell snapshots and environments it sources before Bash, IDE lock
/// files with their tokens. A sandbox gets each empty and to itself.
pub(crate) const CLAUDE_FRESH: &[&str] = &[
    "backups",
    "debug",
    "file-history",
    "ide",
    "paste-cache",
    "plans",
    "session-env",
    "sessions",
    "shell-snapshots",
    "todos",
];

/// The prompt history of every session, in `~/.claude`.
pub(crate) const CLAUDE_HISTORY: &str = "history.jsonl";

/// Entries at the top of the Project directory that configure the
/// `claude` of every Task in it, Full access included, and at the top of a
/// Scratch, those of the Task's later sessions.
pub(crate) const PROJECT_CONFIGURATION: &[&str] = &[".claude", ".mcp.json"];

/// The directory at the top of a Scratch the daemon copies the user's
/// Attachments into (ADR 0026). It is read-only below Full access: a
/// sandbox that could swap it for a link would have the daemon, which runs
/// outside the sandbox, write the next Attachment wherever the link points.
pub const ATTACHMENTS: &str = "attachments";

/// Entries at the top of a Folder, or of the Project directory, that run
/// code later outside the sandbox: Git's hooks and configuration, editor
/// tasks, direnv, and Claude Code's project settings and MCP servers. A
/// `.git` that's a file, as in a worktree or a submodule, is protected
/// too: its `gitdir:` line says which repository's hooks run.
pub(crate) const PROTECTED: &[&str] = &[
    ".git/hooks",
    ".git/config",
    ".gitmodules",
    ".mcp.json",
    ".envrc",
    ".vscode",
    ".idea",
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".claude/commands",
    ".claude/agents",
    ".claude/hooks",
];

/// Git's entry at the top of a working tree. Protected only when it's a
/// file; a `.git` directory stays writable for Git's own work.
pub(crate) const GIT: &str = ".git";

/// Secrets, out of reach at every level below Full access: keys, tokens,
/// credential stores, and the profiles and session stores of browsers,
/// mail, chat and editors.
pub(crate) const SECRETS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".password-store",
    ".pki",
    ".local/share/keyrings",
    ".local/share/kwalletd",
    ".netrc",
    ".git-credentials",
    ".config/git/credentials",
    ".aws",
    ".azure",
    ".config/gcloud",
    ".kube",
    ".docker/config.json",
    ".config/containers/auth.json",
    ".npmrc",
    ".pypirc",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".config/gh/hosts.yml",
    ".config/glab-cli",
    ".config/hub",
    ".config/github-copilot",
    ".config/configstore",
    ".config/doctl",
    ".config/hcloud",
    ".config/netlify",
    ".local/share/com.vercel.cli",
    ".fly",
    ".terraform.d/credentials.tfrc.json",
    ".vault-token",
    ".codex",
    ".gemini",
    ".electrum",
    ".1password",
    ".keychain",
    ".config/sops",
    ".config/age",
    ".config/rclone",
    ".config/op",
    ".config/infisical",
    ".config/1Password",
    ".config/Bitwarden",
    ".config/keybase",
    ".local/share/keybase",
    ".config/kdeconnect",
    ".local/share/direnv/allow",
    ".mozilla",
    ".thunderbird",
    ".config/evolution",
    ".local/share/evolution",
    ".config/google-chrome",
    ".config/chromium",
    ".config/BraveSoftware",
    ".config/Slack",
    ".config/discord",
    ".config/discordcanary",
    ".config/discordptb",
    ".config/vesktop",
    ".config/Signal",
    ".config/Element",
    ".local/share/TelegramDesktop",
    ".config/teams-for-linux",
    ".config/Notion",
    ".config/obsidian",
    ".zoom",
    ".config/zoomus.conf",
    ".config/Code",
    ".config/Code - Insiders",
    ".config/VSCodium",
    ".config/Cursor",
];

/// What starts programs outside the sandbox, or widens the next sandbox:
/// shell startup files and frameworks, direnv, autostart entries, user
/// services, window managers' startup lines, Git's configuration and
/// Concierge's own. Read-only wherever the home directory is writable: at
/// Home access, and in a Folder that is the home directory or holds it. A
/// missing one can't be made there either.
pub(crate) const STARTUP: &[&str] = &[
    ".bashrc",
    ".bashrc.d",
    ".bash_profile",
    ".bash_login",
    ".bash_logout",
    ".profile",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".zlogin",
    ".zlogout",
    ".oh-my-zsh",
    ".xprofile",
    ".xinitrc",
    ".xsession",
    ".xsessionrc",
    ".pam_environment",
    ".gitconfig",
    ".config/git",
    ".config/fish",
    ".config/nushell",
    ".config/zsh",
    ".config/starship.toml",
    ".config/direnv",
    ".local/share/direnv",
    ".config/autostart",
    ".config/systemd",
    ".config/environment.d",
    ".config/plasma-workspace",
    ".config/hypr",
    ".config/sway",
    ".config/i3",
    ".config/niri",
    ".config/labwc",
    ".config/openbox",
    ".config/river",
    ".config/concierge",
    ".local/share/applications",
    ".local/share/dbus-1",
    ".local/share/systemd",
];
