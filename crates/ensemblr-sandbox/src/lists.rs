//! The paths [`Reach`](crate::Reach) names. Absolute ones are the system's;
//! the rest are relative to the home directory, or to `~/.claude`, a
//! Folder or the Project directory where their name says so.

/// Top-level directories that hold the system's programs, libraries and
/// configuration. Of `/nix`, only the store and the profiles' links: the
/// rest holds the Nix daemon's socket, and a sandbox that reached it could
/// have the daemon fetch and build anything, outside the sandbox and its
/// proxy.
#[cfg(target_os = "linux")]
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

/// On macOS: the system, its frameworks and settings, the apps and their
/// developer tools, Homebrew in `/opt`, and of `/private/var` only the time
/// zones and the shell `/bin/sh` picks.
#[cfg(target_os = "macos")]
pub(crate) const SYSTEM: &[&str] = &[
    "/System",
    "/usr",
    "/bin",
    "/sbin",
    "/Library",
    "/Applications",
    "/etc",
    "/opt",
    "/private/var/db/timezone",
    "/private/var/select",
    "/nix/store",
    "/nix/var/nix/profiles",
];

/// Directories every sandbox gets empty and to itself. Seatbelt can't make
/// a directory of the sandbox's own, so on macOS they are out of reach and
/// the sandbox gets a temporary directory in its session directory instead
/// (ADR 0055).
#[cfg(target_os = "linux")]
pub(crate) const PRIVATE_SYSTEM: &[&str] = &["/tmp", "/run"];

/// On macOS, the temporary directories: `/tmp` and every user's, and the
/// per-user caches beside them.
#[cfg(target_os = "macos")]
pub(crate) const PRIVATE_SYSTEM: &[&str] =
    &["/private/tmp", "/private/var/tmp", "/private/var/folders"];

/// Links in `/run` that NixOS, and nix-darwin, keep their programs and
/// drivers behind.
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
/// would otherwise run in the user's next build outside the sandbox. On
/// macOS, where no such layer exists, they are read-only.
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
///
/// `.claude.json` and `.config.json` list the user's MCP servers, which are
/// commands: Claude Code reads the one in a moved home, and `.config.json`
/// in any home in place of it.
pub(crate) const CLAUDE_CONFIGURATION: &[&str] = &[
    ".claude.json",
    ".config.json",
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

/// The file in Claude Code's home that holds its sign-in on Linux.
pub(crate) const CLAUDE_CREDENTIALS: &str = ".credentials.json";

/// The directory in Codex's home that holds its threads' rollouts.
pub(crate) const CODEX_SESSIONS: &str = "sessions";

/// The prompt history of every session, in `~/.claude`.
pub(crate) const CLAUDE_HISTORY: &str = "history.jsonl";

/// Claude Code's state under the home directory: its home, its settings and
/// login file, and its installs. A Codex or Pi Task's sandbox shows none of
/// it.
pub(crate) const CLAUDE_STATE: &[&str] = &[".claude", ".claude.json", ".local/share/claude"];

/// Entries of Codex's home that configure Codex rather than record its
/// state: its settings, which can name a `notify` program and MCP servers,
/// the `.env` it loads into its environment at startup, its hooks,
/// instructions (`instructions.md` is the old name of `AGENTS.md`), rules,
/// skills, prompts, plugins, agents and the memories every later session
/// reads. A sandbox that could write them could have the next Codex,
/// outside the sandbox, run its code or follow its words.
pub(crate) const CODEX_CONFIGURATION: &[&str] = &[
    ".env",
    "AGENTS.md",
    "AGENTS.override.md",
    "agents",
    "config.toml",
    "hooks.json",
    "instructions.md",
    "managed_config.toml",
    "memories",
    "plugins",
    "prompts",
    "requirements.toml",
    "rules",
    "skills",
];

/// The prompt history of every session, in Codex's home.
pub(crate) const CODEX_HISTORY: &str = "history.jsonl";

/// Entries of Codex's home that hold every Codex session's databases and
/// logs: the `sqlite` and `log` directories, and the databases of the
/// releases known so far. A sandboxed Codex keeps its own in a directory of
/// the Task's (`sqlite_home` and `log_dir`, ADR 0087), so a sandbox shows
/// none of these, there or not: written from one, they would feed every
/// other Codex, and on Linux a journal made in the sandbox's copy of the
/// directory would corrupt the database the host's Codex uses.
pub(crate) const CODEX_DATABASES: &[&str] = &[
    "goals_1.sqlite",
    "log",
    "logs_2.sqlite",
    "memories_1.sqlite",
    "queue_1.sqlite",
    "sqlite",
    "state_5.sqlite",
    "thread_history_1.sqlite",
];

/// The ending of a SQLite database's file name. Any entry of Codex's home
/// that ends so, or so and then one of [`SQLITE_JOURNALS`], is treated as
/// [`CODEX_DATABASES`] are: the version in their names changes between
/// Codex releases.
pub(crate) const SQLITE: &str = ".sqlite";

/// What SQLite appends to a database's name for its journals. Each is
/// covered beside every database, there or not: SQLite replays a write-ahead
/// log it finds beside one.
pub(crate) const SQLITE_JOURNALS: &[&str] = &["-wal", "-shm", "-journal"];

/// Where Claude Code keeps its state under the home directory, unless
/// `CLAUDE_CONFIG_DIR` says otherwise.
pub(crate) const CLAUDE_HOME: &str = ".claude";

/// Where Codex keeps its state under the home directory, unless
/// `CODEX_HOME` says otherwise.
pub(crate) const CODEX_HOME: &str = ".codex";

/// Where Pi keeps its state under the home directory, unless
/// `PI_CODING_AGENT_DIR` says otherwise. Every Task but a Pi Task's has it
/// among the secrets, under [`PI_ROOT`].
pub(crate) const PI_HOME: &str = ".pi/agent";

/// Pi's own directory under the home directory, which holds [`PI_HOME`]
/// and the caches of Pi's packages. Its login and API keys are in there, so
/// it's among the [`SECRETS`].
pub(crate) const PI_ROOT: &str = ".pi";

/// The entry of Pi's home where Pi keeps every session the user ran with
/// it. A Pi Task's sandbox shows none of it but the Task's own session's
/// directory ([`Places::pi_session`](crate::Places::pi_session)).
pub(crate) const PI_SESSIONS: &str = "sessions";

/// The directories Pi creates to lock its sign-in, settings and project
/// trust stores for reading with `proper-lockfile`. Pi can create and
/// remove the locks. The stores stay read-only because later sessions
/// use their contents to decide what to trust and run.
pub(crate) const PI_LOCKS: &[&str] = &["auth.json.lock", "settings.json.lock", "trust.json.lock"];

/// What [`PROJECT_CONFIGURATION`] is for Pi: the directory it reads a
/// project's settings, extensions, skills and prompts from. Protected for a
/// Task on any harness.
pub(crate) const PI_PROJECT_CONFIGURATION: &[&str] = &[".pi"];

/// Where Muse keeps its configuration and its sign-in (`auth.json`) under
/// the home directory, unless `XDG_CONFIG_HOME` says otherwise. It's among
/// the [`SECRETS`], so only a Muse Task's sandbox shows it.
pub(crate) const MUSE_CONFIG: &str = ".config/muse";

/// Muse's data folder under the home directory: every session the user ran,
/// their history and a model catalog with a credential in it, so it's among
/// the [`SECRETS`]. A Muse Task keeps its own in
/// [`Places::muse_data`](crate::Places::muse_data) and reads only
/// [`MUSE_SKILLS`] here.
pub(crate) const MUSE_DATA: &str = ".local/share/muse";

/// The user's own skills, in [`MUSE_DATA`].
pub(crate) const MUSE_SKILLS: &str = "skills";

/// Entries of Muse's configuration folder that decide what the next Muse,
/// outside the sandbox, runs, follows or trusts: its settings (which name MCP
/// servers), hooks, Project trust, the user's instructions, skills, agents
/// and saved workflows, which are scripts. The rest stays writable, so on
/// macOS a refreshed sign-in is saved. On Linux it isn't: Muse renames a new
/// file over `auth.json`, which bubblewrap binds on its own (ADR 0323).
pub(crate) const MUSE_CONFIGURATION: &[&str] = &[
    "AGENTS.md",
    "agents",
    "hooks.json",
    "settings.json",
    "skills",
    "trust.json",
    "workflows",
];

/// Muse's registry of installed plugins, in a Task's own data folder
/// ([`Places::muse_data`](crate::Places::muse_data)). A plugin names hooks
/// and MCP servers Muse runs, so a Muse Task never writes it: a later Muse on
/// the same folder runs outside the sandbox once the Task has Full access.
/// Muse's built-in plugins aren't in it, and it restores their files itself.
pub(crate) const MUSE_REGISTRY: &str = "muse/plugins/installed.json";

/// What the registry holds before anything is installed.
pub(crate) const MUSE_EMPTY_REGISTRY: &str = r#"{"version":1,"plugins":{}}"#;

/// The skills folders the daemon links for a Task, in its data folder. Muse
/// loads them as the user's skills, and a later start takes one that is
/// there as it is, so a Muse Task only reads them.
pub(crate) const MUSE_SKILL_HOMES: &str = "skill-homes";

/// What [`PROJECT_CONFIGURATION`] is for Muse: the directory it reads a
/// project's settings and hooks from. Protected for a Task on any harness.
pub(crate) const MUSE_PROJECT_CONFIGURATION: &[&str] = &[".muse"];

/// Entries at the top of the Project directory that configure the
/// `claude` of every Task in it, Full access included, and at the top of a
/// Scratch, those of the Task's later sessions.
pub(crate) const PROJECT_CONFIGURATION: &[&str] = &[".claude", ".mcp.json"];

/// What [`PROJECT_CONFIGURATION`] is for Codex: the directory it reads
/// project settings, hooks and skills from. Protected for a Task on any
/// harness.
pub(crate) const CODEX_PROJECT_CONFIGURATION: &[&str] = &[".codex"];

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
    PI_ROOT,
    MUSE_CONFIG,
    MUSE_DATA,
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
/// Concierge's own, and `~/.muse`, whose hooks a Muse Task started in the
/// home directory trusts. Read-only wherever the home directory is writable:
/// at Home access, and in a Folder that is the home directory or holds it. A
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
    ".muse",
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

/// Where tools keep themselves in a home directory on macOS only, like
/// [`TOOLS`]: `pip install --user`'s.
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM_TOOLS: &[&str] = &["Library/Python"];
#[cfg(not(target_os = "macos"))]
pub(crate) const PLATFORM_TOOLS: &[&str] = &[];

/// Caches only macOS has, like [`CACHES`]: its own `.cache`, where pip,
/// Homebrew, Go, Deno and Yarn keep theirs.
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM_CACHES: &[&str] = &["Library/Caches"];
#[cfg(not(target_os = "macos"))]
pub(crate) const PLATFORM_CACHES: &[&str] = &[];

/// Muse's model catalog in macOS's `Library/Application Support`, without
/// which it lists no models. Only a Muse Task's sandbox shows it, read-only.
/// The names of every session, whatever their data folder, are beside it and
/// stay hidden with the rest of the folder ([`PLATFORM_SECRETS`]).
#[cfg(target_os = "macos")]
pub(crate) const MUSE_SUPPORT: &[&str] = &["Library/Application Support/muse/model-catalog"];
#[cfg(not(target_os = "macos"))]
pub(crate) const MUSE_SUPPORT: &[&str] = &[];

/// Secrets only macOS has, like [`SECRETS`]: the keychains, and where
/// browsers, mail, chat, password managers, editors, the Vercel CLI and
/// the Claude app keep their profiles and sessions.
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM_SECRETS: &[&str] = &[
    "Library/Keychains",
    "Library/Cookies",
    "Library/Safari",
    "Library/Mail",
    "Library/Messages",
    "Library/Accounts",
    "Library/Application Support/Google/Chrome",
    "Library/Application Support/Chromium",
    "Library/Application Support/BraveSoftware",
    "Library/Application Support/Microsoft Edge",
    "Library/Application Support/Firefox",
    "Library/Application Support/Arc",
    "Library/Application Support/Vivaldi",
    "Library/Application Support/muse",
    "Library/Application Support/com.operasoftware.Opera",
    "Library/Application Support/Slack",
    "Library/Application Support/discord",
    "Library/Application Support/Signal",
    "Library/Application Support/Element",
    "Library/Application Support/Telegram Desktop",
    "Library/Application Support/Notion",
    "Library/Application Support/obsidian",
    "Library/Application Support/zoom.us",
    "Library/Application Support/1Password",
    "Library/Application Support/Bitwarden",
    "Library/Application Support/Keybase",
    "Library/Application Support/Code",
    "Library/Application Support/Code - Insiders",
    "Library/Application Support/VSCodium",
    "Library/Application Support/Cursor",
    "Library/Application Support/Claude",
    "Library/Application Support/com.vercel.cli",
];
#[cfg(not(target_os = "macos"))]
pub(crate) const PLATFORM_SECRETS: &[&str] = &[];

/// What starts programs outside the sandbox on macOS only, like
/// [`STARTUP`]: launchd agents, login items, preferences, services and
/// scripts, and the hotkey, menu bar and window manager tools that run
/// commands from their configuration.
#[cfg(target_os = "macos")]
pub(crate) const PLATFORM_STARTUP: &[&str] = &[
    "Library/LaunchAgents",
    "Library/Preferences",
    "Library/Services",
    "Library/Scripts",
    "Library/Workflows",
    "Library/Application Scripts",
    "Library/Application Support/com.apple.backgroundtaskmanagementagent",
    "Library/Application Support/iTerm2",
    "Library/Application Support/xbar",
    "Library/Application Support/SwiftBar",
    ".hammerspoon",
    ".config/karabiner",
    ".config/skhd",
    ".skhdrc",
    ".config/yabai",
    ".yabairc",
    ".config/aerospace",
    ".aerospace.toml",
];
#[cfg(not(target_os = "macos"))]
pub(crate) const PLATFORM_STARTUP: &[&str] = &[];
