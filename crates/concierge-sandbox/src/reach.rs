//! What an Access level reaches below Full access: which paths its sandbox
//! shows and how, which paths Claude Code's file tools may use, and which
//! hosts it may connect to (ADR 0004, ADR 0017, ADR 0018).
//!
//! Every level reads the system's programs and configuration, the user's
//! tools and settings, and writes caches, the Task's harness's own state
//! (Claude Code's, or Codex's home, ADR 0087), the Scratch and the Project
//! directory. Folder access adds the Task's
//! Folders, Home access the whole home directory. No level sees secrets,
//! the daemon's own files, other Tasks' Scratch or other sessions'
//! transcripts, and no level can change what runs outside the sandbox
//! later: Claude Code's settings, hooks and plugins, the Project
//! directory's and Folders' configuration, shell startup files, autostart
//! entries and the user's programs stay read-only.

use std::collections::BTreeSet;
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, Grant, Grants, Harness};

use crate::config::Config;
use crate::lists::{
    ATTACHMENTS, CACHES, CLAUDE_CONFIGURATION, CLAUDE_FRESH, CLAUDE_HISTORY, CLAUDE_STATE,
    CODEX_CONFIGURATION, CODEX_DATABASES, CODEX_HISTORY, CODEX_HOME, CODEX_PROJECT_CONFIGURATION,
    GIT, PLATFORM_CACHES, PLATFORM_SECRETS, PLATFORM_STARTUP, PLATFORM_TOOLS, PRIVATE_SYSTEM,
    PROJECT_CONFIGURATION, PROTECTED, RUN_LINKS, SECRETS, SQLITE, SQLITE_JOURNALS, STARTUP, SYSTEM,
    TOOLS,
};
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::{Places, claude_projects_entry, is_session_id};
use crate::sandbox::PROXY_PORT;
use crate::tree::{self, Entry, Rules};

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

/// Hosts Codex itself needs at every level: the API, its backend and the
/// sign-in that refreshes its login (`api.openai.com`, `chatgpt.com` and
/// `auth.openai.com`). Its own analytics go to `chatgpt.com` too, which it
/// can't do without, so unlike [`CLAUDE_TELEMETRY_HOSTS`] there is
/// no list of hosts to refuse quietly.
pub const CODEX_HOSTS: [&str; 4] = ["openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"];

/// Hosts Claude Code sends its own telemetry to. Every level below Home
/// access refuses them and Claude Code carries on without (ADR 0017), so a
/// Task isn't told about them as hosts its sandbox refused.
pub const CLAUDE_TELEMETRY_HOSTS: [&str; 1] = ["*.datadoghq.com"];

/// What Browser control reaches on top of the level's own hosts: the bridge
/// Claude in Chrome talks to (ADR 0022).
pub const BROWSER_CONTROL_HOSTS: [&str; 1] = ["bridge.claudeusercontent.com"];

/// What Folder access may reach on top of the harness's hosts
/// ([`CLAUDE_HOSTS`] or [`CODEX_HOSTS`]): package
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
    /// As it is, under a layer of the sandbox's own that takes its writes
    /// and is gone when it stops. Where the sandbox can't make such a
    /// layer, as [`Show::Empty`].
    Cache,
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
    /// The harness the Task runs on.
    harness: Harness,
    /// The user's home directory, links resolved.
    home: PathBuf,
    /// How the OS sandbox shows each path.
    shown: Rules<Show>,
    /// The paths Claude Code's file tools may write: the Scratch, the
    /// Project directory, the Folders and, at Home access, the home
    /// directory, less what's shown read-only or not at all.
    editable: Rules<bool>,
    /// Paths only an MCP server's exception reaches; Claude Code's file
    /// tools stay out of them.
    exceptions: Vec<PathBuf>,
    /// Entries of writable Folders, of the Project directory and of the
    /// Scratch that run code later, each bound read-only over the rest
    /// without changing how its parent is shown.
    protected: Vec<PathBuf>,
    network: NetworkPolicy,
    /// Hosts a Task's Connectors reach on one port each, past an
    /// allowlist's own hosts and ports.
    connector_hosts: Vec<(HostPattern, u16)>,
    /// The ports on this machine's `127.0.0.1` the sandbox forwards.
    ports: Vec<u16>,
}

impl Reach {
    /// What `level` reaches on this machine, or `None` for Full access,
    /// which has no sandbox.
    ///
    /// It looks at the file system: what exists, what's a link, and the
    /// entries of `~/.claude`.
    #[must_use]
    pub fn new(level: AccessLevel, places: &Places, config: &Config) -> Option<Self> {
        (level != AccessLevel::FullAccess).then(|| Self::build(level, places, config))
    }

    /// What a list of the files a Task at `level` reaches may show, such as
    /// the one "@" offers in the composer: what its sandbox shows, and at
    /// Full access, which has no sandbox, what Home access shows. Either
    /// way secrets, the daemon's own files and other Tasks' Scratch stay
    /// out of the list. Ask [`Reach::shows`] about each path.
    #[must_use]
    pub fn for_listing(level: AccessLevel, places: &Places, config: &Config) -> Self {
        Self::build(level.min(AccessLevel::HomeAccess), places, config)
    }

    /// The directories a Task at `level` reaches whole, at every level
    /// including Full access: its Scratch, its Project directory, from
    /// Folder access its Folders, and from Home access the home directory.
    /// The first three are the ones its sandbox makes writable.
    #[must_use]
    pub fn roots(level: AccessLevel, places: &Places) -> Vec<Root> {
        let folders = places
            .folders
            .iter()
            .filter(|_| level.reaches_folders())
            .map(|path| Root::new(RootKind::Folder, path));
        let home =
            (level >= AccessLevel::HomeAccess).then(|| Root::new(RootKind::Home, &places.home));
        iter::once(Root::new(RootKind::Scratch, &places.scratch))
            .chain(
                places
                    .project
                    .iter()
                    .map(|path| Root::new(RootKind::Project, path)),
            )
            .chain(folders)
            .chain(home)
            .collect()
    }

    /// Whether the sandbox shows `path` and what is in it, read-only or
    /// writable. `path` is taken as it is: resolve its links first.
    #[must_use]
    pub fn shows(&self, path: &Path) -> bool {
        matches!(self.shown.get(path), Show::Read | Show::Write | Show::Cache)
    }

    fn build(level: AccessLevel, places: &Places, config: &Config) -> Self {
        let mut builder = Builder::new(&places.home, places.harness);
        builder.system();
        builder.home(level);
        builder.tools(&places.programs);
        if places.harness == Harness::ClaudeCode {
            builder.claude_state(places);
        }
        builder.startup(level, places);
        builder.relative(SECRETS, Show::Omit);
        builder.relative(PLATFORM_SECRETS, Show::Omit);
        if places.harness == Harness::Codex {
            // After the secrets, which hold `~/.codex` out of a Claude Code
            // Task's reach.
            builder.codex_state(places);
        }
        for private in &places.private {
            builder.show(private, Show::Omit);
        }
        if places.harness == Harness::Codex
            && let Some(state) = &places.codex_state
        {
            // In the daemon's data directory, like the Scratch.
            builder.show(state, Show::Write);
        }
        builder.workspace(level, places);
        builder.exceptions(config);
        builder.protect(level, places);
        Self {
            level,
            harness: places.harness,
            home: fs::canonicalize(&places.home).unwrap_or_else(|_| places.home.clone()),
            shown: builder.shown,
            editable: builder.editable,
            exceptions: builder.exceptions,
            protected: builder.protected,
            network: network(level, places.harness, config),
            connector_hosts: Vec::new(),
            ports: forwarded_ports(config),
        }
    }

    /// This reach for a Task that holds `grants`. Browser control adds
    /// [`BROWSER_CONTROL_HOSTS`] to Folder access's allowlist, and only
    /// there: Sandboxed is below its floor, the levels with open network
    /// need nothing, and Computer use, which needs Full access, has no
    /// sandbox to widen.
    #[must_use]
    pub fn with_grants(self, grants: Grants) -> Self {
        let browser =
            self.level == AccessLevel::FolderAccess && grants.contains(Grant::BrowserControl);
        let network = match self.network {
            NetworkPolicy::Allowlist(mut hosts) if browser => {
                hosts.extend(
                    BROWSER_CONTROL_HOSTS
                        .iter()
                        .filter_map(|host| host.parse().ok()),
                );
                NetworkPolicy::Allowlist(hosts)
            }
            other => other,
        };
        Self { network, ..self }
    }

    /// This reach with what a Task's Connectors need: each `(host, port)`
    /// allowed on that port at Sandboxed and Folder access (open levels
    /// need nothing), and `ports` on this machine's 127.0.0.1 forwarded at
    /// every level below Full access, joined with the exceptions' ports,
    /// each once, in order.
    ///
    /// A host is allowed on its own port only; its other ports stay with
    /// the allowlist. Port 0 and the proxy's own port can't be forwarded
    /// and are left out.
    #[must_use]
    pub fn with_connectors(self, hosts: Vec<(HostPattern, u16)>, ports: Vec<u16>) -> Self {
        let mut connector_hosts = self.connector_hosts;
        if matches!(self.network, NetworkPolicy::Allowlist(_)) {
            for host in hosts {
                if !connector_hosts.contains(&host) {
                    connector_hosts.push(host);
                }
            }
        }
        let ports: BTreeSet<u16> = self
            .ports
            .iter()
            .copied()
            .chain(
                ports
                    .into_iter()
                    .filter(|port| ![0, PROXY_PORT].contains(port)),
            )
            .collect();
        Self {
            connector_hosts,
            ports: ports.into_iter().collect(),
            ..self
        }
    }

    /// The user's home directory, links resolved.
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "only Seatbelt names the keychain under it")
    )]
    pub(crate) fn home(&self) -> &Path {
        &self.home
    }

    /// The harness the Task runs on.
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "only Seatbelt hands Codex a certificate file")
    )]
    pub(crate) const fn harness(&self) -> Harness {
        self.harness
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

    /// The hosts a Task's Connectors reach past [`Reach::network`], each on
    /// its one port. Empty where the network is open.
    #[must_use]
    pub fn connector_hosts(&self) -> &[(HostPattern, u16)] {
        &self.connector_hosts
    }

    /// The ports on this machine's `127.0.0.1` the sandbox forwards from
    /// its own, whatever [`Reach::network`] says: those MCP servers'
    /// exceptions list and those a Task's Connectors need, each once, in
    /// order (ADR 0054). Every other port on the sandbox's `127.0.0.1` is
    /// its own.
    #[must_use]
    pub fn ports(&self) -> &[u16] {
        &self.ports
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

    pub(crate) fn protected(&self) -> &[PathBuf] {
        &self.protected
    }
}

/// The hosts `level` may connect to for a Task on `harness`.
fn network(level: AccessLevel, harness: Harness, config: &Config) -> NetworkPolicy {
    let exceptions = config
        .servers
        .iter()
        .flat_map(|server| server.hosts.iter().cloned());
    let own: &[&str] = match harness {
        Harness::ClaudeCode => &CLAUDE_HOSTS,
        Harness::Codex => &CODEX_HOSTS,
    };
    let hosts = |extra: &[&str]| -> Vec<HostPattern> {
        own.iter()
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

/// The ports MCP servers' exceptions in `config` forward, each once, in
/// order. The same at every level: a server that needs one needs it there.
fn forwarded_ports(config: &Config) -> Vec<u16> {
    let ports: BTreeSet<u16> = config
        .servers
        .iter()
        .flat_map(|server| server.ports.iter().copied())
        .collect();
    ports.into_iter().collect()
}

/// A directory a Task reaches whole, and what it is to the Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// What it is.
    pub kind: RootKind,
    /// Where it is, as the daemon knows it.
    pub path: PathBuf,
}

impl Root {
    fn new(kind: RootKind, path: &Path) -> Self {
        Self {
            kind,
            path: path.to_owned(),
        }
    }
}

/// What a [`Root`] is to the Task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootKind {
    /// Its Scratch.
    Scratch,
    /// Its Project's directory.
    Project,
    /// One of its Folders, its Project's or its own.
    Folder,
    /// The home directory.
    Home,
}

/// The directories `level` writes whole: the Scratch, the Project directory
/// and, from Folder access, the Folders. Home access writes the home
/// directory too, which [`Builder::home`] shows on its own.
fn workspace_roots(level: AccessLevel, places: &Places) -> impl Iterator<Item = PathBuf> {
    Reach::roots(level, places)
        .into_iter()
        .filter(|root| root.kind != RootKind::Home)
        .map(|root| root.path)
}

/// The entries of `directory` whose names end as a SQLite database's or
/// its journals' do ([`SQLITE`], [`SQLITE_JOURNALS`]).
fn databases(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            iter::once("")
                .chain(SQLITE_JOURNALS.iter().copied())
                .any(|journal| name.ends_with(&format!("{SQLITE}{journal}")))
        })
        .map(|entry| entry.path())
        .collect()
}

/// `database`'s journals, there or not, if it's named as a database is.
fn journals(database: &Path) -> Vec<PathBuf> {
    let named = database
        .file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(SQLITE));
    if !named {
        return Vec::new();
    }
    SQLITE_JOURNALS
        .iter()
        .map(|journal| {
            let mut path = database.as_os_str().to_owned();
            path.push(journal);
            PathBuf::from(path)
        })
        .collect()
}

/// Builds a [`Reach`] rule by rule. A later rule for the same path wins.
struct Builder {
    harness: Harness,
    home: PathBuf,
    shown: Rules<Show>,
    editable: Rules<bool>,
    exceptions: Vec<PathBuf>,
    protected: Vec<PathBuf>,
}

impl Builder {
    fn new(home: &Path, harness: Harness) -> Self {
        Self {
            harness,
            home: home.to_owned(),
            shown: Rules::inheriting(Show::Omit, Show::inherited),
            editable: Rules::new(false),
            exceptions: Vec::new(),
            protected: Vec::new(),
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

    /// Shows `path` as `show` if it exists, and otherwise leaves out the
    /// path it would be, so its directory is built entry by entry and a
    /// sandbox that makes it makes it in a tmpfs of its own.
    fn cover(&mut self, path: &Path, show: Show) {
        if self.real(path).is_some() {
            self.show(path, show);
        } else if let Some(would_be) = self.would_be(path) {
            self.editable.set(&would_be, false);
            self.shown.set(would_be, Show::Omit);
        }
    }

    /// Shows each of `relative`, under the home directory, as `show`.
    fn relative(&mut self, relative: &[&str], show: Show) {
        for path in relative {
            let path = self.home.join(path);
            self.show(&path, show);
        }
    }

    /// Covers each of `relative`, under the home directory, as `show`.
    fn cover_relative(&mut self, relative: &[&str], show: Show) {
        for path in relative {
            let path = self.home.join(path);
            self.cover(&path, show);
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

    /// Where the first missing part of `path` would be: its nearest
    /// existing ancestor without links, and the next name on the way.
    fn would_be(&mut self, path: &Path) -> Option<PathBuf> {
        let mut missing = path;
        for ancestor in path.ancestors().skip(1) {
            if let Some(real) = self.real(ancestor) {
                return Some(real.join(missing.file_name()?));
            }
            missing = ancestor;
        }
        None
    }

    fn system(&mut self) {
        for path in PRIVATE_SYSTEM {
            self.shown.set(path, Show::Empty);
        }
        for path in SYSTEM.iter().chain(RUN_LINKS) {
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

    /// The user's tools are read-only. Their caches are shown under a layer
    /// of the sandbox's own, at Home access too, so nothing the sandbox
    /// writes there reaches a build outside it; a missing one can't be made.
    /// A `PATH` entry that holds the home directory itself, such as `/` or
    /// `~`, would show all of it, so it's left out.
    fn tools(&mut self, programs: &[PathBuf]) {
        self.relative(TOOLS, Show::Read);
        self.relative(PLATFORM_TOOLS, Show::Read);
        for program in programs.iter().filter(|program| program.is_absolute()) {
            if !self.holds_home(program) {
                self.show(program, Show::Read);
            }
        }
        self.cover_relative(CACHES, Show::Cache);
        self.cover_relative(PLATFORM_CACHES, Show::Cache);
    }

    /// Whether `path` is the home directory or holds it, links resolved.
    fn holds_home(&self, path: &Path) -> bool {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        fs::canonicalize(path)
            .is_ok_and(|real| home.starts_with(&real) || self.home.starts_with(&real))
    }

    /// Covers each entry of [`STARTUP`], and of this platform's own list,
    /// read-only wherever the home directory around it is writable: at Home
    /// access, or in a workspace directory that is the home directory or
    /// holds it. One that is itself a workspace directory stays writable;
    /// the user granted it.
    fn startup(&mut self, level: AccessLevel, places: &Places) {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        let roots: Vec<PathBuf> = workspace_roots(level, places)
            .filter_map(|root| fs::canonicalize(root).ok())
            .collect();
        for relative in STARTUP.iter().chain(PLATFORM_STARTUP) {
            let path = home.join(relative);
            let in_root = roots
                .iter()
                .any(|root| path != *root && path.starts_with(root));
            if level == AccessLevel::HomeAccess || in_root {
                self.cover(&self.home.join(relative), Show::Read);
            }
        }
    }

    /// Claude Code's own state is writable, its configuration read-only.
    /// What other sessions left, or what Claude Code reads back in sessions
    /// outside the sandbox, the sandbox gets fresh. Its login state comes in
    /// with the rest, from where it lies; the daemon never opens it.
    fn claude_state(&mut self, places: &Places) {
        let claude = self.home.join(".claude");
        self.show(&claude, Show::Write);
        for name in CLAUDE_CONFIGURATION {
            self.cover(&claude.join(name), Show::Read);
        }
        for name in CLAUDE_FRESH {
            self.cover(&claude.join(name), Show::Empty);
        }
        self.cover(&claude.join(CLAUDE_HISTORY), Show::Omit);
        self.transcripts(places);
        // It also lists the user's own MCP servers.
        self.show(&self.home.join(".claude.json"), Show::Read);
        // Claude Code's file tools have no business in either.
        for path in [claude, self.home.join(".claude.json")] {
            if let Some(real) = self.real(&path) {
                self.editable.set(real, false);
            }
        }
    }

    /// Codex's home is writable, its configuration read-only: Codex keeps
    /// its login, its threads' rollouts and its caches there, and the daemon
    /// never opens any of it. Claude Code's state is out of reach, at Home
    /// access too. The prompt history of every session is left out, as
    /// Claude Code's is, and so are every session's databases and logs: a
    /// sandboxed Codex keeps its own in [`Places::codex_state`].
    ///
    /// Every thread's rollout lies in `sessions`, so unlike Claude Code's
    /// transcripts a Codex Task can read the others'; Codex finds the one it
    /// resumes by its name, which no sandbox can give it alone.
    fn codex_state(&mut self, places: &Places) {
        self.relative(CLAUDE_STATE, Show::Omit);
        let codex = places
            .codex_home
            .clone()
            .filter(|path| path.is_absolute() && !self.holds_home(path))
            .unwrap_or_else(|| self.home.join(CODEX_HOME));
        self.show(&codex, Show::Write);
        for name in CODEX_CONFIGURATION {
            self.cover(&codex.join(name), Show::Read);
        }
        self.cover(&codex.join(CODEX_HISTORY), Show::Omit);
        let known = CODEX_DATABASES.iter().map(|name| codex.join(name));
        for database in known.chain(databases(&codex)) {
            for path in journals(&database).into_iter().chain([database]) {
                self.cover(&path, Show::Omit);
            }
        }
        // Its file tools have no business there.
        if let Some(real) = self.real(&codex) {
            self.editable.set(real, false);
        }
    }

    /// `~/.claude/projects` is fresh, except for the working directory's
    /// own entry, and the Task's session wherever an earlier working
    /// directory left it: the Scratch, the Project directory, the home
    /// directory or a Project the Task moved out of.
    ///
    /// Every Task that runs in a directory can write its entry, so another
    /// Task may have put a link where this Task's session would be. A link
    /// there is left out, so it can't make whatever it points at writable.
    fn transcripts(&mut self, places: &Places) {
        self.cover(&self.home.join(".claude/projects"), Show::Empty);
        let here = claude_projects_entry(&self.home, &places.working_directory);
        self.show(&here, Show::Write);
        let Some(session) = places.session.as_deref().filter(|id| is_session_id(id)) else {
            return;
        };
        let earlier = iter::once(&places.scratch)
            .chain(&places.project)
            .chain(iter::once(&places.home))
            .chain(&places.earlier);
        for directory in earlier {
            let entry = claude_projects_entry(&self.home, directory);
            if entry != here {
                for path in [entry.join(format!("{session}.jsonl")), entry.join(session)] {
                    let link = fs::symlink_metadata(&path)
                        .is_ok_and(|metadata| metadata.file_type().is_symlink());
                    if !link {
                        self.show(&path, Show::Write);
                    }
                }
            }
        }
    }

    fn workspace(&mut self, level: AccessLevel, places: &Places) {
        for path in workspace_roots(level, places) {
            self.show(&path, Show::Write);
            if let Some(real) = self.real(&path) {
                self.editable.set(real, true);
            }
        }
        // The next Task in the Project loads them, at Full access too.
        if let Some(project) = &places.project {
            for name in self.project_configuration() {
                self.cover(&project.join(name), Show::Read);
            }
        }
    }

    /// The entries at the top of a Project directory or a Scratch that
    /// configure this harness's next run: Claude Code's, and Codex's too for
    /// a Codex Task.
    fn project_configuration(&self) -> impl Iterator<Item = &'static str> + use<> {
        PROJECT_CONFIGURATION
            .iter()
            .chain(self.codex_project_configuration())
            .copied()
    }

    /// [`CODEX_PROJECT_CONFIGURATION`] for a Codex Task, and nothing for
    /// any other.
    fn codex_project_configuration(&self) -> &'static [&'static str] {
        if self.harness == Harness::Codex {
            CODEX_PROJECT_CONFIGURATION
        } else {
            &[]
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

    /// Protects the entries of [`PROTECTED`] at the top of each writable
    /// Folder and of the Project directory, a [`GIT`] there that's a file,
    /// and the Scratch's own Claude Code settings (and Codex's, for a Codex
    /// Task) and its [`ATTACHMENTS`], which the daemon makes before the
    /// sandbox starts.
    fn protect(&mut self, level: AccessLevel, places: &Places) {
        let folders = places.folders.iter().filter(|_| level.reaches_folders());
        for root in places.project.iter().chain(folders) {
            let Ok(root) = fs::canonicalize(root) else {
                continue;
            };
            let codex = self.codex_project_configuration();
            for relative in PROTECTED.iter().chain(codex) {
                self.protect_entry(root.join(relative));
            }
            let git = root.join(GIT);
            if fs::symlink_metadata(&git).is_ok_and(|metadata| metadata.is_file()) {
                self.protect_entry(git);
            }
        }
        if let Ok(scratch) = fs::canonicalize(&places.scratch) {
            for name in self.project_configuration().chain([ATTACHMENTS]) {
                self.protect_entry(scratch.join(name));
            }
        }
    }

    /// Binds `path` read-only over the rest. Only an entry that's there,
    /// with no link on the way from its root, can be bound over; and only
    /// one that's otherwise writable needs it.
    fn protect_entry(&mut self, path: PathBuf) {
        let unlinked = fs::canonicalize(&path).is_ok_and(|real| real == path);
        let writable = self.shown.get(&path) == Show::Write;
        if unlinked && writable && !self.protected.contains(&path) {
            self.editable.set(&path, false);
            self.protected.push(path);
        }
    }
}

#[cfg(test)]
mod tests;
