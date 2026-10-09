//! What an Access level reaches below Full access: which paths its sandbox
//! shows and how, which paths Claude Code's file tools may use, and which
//! hosts it may connect to (ADR 0004, ADR 0017, ADR 0018).
//!
//! Every level reads the system's programs and configuration, the user's
//! tools and settings, and writes caches, Claude Code's own state, the
//! Scratch and the Project directory. Folder access adds the Task's
//! Folders, Home access the whole home directory. No level sees secrets,
//! the daemon's own files, other Tasks' Scratch or other sessions'
//! transcripts, and no level can change what runs outside the sandbox
//! later: Claude Code's settings, hooks and plugins, the Project
//! directory's and Folders' configuration, shell startup files, autostart
//! entries and the user's programs stay read-only.

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use concierge_core::{AccessLevel, Grant, Grants};

use crate::config::Config;
use crate::lists::{
    CACHES, CLAUDE_CONFIGURATION, CLAUDE_FRESH, CLAUDE_HISTORY, GIT, PRIVATE_SYSTEM,
    PROJECT_CONFIGURATION, PROTECTED, RUN_LINKS, SECRETS, STARTUP, SYSTEM, TOOLS,
};
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::{Places, claude_projects_entry, is_session_id};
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

/// What Browser control reaches on top of the level's own hosts: the bridge
/// Claude in Chrome talks to (ADR 0022).
pub const BROWSER_CONTROL_HOSTS: [&str; 1] = ["bridge.claudeusercontent.com"];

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
        builder.claude_state(places);
        builder.startup(level, places);
        builder.relative(SECRETS, Show::Omit);
        for private in &places.private {
            builder.show(private, Show::Omit);
        }
        builder.workspace(level, places);
        builder.exceptions(config);
        builder.protect(level, places);
        Some(Self {
            level,
            shown: builder.shown,
            editable: builder.editable,
            exceptions: builder.exceptions,
            protected: builder.protected,
            network: network(level, config),
        })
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

    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only bubblewrap binds over the workspace so far")
    )]
    pub(crate) fn protected(&self) -> &[PathBuf] {
        &self.protected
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

/// The directories `level` writes whole: the Scratch, the Project directory
/// and, from Folder access, the Folders.
fn workspace_roots(level: AccessLevel, places: &Places) -> impl Iterator<Item = &PathBuf> {
    let folders = places
        .folders
        .iter()
        .filter(move |_| level.reaches_folders());
    iter::once(&places.scratch)
        .chain(&places.project)
        .chain(folders)
}

/// Builds a [`Reach`] rule by rule. A later rule for the same path wins.
struct Builder {
    home: PathBuf,
    shown: Rules<Show>,
    editable: Rules<bool>,
    exceptions: Vec<PathBuf>,
    protected: Vec<PathBuf>,
}

impl Builder {
    fn new(home: &Path) -> Self {
        Self {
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
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        for program in programs.iter().filter(|program| program.is_absolute()) {
            let holds_home = fs::canonicalize(program)
                .is_ok_and(|real| home.starts_with(&real) || self.home.starts_with(&real));
            if !holds_home {
                self.show(program, Show::Read);
            }
        }
        self.cover_relative(CACHES, Show::Cache);
    }

    /// Covers each entry of [`STARTUP`] read-only wherever the home
    /// directory around it is writable: at Home access, or in a workspace
    /// directory that is the home directory or holds it. One that is itself
    /// a workspace directory stays writable; the user granted it.
    fn startup(&mut self, level: AccessLevel, places: &Places) {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        let roots: Vec<PathBuf> = workspace_roots(level, places)
            .filter_map(|root| fs::canonicalize(root).ok())
            .collect();
        for relative in STARTUP {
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

    /// `~/.claude/projects` is fresh, except for the working directory's
    /// own entry, and the Task's session wherever an earlier working
    /// directory left it: the Scratch, the Project directory or the home
    /// directory.
    fn transcripts(&mut self, places: &Places) {
        self.cover(&self.home.join(".claude/projects"), Show::Empty);
        let here = claude_projects_entry(&self.home, &places.working_directory);
        self.show(&here, Show::Write);
        let Some(session) = places.session.as_deref().filter(|id| is_session_id(id)) else {
            return;
        };
        let earlier = iter::once(&places.scratch)
            .chain(&places.project)
            .chain(iter::once(&places.home));
        for directory in earlier {
            let entry = claude_projects_entry(&self.home, directory);
            if entry != here {
                self.show(&entry.join(format!("{session}.jsonl")), Show::Write);
                self.show(&entry.join(session), Show::Write);
            }
        }
    }

    fn workspace(&mut self, level: AccessLevel, places: &Places) {
        for path in workspace_roots(level, places) {
            self.show(path, Show::Write);
            if let Some(real) = self.real(path) {
                self.editable.set(real, true);
            }
        }
        // The next Task in the Project loads them, at Full access too.
        if let Some(project) = &places.project {
            for name in PROJECT_CONFIGURATION {
                self.cover(&project.join(name), Show::Read);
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

    /// Protects the entries of [`PROTECTED`] at the top of each writable
    /// Folder and of the Project directory, a [`GIT`] there that's a file,
    /// and the Scratch's own Claude Code settings, which the daemon makes
    /// before the sandbox starts.
    fn protect(&mut self, level: AccessLevel, places: &Places) {
        let folders = places.folders.iter().filter(|_| level.reaches_folders());
        for root in places.project.iter().chain(folders) {
            let Ok(root) = fs::canonicalize(root) else {
                continue;
            };
            for relative in PROTECTED {
                self.protect_entry(root.join(relative));
            }
            let git = root.join(GIT);
            if fs::symlink_metadata(&git).is_ok_and(|metadata| metadata.is_file()) {
                self.protect_entry(git);
            }
        }
        if let Ok(scratch) = fs::canonicalize(&places.scratch) {
            for name in PROJECT_CONFIGURATION {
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
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use concierge_core::{AccessLevel, Grant, Grants};
    use tempfile::TempDir;

    use super::{BROWSER_CONTROL_HOSTS, Reach, Show};
    use crate::config::Config;
    use crate::network::NetworkPolicy;
    use crate::places::{Places, claude_projects_entry};

    struct Fixture {
        _root: TempDir,
        home: PathBuf,
        project: PathBuf,
        folder: PathBuf,
    }

    impl Fixture {
        fn new(files: &[&str]) -> Self {
            let root = tempfile::tempdir().unwrap();
            let home = fs::canonicalize(root.path()).unwrap().join("home");
            for file in files {
                let path = home.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, "").unwrap();
            }
            for directory in ["project", "folder", "scratch"] {
                fs::create_dir_all(home.join(directory)).unwrap();
            }
            Self {
                project: home.join("project"),
                folder: home.join("folder"),
                home,
                _root: root,
            }
        }

        fn reach(&self, level: AccessLevel, session: Option<&str>) -> Reach {
            self.build(level, session, vec![self.folder.clone()])
        }

        fn reach_with(&self, level: AccessLevel, folders: Vec<PathBuf>) -> Reach {
            self.build(level, None, folders)
        }

        fn build(&self, level: AccessLevel, session: Option<&str>, folders: Vec<PathBuf>) -> Reach {
            let places = Places {
                home: self.home.clone(),
                scratch: self.home.join("scratch"),
                project: Some(self.project.clone()),
                folders,
                private: Vec::new(),
                programs: Vec::new(),
                working_directory: self.project.clone(),
                session: session.map(str::to_owned),
            };
            Reach::new(level, &places, &Config::default()).unwrap()
        }

        fn shown(&self, reach: &Reach, relative: &str) -> Show {
            reach.shown().get(&self.home.join(relative))
        }
    }

    #[test]
    fn of_nix_only_the_store_and_the_profiles_are_shown() {
        let home = Fixture::new(&[]);
        let reach = home.reach(AccessLevel::HomeAccess, None);

        assert_eq!(reach.shown().get(Path::new("/nix/store/x")), Show::Read);
        let socket = Path::new("/nix/var/nix/daemon-socket/socket");
        assert_eq!(reach.shown().get(socket), Show::Omit);
    }

    #[test]
    fn claude_code_keeps_its_configuration_and_gets_fresh_records() {
        let home = Fixture::new(&[
            ".claude/settings.json",
            ".claude/history.jsonl",
            ".claude/shell-snapshots/a.sh",
            ".claude/.credentials.json",
            ".claude/plugin-state/x",
        ]);
        let reach = home.reach(AccessLevel::Sandboxed, None);

        let cases = [
            (".claude/settings.json", Show::Read),
            (".claude/history.jsonl", Show::Omit),
            (".claude/shell-snapshots", Show::Empty),
            (".claude/shell-snapshots/a.sh", Show::Omit),
            (".claude/.credentials.json", Show::Write),
            (".claude/plugin-state/x", Show::Write),
            // Missing, so made in the sandbox's own tmpfs.
            (".claude/hooks", Show::Omit),
            (".claude/todos", Show::Omit),
        ];
        for (path, show) in cases {
            assert_eq!(home.shown(&reach, path), show, "{path}");
        }
    }

    #[test]
    fn only_the_working_directorys_entry_and_the_tasks_session_are_writable() {
        let session = "s-1";
        let home = Fixture::new(&[]);
        let entry = |directory: &Path| claude_projects_entry(&home.home, directory);
        let earlier = entry(&home.home);
        for path in [
            entry(&home.project).join("memory/MEMORY.md"),
            earlier.join(format!("{session}.jsonl")),
            earlier.join(format!("{session}/agent.jsonl")),
            earlier.join("someone-else.jsonl"),
        ] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let reach = home.reach(AccessLevel::FolderAccess, Some(session));
        let show = |path: PathBuf| reach.shown().get(&path);

        assert_eq!(show(entry(&home.project)), Show::Write);
        assert_eq!(show(earlier.join(format!("{session}.jsonl"))), Show::Write);
        assert_eq!(show(earlier.join(session)), Show::Write);
        assert_eq!(show(earlier.join("someone-else.jsonl")), Show::Omit);

        let unsafe_session = home.reach(AccessLevel::FolderAccess, Some("../x"));
        assert_eq!(
            unsafe_session
                .shown()
                .get(&earlier.join(format!("{session}.jsonl"))),
            Show::Omit
        );
    }

    #[test]
    fn the_project_directory_cannot_gain_configuration() {
        let home = Fixture::new(&["project/.claude/settings.json", "project/CLAUDE.md"]);
        let reach = home.reach(AccessLevel::Sandboxed, None);

        assert_eq!(home.shown(&reach, "project/CLAUDE.md"), Show::Write);
        assert_eq!(home.shown(&reach, "project/.claude"), Show::Read);
        assert_eq!(home.shown(&reach, "project/.mcp.json"), Show::Omit);
    }

    #[test]
    fn existing_unlinked_folder_configuration_is_protected_without_splitting_the_folder() {
        let home = Fixture::new(&[
            "folder/.git/hooks/pre-commit",
            "folder/.git/HEAD",
            "elsewhere/.envrc",
        ]);
        symlink(
            home.home.join("elsewhere/.envrc"),
            home.folder.join(".envrc"),
        )
        .unwrap();
        let reach = home.reach(AccessLevel::FolderAccess, None);

        assert_eq!(reach.protected(), [home.folder.join(".git/hooks")]);
        assert_eq!(home.shown(&reach, "folder/.git/hooks"), Show::Write);
        assert!(!reach.shown().has(&home.folder.join(".git/hooks")));
        assert!(!reach.editable().get(&home.folder.join(".git/hooks/x")));
        assert!(reach.editable().get(&home.folder.join(".git/HEAD")));

        let sandboxed = home.reach(AccessLevel::Sandboxed, None);
        assert!(sandboxed.protected().is_empty(), "the Folder isn't shown");
    }

    #[test]
    fn missing_startup_entries_cannot_be_made_at_home_access() {
        let home = Fixture::new(&[".config/app.conf", ".bashrc"]);
        let reach = home.reach(AccessLevel::HomeAccess, None);

        assert_eq!(home.shown(&reach, ".bashrc"), Show::Read);
        assert_eq!(home.shown(&reach, ".config/systemd"), Show::Omit);
        assert_eq!(
            home.shown(&reach, ".config/systemd/user/x.service"),
            Show::Omit
        );
        assert_eq!(home.shown(&reach, ".config/app.conf"), Show::Write);
    }

    #[test]
    fn caches_take_the_sandboxs_writes_in_a_layer_of_its_own_at_every_level() {
        let home = Fixture::new(&[".cargo/registry/src/x/build.rs", ".cache/nix/x"]);
        for level in [AccessLevel::Sandboxed, AccessLevel::HomeAccess] {
            let reach = home.reach(level, None);
            let build = home.home.join(".cargo/registry/src/x/build.rs");

            assert_eq!(reach.shown().get(&build), Show::Cache, "at {level}");
            assert_eq!(home.shown(&reach, ".cache/nix/x"), Show::Cache);
            assert_eq!(home.shown(&reach, ".cargo/bin"), Show::Read);
            assert!(!reach.editable().get(&build), "at {level}");
        }
        let whole = home.reach(AccessLevel::HomeAccess, None);
        assert_eq!(home.shown(&whole, "go"), Show::Omit, "a missing cache");
    }

    #[test]
    fn a_folder_that_is_the_home_directory_keeps_startup_files_read_only() {
        let home = Fixture::new(&[".bashrc", "Documents/report.txt"]);
        let reach = home.reach_with(AccessLevel::FolderAccess, vec![home.home.clone()]);

        assert_eq!(home.shown(&reach, ".bashrc"), Show::Read);
        assert_eq!(home.shown(&reach, ".config/systemd"), Show::Omit);
        assert_eq!(home.shown(&reach, "Documents/report.txt"), Show::Write);
        assert!(!reach.editable().get(&home.home.join(".bashrc")));

        let elsewhere = home.reach(AccessLevel::FolderAccess, None);
        assert_eq!(home.shown(&elsewhere, ".bashrc"), Show::Omit);
    }

    #[test]
    fn a_git_file_is_protected_and_a_git_directory_stays_writable() {
        let home = Fixture::new(&["folder/.git", "project/.git/HEAD"]);
        let reach = home.reach(AccessLevel::FolderAccess, None);

        assert_eq!(reach.protected(), [home.folder.join(".git")]);
        assert!(reach.editable().get(&home.project.join(".git/HEAD")));
    }

    #[test]
    fn the_scratchs_claude_code_settings_are_protected_without_splitting_it() {
        let home = Fixture::new(&["scratch/.mcp.json"]);
        let scratch = home.home.join("scratch");
        fs::create_dir(scratch.join(".claude")).unwrap();
        let reach = home.reach(AccessLevel::Sandboxed, None);

        assert_eq!(
            reach.protected(),
            [scratch.join(".claude"), scratch.join(".mcp.json")]
        );
        assert!(!reach.shown().has(&scratch.join(".claude")));
        assert!(!reach.editable().get(&scratch.join(".claude/settings.json")));
        assert!(reach.editable().get(&scratch.join("out.txt")));
    }

    #[test]
    fn browser_control_adds_the_bridge_to_a_folder_access_allowlist_and_nothing_else() {
        let home = Fixture::new(&[]);
        let bridge = BROWSER_CONTROL_HOSTS[0];
        let held: Grants = [Grant::BrowserControl].into_iter().collect();

        let without = home.reach(AccessLevel::FolderAccess, None);
        let with = home
            .reach(AccessLevel::FolderAccess, None)
            .with_grants(held);
        let off = home
            .reach(AccessLevel::FolderAccess, None)
            .with_grants(Grants::NONE);

        assert!(!without.network().allows(bridge));
        assert!(with.network().allows(bridge));
        assert!(with.network().allows("github.com"));
        assert!(!with.network().allows("example.com"));
        assert_eq!(off.network(), without.network());
    }

    #[test]
    fn a_sandboxed_reach_never_gains_the_bridge() {
        let home = Fixture::new(&[]);
        let held: Grants = [Grant::BrowserControl].into_iter().collect();

        let without = home.reach(AccessLevel::Sandboxed, None);
        let with = home.reach(AccessLevel::Sandboxed, None).with_grants(held);

        assert!(!with.network().allows(BROWSER_CONTROL_HOSTS[0]));
        assert_eq!(with.network(), without.network());
    }

    #[test]
    fn a_level_with_open_network_keeps_it_when_a_grant_is_held() {
        let home = Fixture::new(&[]);
        let held: Grants = [Grant::BrowserControl].into_iter().collect();

        let reach = home.reach(AccessLevel::HomeAccess, None).with_grants(held);

        assert_eq!(reach.network(), &NetworkPolicy::Open);
    }
}
