//! What an Access level reaches below Full access: which paths its sandbox
//! shows and how, which paths Claude Code's file tools may use, and which
//! hosts it may connect to (ADR 0004, ADR 0016, ADR 0017).
//!
//! Every level reads the system's programs and configuration, the user's
//! tools and settings, and writes caches, Claude Code's own state, the
//! Scratch and the Project directory. Folder access adds the Task's
//! Folders, Home access the whole home directory. No level sees secrets,
//! the daemon's own files or other Tasks' Scratch, and no level can change
//! what runs outside the sandbox later: Claude Code's settings, hooks and
//! plugins, shell startup files, autostart entries and the user's programs
//! stay read-only.

use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::AccessLevel;

use crate::config::Config;
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::Places;
use crate::tree::{self, Entry, Rules};

/// Top-level directories that hold the system's programs, libraries and
/// configuration.
const SYSTEM: [&str; 11] = [
    "/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32", "/etc", "/opt", "/nix", "/snap",
];

/// Directories every sandbox gets empty and to itself.
const PRIVATE_SYSTEM: [&str; 2] = ["/tmp", "/run"];

/// Links in `/run` that NixOS keeps its programs and drivers behind.
const RUN_LINKS: [&str; 4] = [
    "/run/current-system",
    "/run/booted-system",
    "/run/opengl-driver",
    "/run/opengl-driver-32",
];

/// Where tools keep themselves in a home directory: language toolchains,
/// version managers, Nix profiles, Claude Code's own installs.
const TOOLS: [&str; 24] = [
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

/// Caches tools write to.
const CACHES: [&str; 10] = [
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
/// state. A sandbox that could write them could plant a hook or a plugin
/// that runs unsandboxed the next time Claude Code starts.
const CLAUDE_CONFIGURATION: [&str; 12] = [
    "CLAUDE.md",
    "agents",
    "commands",
    "hooks",
    "keybindings.json",
    "output-styles",
    "plugins",
    "rules",
    "settings.json",
    "settings.local.json",
    "skills",
    "statusline.sh",
];

/// Secrets, out of reach at every level below Full access.
const SECRETS: [&str; 27] = [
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
    ".npmrc",
    ".pypirc",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".config/gh/hosts.yml",
    ".vault-token",
    ".mozilla",
    ".thunderbird",
    ".config/google-chrome",
    ".config/chromium",
    ".config/BraveSoftware",
    ".config/1Password",
    ".config/Bitwarden",
];

/// What starts programs outside the sandbox, or widens the next sandbox:
/// shell startup files, autostart entries, user services, Git's
/// configuration and Concierge's own. Read-only at Home access.
const STARTUP: [&str; 26] = [
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".bash_logout",
    ".profile",
    ".zshrc",
    ".zshenv",
    ".zprofile",
    ".zlogin",
    ".zlogout",
    ".xprofile",
    ".xinitrc",
    ".xsession",
    ".xsessionrc",
    ".pam_environment",
    ".gitconfig",
    ".config/git",
    ".config/fish",
    ".config/nushell",
    ".config/autostart",
    ".config/systemd",
    ".config/environment.d",
    ".config/concierge",
    ".local/share/applications",
    ".local/share/dbus-1",
    ".local/share/systemd",
];

/// Hosts Claude Code itself needs at every level: the API, sign-in, and
/// the connectors claude.ai provides.
pub const CLAUDE_HOSTS: [&str; 6] = [
    "anthropic.com",
    "*.anthropic.com",
    "claude.ai",
    "*.claude.ai",
    "claude.com",
    "*.claude.com",
];

/// What Folder access may reach on top of [`CLAUDE_HOSTS`]: package
/// registries and GitHub, so a contained shell can install packages and
/// fetch code.
pub const FOLDER_ACCESS_HOSTS: [&str; 14] = [
    "github.com",
    "*.github.com",
    "*.githubusercontent.com",
    "registry.npmjs.org",
    "registry.yarnpkg.com",
    "pypi.org",
    "files.pythonhosted.org",
    "crates.io",
    "*.crates.io",
    "proxy.golang.org",
    "sum.golang.org",
    "rubygems.org",
    "repo.maven.apache.org",
    "jsr.io",
];

/// How the sandbox shows a path and everything under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// As it is, read-only.
    Read,
    /// As it is, writable.
    Write,
    /// Not at all.
    Omit,
    /// As an empty directory of the sandbox's own; what's under it on disk
    /// stays out.
    Empty,
}

impl Show {
    /// What an [`Show::Empty`] directory gives what's under it on disk.
    const fn inherited(self) -> Self {
        match self {
            Self::Empty => Self::Omit,
            other => other,
        }
    }
}

/// What a Task at an Access level below Full access reaches.
#[derive(Debug, Clone)]
pub struct Reach {
    level: AccessLevel,
    /// How the OS sandbox shows each path.
    shown: Rules<Show>,
    /// The paths Claude Code's file tools may write: the Scratch, the
    /// Project directory, the Folders and, at Home access, the home
    /// directory, less what's shown read-only or not at all.
    editable: Rules<bool>,
    /// Paths only an MCP server's exception reaches; Claude Code's file
    /// tools stay out of them.
    exceptions: Vec<PathBuf>,
    network: NetworkPolicy,
}

impl Reach {
    /// What `level` reaches on this machine, or `None` for Full access,
    /// which has no sandbox.
    ///
    /// It looks at the file system: what exists, what's a link, and the
    /// entries of `~/.claude`.
    #[must_use]
    pub fn new(level: AccessLevel, places: &Places, config: &Config) -> Option<Self> {
        if level == AccessLevel::FullAccess {
            return None;
        }
        let mut builder = Builder::new(&places.home);
        builder.system();
        builder.home(level);
        builder.tools(&places.programs);
        builder.claude_state();
        if level == AccessLevel::HomeAccess {
            builder.relative(&STARTUP, Show::Read);
        }
        builder.relative(&SECRETS, Show::Omit);
        for private in &places.private {
            builder.show(private, Show::Omit);
        }
        builder.workspace(level, places);
        builder.exceptions(config);
        Some(Self {
            level,
            shown: builder.shown,
            editable: builder.editable,
            exceptions: builder.exceptions,
            network: network(level, config),
        })
    }

    /// The Access level.
    #[must_use]
    pub const fn level(&self) -> AccessLevel {
        self.level
    }

    /// The hosts the sandbox may connect to.
    #[must_use]
    pub const fn network(&self) -> &NetworkPolicy {
        &self.network
    }

    pub(crate) const fn shown(&self) -> &Rules<Show> {
        &self.shown
    }

    pub(crate) const fn editable(&self) -> &Rules<bool> {
        &self.editable
    }

    pub(crate) fn exceptions(&self) -> &[PathBuf] {
        &self.exceptions
    }
}

/// The hosts `level` may connect to.
fn network(level: AccessLevel, config: &Config) -> NetworkPolicy {
    let exceptions = config
        .servers
        .iter()
        .flat_map(|server| server.hosts.iter().cloned());
    let hosts = |extra: &[&str]| -> Vec<HostPattern> {
        CLAUDE_HOSTS
            .iter()
            .chain(extra)
            .filter_map(|host| host.parse().ok())
            .collect()
    };
    match level {
        AccessLevel::Sandboxed => {
            NetworkPolicy::Allowlist(hosts(&[]).into_iter().chain(exceptions).collect())
        }
        AccessLevel::FolderAccess => NetworkPolicy::Allowlist(
            hosts(&FOLDER_ACCESS_HOSTS)
                .into_iter()
                .chain(config.allow.iter().cloned())
                .chain(exceptions)
                .collect(),
        ),
        AccessLevel::HomeAccess | AccessLevel::FullAccess => NetworkPolicy::Open,
    }
}

/// Builds a [`Reach`] rule by rule. A later rule for the same path wins.
struct Builder {
    home: PathBuf,
    shown: Rules<Show>,
    editable: Rules<bool>,
    exceptions: Vec<PathBuf>,
}

impl Builder {
    fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            shown: Rules::inheriting(Show::Omit, Show::inherited),
            editable: Rules::new(false),
            exceptions: Vec::new(),
        }
    }

    /// Shows `path` as `show`, if it exists. What isn't writable isn't
    /// for Claude Code's file tools to write either.
    fn show(&mut self, path: &Path, show: Show) {
        let Some(real) = self.real(path) else {
            return;
        };
        if show != Show::Write {
            self.editable.set(&real, false);
        }
        self.shown.set(real, show);
    }

    /// Shows each of `relative`, under the home directory, as `show`.
    fn relative(&mut self, relative: &[&str], show: Show) {
        for path in relative {
            let path = self.home.join(path);
            self.show(&path, show);
        }
    }

    /// `path` without links, or `None` if it isn't there. Each link on the
    /// way gets a rule of its own, so the sandbox makes it again and the
    /// path resolves inside it as it does outside.
    fn real(&mut self, path: &Path) -> Option<PathBuf> {
        let real = fs::canonicalize(path).ok()?;
        if real != path {
            for ancestor in path.ancestors() {
                let link = matches!(tree::entry(ancestor), Some(Entry::Link(_)));
                if link && !self.shown.has(ancestor) {
                    self.shown.set(ancestor, Show::Read);
                }
            }
        }
        Some(real)
    }

    fn system(&mut self) {
        for path in PRIVATE_SYSTEM {
            self.shown.set(path, Show::Empty);
        }
        for path in SYSTEM.iter().chain(&RUN_LINKS) {
            self.show(Path::new(path), Show::Read);
        }
    }

    /// Home access writes the home directory; below it, only settings are
    /// read there.
    fn home(&mut self, level: AccessLevel) {
        let home = self.home.clone();
        if level == AccessLevel::HomeAccess {
            self.show(&home, Show::Write);
            if let Some(real) = self.real(&home) {
                self.editable.set(real, true);
            }
        } else {
            self.show(&home.join(".config"), Show::Read);
        }
    }

    /// The user's tools are read-only, their caches writable. A `PATH`
    /// entry that holds the home directory itself, such as `/` or `~`,
    /// would show all of it, so it's left out.
    fn tools(&mut self, programs: &[PathBuf]) {
        self.relative(&TOOLS, Show::Read);
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        for program in programs.iter().filter(|program| program.is_absolute()) {
            let holds_home = fs::canonicalize(program)
                .is_ok_and(|real| home.starts_with(&real) || self.home.starts_with(&real));
            if !holds_home {
                self.show(program, Show::Read);
            }
        }
        self.relative(&CACHES, Show::Write);
    }

    /// Claude Code's own state is writable, its configuration read-only.
    /// Its login state comes in with the rest, from where it lies; the
    /// daemon never opens it.
    fn claude_state(&mut self) {
        let claude = self.home.join(".claude");
        self.show(&claude, Show::Write);
        for name in CLAUDE_CONFIGURATION {
            self.show(&claude.join(name), Show::Read);
        }
        // It also lists the user's own MCP servers.
        self.show(&self.home.join(".claude.json"), Show::Read);
        // Claude Code's file tools have no business in either.
        for path in [claude, self.home.join(".claude.json")] {
            if let Some(real) = self.real(&path) {
                self.editable.set(real, false);
            }
        }
    }

    fn workspace(&mut self, level: AccessLevel, places: &Places) {
        let folders = if level.reaches_folders() {
            places.folders.as_slice()
        } else {
            &[]
        };
        let writable = std::iter::once(&places.scratch)
            .chain(&places.project)
            .chain(folders);
        for path in writable {
            self.show(path, Show::Write);
            if let Some(real) = self.real(path) {
                self.editable.set(real, true);
            }
        }
    }

    fn exceptions(&mut self, config: &Config) {
        for server in &config.servers {
            let paths = server
                .read
                .iter()
                .map(|path| (path, Show::Read))
                .chain(server.write.iter().map(|path| (path, Show::Write)));
            for (path, show) in paths {
                self.show(path, show);
                if let Some(real) = self.real(path) {
                    self.editable.set(&real, false);
                    self.exceptions.push(real);
                }
            }
        }
    }
}
