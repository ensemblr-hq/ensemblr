//! What an Access level reaches below Full access: which paths its sandbox
//! shows and how, which paths Claude Code's file tools may use, and which
//! hosts it may connect to (ADR 0004, ADR 0017, ADR 0018).
//!
//! Every level reads the system's programs and configuration, the user's
//! tools and settings, and writes caches, the Task's harness's own state
//! (Claude Code's, or Codex's home, ADR 0087; Pi's login and session,
//! ADR 0089), the Scratch and the Project directory. Folder access adds the Task's
//! Folders, Home access the whole home directory. A Harness installed with npm
//! also reads the `node_modules` around it (ADR 0298), and a program installed
//! with Homebrew the parts of its prefix (ADR 0311). No level sees secrets,
//! the daemon's own files, other Tasks' Scratch or other sessions'
//! transcripts, and no level can change what runs outside the sandbox
//! later: Claude Code's settings, hooks and plugins, the Project
//! directory's and Folders' configuration, shell startup files, autostart
//! entries and the user's programs stay read-only.
//!
//! A read-only Folder is shown read-only at every level that reaches
//! Folders, Full access included, where it is the only thing a sandbox
//! keeps from the Task (ADR 0093). What the Task needs to write inside one
//! stays writable: the harness's state, the Scratch, the Project
//! directory, the Memory and the writable Folders in it.

use std::collections::BTreeSet;
use std::fs;
use std::iter;
use std::mem;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Grant, Grants, Harness};

use crate::config::Config;
use crate::lists::{
    CACHES, CLAUDE_STATE, CODEX_PROJECT_CONFIGURATION, MUSE_PROJECT_CONFIGURATION,
    MUSE_PROJECT_HOOKS, PI_PROJECT_CONFIGURATION, PLATFORM_CACHES, PLATFORM_SECRETS,
    PLATFORM_STARTUP, PLATFORM_TOOLS, PRIVATE_SYSTEM, PROJECT_CONFIGURATION, RUN_LINKS, SECRETS,
    STARTUP, SYSTEM, TOOLS,
};
use crate::network::{HostPattern, NetworkPolicy};
use crate::places::{Places, holds_home};
use crate::sandbox::PROXY_PORT;
use crate::tree::{self, Entry, Rules};
use harnesses::listed_folders;

mod claude;
mod harnesses;
mod hosts;
mod packages;
mod read_only;
mod roots;
mod whole;

use hosts::network;
pub(crate) use hosts::{BROWSER_CONTROL_HOSTS, CLAUDE_TELEMETRY_HOSTS};
pub use hosts::{CLAUDE_HOSTS, FOLDER_ACCESS_HOSTS};
use roots::workspace_roots;
pub use roots::{Root, RootKind};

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

/// What a Task at an Access level below Full access reaches, or at Full
/// access with read-only Folders, what its sandbox keeps from it.
#[derive(Debug, Clone)]
pub struct Reach {
    level: AccessLevel,
    /// The harness the Task runs on.
    harness: Harness,
    /// The user's home directory, links resolved.
    home: PathBuf,
    /// How the OS sandbox shows each path.
    shown: Rules<Show>,
    /// Required writable state blocked by a mandatory root; preparation fails.
    pub(crate) required_read_only: Option<PathBuf>,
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
    /// Read-only Folders that were writable, links resolved, in path order:
    /// at Full access every one. Each is in [`Reach::shown`] as
    /// [`Show::Read`], with the rules under it, but a sandbox that mounts
    /// what it shows builds it apart from what's around it, so a writable
    /// home directory or Folder around it stays whole (ADR 0018,
    /// ADR 0093).
    read_only: Vec<PathBuf>,
    /// The writable directories a program in the sandbox makes and removes
    /// itself, such as Pi's locks.
    rooms: Vec<PathBuf>,
    /// Folders a sandbox lists but doesn't read what is in them: those above
    /// a Muse Task's working directory.
    listed: Vec<PathBuf>,
    /// A Muse Task's own data folder below Full access, where
    /// [`Sandbox::prepare`](crate::Sandbox::prepare) makes what the Task
    /// mustn't write.
    muse_data: Option<PathBuf>,
    /// The Project hooks hidden from a Muse Task inside a protected entry,
    /// which a sandbox that mounts what it shows has to hide again over it.
    blanked: Option<PathBuf>,
    /// At Full access, the folder around the data folders of Muse's Tasks,
    /// which a Muse Task's sandbox hides, and the Task's own in it. Below
    /// Full access the rules say the same.
    set_apart: Option<(PathBuf, PathBuf)>,
    /// What a sandbox that mounts what it shows lays over the directories it
    /// binds whole ([`Builder::laid_over`]). None at Full access.
    laid_over: Vec<PathBuf>,
    /// The directories a sandbox that mounts what it shows builds entry by
    /// entry and seals. None at Full access.
    sealed: Vec<PathBuf>,
    network: NetworkPolicy,
    /// Hosts a Task's Connectors reach on one port each, past an
    /// allowlist's own hosts and ports.
    connector_hosts: Vec<(HostPattern, u16)>,
    /// The ports on this machine's `127.0.0.1` the sandbox forwards.
    ports: Vec<u16>,
}

impl Reach {
    /// What `level` reaches on this machine. At Full access, which has no
    /// sandbox, `None`, unless [`Places::read_only`] names a Folder that
    /// exists: then a reach that keeps everything as Full access has it,
    /// the user's whole file system readable and writable and the network
    /// open with no proxy, but those Folders, which are read-only
    /// (ADR 0093).
    ///
    /// It looks at the file system: what exists, what's a link, and the
    /// entries of each Claude Code home.
    #[must_use]
    pub fn new(level: AccessLevel, places: &Places, config: &Config) -> Option<Self> {
        if level == AccessLevel::FullAccess {
            Self::full(places)
        } else {
            Some(Self::build(level, places, config))
        }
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

    /// The reach of a sandbox for a Task in `places` at `level`, with the
    /// MCP servers' exceptions of `config`. Its rules go on in an order
    /// where a later one for the same path wins.
    ///
    /// The Harness's own state goes on after the secrets, which hold `~/.codex`
    /// and `~/.pi` out of every other Task's reach and may be where a Claude
    /// Code home moved to; Codex's and Pi's state are in the daemon's data
    /// directory, like the Scratch. What is read only and
    /// protected goes on last, so it wins over the home directory, the
    /// workspace and the exceptions.
    fn build(level: AccessLevel, places: &Places, config: &Config) -> Self {
        let mut builder = Builder::new(&places.home);
        builder.system();
        builder.home(level);
        builder.tools(&places.programs);
        let written = builder.written_roots(level, places, config);
        builder.startup(level, &written);
        builder.relative(SECRETS, Show::Omit);
        builder.relative(PLATFORM_SECRETS, Show::Omit);
        match places.harness {
            Harness::ClaudeCode => builder.claude_state(places),
            Harness::Codex => builder.codex_state(places),
            Harness::Pi => builder.pi_state(places),
            Harness::Muse => builder.muse_state(places),
        }
        builder.hide_other_homes(places);
        for private in &places.private {
            builder.show(private, Show::Omit);
        }
        builder.keep_hidden();
        builder.keep_linked_tools_hidden(&places.programs);
        match (places.harness, &places.codex_state, &places.pi_extension) {
            (Harness::Codex, Some(state), _) if unlinked(state) => {
                builder.show(state, Show::Write);
            }
            (Harness::Pi, _, Some(extension)) => builder.show(extension, Show::Read),
            (Harness::Muse, ..) => builder.muse_task_data(places),
            _ => {}
        }
        builder.knowledge(places);
        builder.packages(places.harness_program.as_deref());
        builder.homebrew(&places.programs, &written);
        builder.workspace(level, places);
        if places.harness == Harness::ClaudeCode {
            builder.close_to_file_tools(places);
        }
        builder.exceptions(places, config);
        builder.read_only(level, places);
        builder.protect(level, places);
        let blanked = (places.harness == Harness::Muse)
            .then(|| builder.hide_project_hooks(&places.working_directory))
            .flatten();
        let (laid_over, sealed) = builder.laid_over(level, places);
        Self {
            level,
            harness: places.harness,
            home: fs::canonicalize(&places.home).unwrap_or_else(|_| places.home.clone()),
            required_read_only: builder.mandatory_state_conflict(places),
            laid_over,
            sealed,
            shown: builder.shown,
            editable: builder.editable,
            exceptions: builder.exceptions,
            protected: builder.protected,
            read_only: builder.read_only,
            rooms: builder.rooms,
            listed: listed_folders(places),
            muse_data: places
                .muse_data
                .clone()
                .filter(|own| places.harness == Harness::Muse && unlinked(own)),
            set_apart: None,
            blanked,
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
    /// and are left out. A Full access reach, whose network is the
    /// machine's own, stays as it is.
    #[must_use]
    pub fn with_connectors(self, hosts: Vec<(HostPattern, u16)>, ports: Vec<u16>) -> Self {
        if self.level == AccessLevel::FullAccess {
            return self;
        }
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

    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only Seatbelt takes the read-only Folders alone")
    )]
    pub(crate) fn read_only(&self) -> &[PathBuf] {
        &self.read_only
    }

    /// The writable directories a program in the sandbox makes and removes
    /// itself.
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "bubblewrap keeps nothing in place by name")
    )]
    pub(crate) fn rooms(&self) -> &[PathBuf] {
        &self.rooms
    }

    /// The folders the sandbox lists without reading what is in them.
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "bubblewrap lists the folders it makes")
    )]
    pub(crate) fn listed(&self) -> &[PathBuf] {
        &self.listed
    }

    /// The file [`Reach::protected`] binds that the sandbox hides all the
    /// same, if there is one.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "Seatbelt's deny holds under a protected entry")
    )]
    pub(crate) fn blanked(&self) -> Option<&Path> {
        self.blanked.as_deref()
    }

    /// [`Places::muse_data`], for a Muse Task below Full access whose folder
    /// is there with no link on its way.
    pub(crate) fn muse_data(&self) -> Option<&Path> {
        self.muse_data.as_deref()
    }

    /// The folder hidden from a Muse Task at Full access, and the Task's own
    /// in it.
    pub(crate) fn set_apart(&self) -> Option<(&Path, &Path)> {
        self.set_apart
            .as_ref()
            .map(|(around, own)| (around.as_path(), own.as_path()))
    }

    /// What a sandbox that mounts what it shows builds apart from what's
    /// around it: [`Reach::read_only`] and what it lays over a directory it
    /// binds whole, in path order, each once.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "only bubblewrap mounts what it shows")
    )]
    pub(crate) fn layered(&self) -> Vec<PathBuf> {
        let paths: BTreeSet<&PathBuf> = self.read_only.iter().chain(&self.laid_over).collect();
        paths.into_iter().cloned().collect()
    }

    /// What a sandbox that mounts what it shows seals once everything is in
    /// it ([`Builder::laid_over`]).
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "only bubblewrap seals what it builds")
    )]
    pub(crate) fn sealed(&self) -> &[PathBuf] {
        &self.sealed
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

/// The entries at the top of a Project directory or a Scratch that
/// configure the next run of any harness: Claude Code's, Codex's, Pi's and
/// Muse's.
/// A Task protects all of them, so one on a harness can't plant what a
/// later Task on another loads, at Full access too.
fn project_configuration() -> impl Iterator<Item = &'static str> {
    PROJECT_CONFIGURATION
        .iter()
        .chain(CODEX_PROJECT_CONFIGURATION)
        .chain(PI_PROJECT_CONFIGURATION)
        .chain(MUSE_PROJECT_CONFIGURATION)
        .copied()
}

/// Builds a [`Reach`] rule by rule. A later rule for the same path wins.
struct Builder {
    home: PathBuf,
    shown: Rules<Show>,
    editable: Rules<bool>,
    exceptions: Vec<PathBuf>,
    protected: Vec<PathBuf>,
    /// Read-only Folders that were writable before [`Builder::read_only`],
    /// in path order.
    read_only: Vec<PathBuf>,
    /// What [`Builder::cover`] showed, links resolved, for
    /// [`Builder::keep_hidden`].
    covered: Vec<PathBuf>,
    /// What [`Builder::room`] showed, for [`Reach::rooms`].
    rooms: Vec<PathBuf>,
}

impl Builder {
    /// A builder for the Task whose home directory is `home`, which shows
    /// nothing until a rule is added.
    fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            shown: Rules::inheriting(Show::Omit, Show::inherited),
            editable: Rules::new(false),
            exceptions: Vec::new(),
            protected: Vec::new(),
            read_only: Vec::new(),
            covered: Vec::new(),
            rooms: Vec::new(),
        }
    }

    /// Hides the hooks of the Project in `directory` from a Muse Task, there
    /// or not. Returns their file where a protected entry holds it.
    fn hide_project_hooks(&mut self, directory: &Path) -> Option<PathBuf> {
        let hooks = directory.join(MUSE_PROJECT_HOOKS);
        self.cover(&hooks, Show::Omit);
        self.real(&hooks).filter(|real| {
            real.is_file() && self.protected.iter().any(|entry| real.starts_with(entry))
        })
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
    ///
    /// A cover protects a path and never opens one. Where `path` is a link to
    /// what a rule hides, or to the home directory or above it, the target
    /// stays as it was. A rule that hides it later is
    /// [`Builder::keep_hidden`]'s to see to. A [`Show::Cache`] may lead into
    /// a private system directory, but not to the whole of one.
    fn cover(&mut self, path: &Path, show: Show) {
        if let Some(real) = self.real(path) {
            let cache = show == Show::Cache;
            if matches!(show, Show::Omit | Show::Empty) {
                self.show(path, show);
            } else if !(self.hides(&real, cache)
                || cache && private_system(&real)
                || self.holds_home(path))
            {
                self.show(path, show);
                self.covered.push(real);
            }
        } else if let Some(would_be) = self.would_be(path) {
            self.editable.set(&would_be, false);
            self.shown.set(would_be, Show::Omit);
        }
    }

    /// Takes back each [`Builder::cover`] whose target a later rule for a
    /// directory around it hid, since the cover's deeper rule would keep it
    /// open. A path that a later rule hides itself keeps that rule. Call it
    /// once everything hidden on purpose is, and before the Task's own
    /// directories are shown.
    ///
    /// A directory is judged before what is below it: a cover still standing
    /// above another would pass for a parent that shows.
    fn keep_hidden(&mut self) {
        let mut covered = mem::take(&mut self.covered);
        covered.sort();
        for path in covered {
            let show = self.shown.get(&path);
            let hidden = matches!(show, Show::Omit | Show::Empty);
            let cache = show == Show::Cache;
            if !hidden
                && path
                    .parent()
                    .is_some_and(|parent| self.hides(parent, cache))
            {
                self.shown.remove(&path);
            }
        }
    }

    /// Whether a rule keeps `path` out. A private system directory counts as
    /// open only while its rule is still [`Show::Empty`]: a later one hid it on
    /// purpose. One that holds the home directory hides nothing of the user's.
    /// For what is the user's own (`own`), one of the home's caches or a
    /// program's packages, none does: what the user keeps below one is theirs,
    /// while what a cloned repository links there isn't.
    fn hides(&self, path: &Path, own: bool) -> bool {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        self.shown.rule_over(path).is_some_and(|(rule, show)| {
            let open =
                show == Show::Empty && private_system(rule) && (own || home.starts_with(rule));
            matches!(show, Show::Omit | Show::Empty) && !open
        })
    }

    /// Covers each of `names` in `directory` as `show`.
    fn cover_in(&mut self, directory: &Path, names: &[&str], show: Show) {
        for name in names {
            self.cover(&directory.join(name), show);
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
                if matches!(tree::entry(ancestor), Some(Entry::Link(_))) {
                    self.show_link(ancestor);
                }
            }
        }
        Some(real)
    }

    /// Shows the link at `path`, unless a rule names it already. Seatbelt
    /// decides by where a link really is, so on macOS it is also shown with
    /// the links above it resolved: there `/run/current-system` is
    /// `/private/var/run/current-system`, as `/run` is a link too.
    fn show_link(&mut self, path: &Path) {
        let resolved = path
            .parent()
            .zip(path.file_name())
            .filter(|_| cfg!(target_os = "macos"))
            .and_then(|(parent, name)| Some(fs::canonicalize(parent).ok()?.join(name)));
        for link in [Some(path.to_owned()), resolved].into_iter().flatten() {
            if !self.shown.has(&link) {
                self.shown.set(link, Show::Read);
            }
        }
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
    /// A tool directory or `PATH` entry that holds the home directory itself,
    /// such as `/`, `~` or a link to either, would show all of it, so it's
    /// left out.
    fn tools(&mut self, programs: &[PathBuf]) {
        for path in self.tool_paths(programs) {
            if !self.holds_home(&path) {
                self.show(&path, Show::Read);
            }
        }
        self.cover_relative(CACHES, Show::Cache);
        self.cover_relative(PLATFORM_CACHES, Show::Cache);
    }

    /// The tool directories under the home directory, there or not, and the
    /// `PATH` entries in `programs`.
    fn tool_paths(&self, programs: &[PathBuf]) -> Vec<PathBuf> {
        TOOLS
            .iter()
            .chain(PLATFORM_TOOLS)
            .map(|relative| self.home.join(relative))
            .chain(programs.iter().filter(|path| path.is_absolute()).cloned())
            .collect()
    }

    /// Whether `path` is a link, or leads through one, into what no level
    /// below Full access shows: a secret, another program's state or the
    /// daemon's own files, or else holds the home directory. A Task that
    /// could write around `path` may have put the link there, so it isn't
    /// followed. A link the user made elsewhere is, and so is one in a hidden
    /// entry `path` names itself ([`Builder::linked_into`]). `places` names
    /// the daemon's own files.
    fn leads_into_hidden(&self, path: &Path, places: &Places) -> bool {
        let Ok(real) = fs::canonicalize(path) else {
            return false;
        };
        if real == path {
            return false;
        }
        let entries = SECRETS.iter().chain(PLATFORM_SECRETS).chain(CLAUDE_STATE);
        self.holds_home(path)
            || self.linked_into(path, &real, entries)
            || places
                .private
                .iter()
                .any(|hidden| hidden != path && lies_in(&real, hidden))
    }

    /// Whether `real`, where `path` leads, lies in one of `entries` of the
    /// home directory that `path` isn't under by name, with the home
    /// directory's links resolved or not. Naming a path under an entry asks
    /// for what is there, also where the user linked the entry elsewhere.
    fn linked_into<'a>(
        &self,
        path: &Path,
        real: &Path,
        entries: impl IntoIterator<Item = &'a &'a str>,
    ) -> bool {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        entries.into_iter().any(|relative| {
            let named = [&self.home, &home]
                .into_iter()
                .any(|home| path.starts_with(home.join(relative)));
            !named && lies_in(real, &home.join(relative))
        })
    }

    /// Whether a link at `path`, or on the way to it, leads into one of
    /// [`STARTUP`] or of this platform's own list, which a Task could use to
    /// have an exception write what runs outside the sandbox.
    fn leads_into_startup(&self, path: &Path) -> bool {
        fs::canonicalize(path).is_ok_and(|real| {
            real != path && self.linked_into(path, &real, STARTUP.iter().chain(PLATFORM_STARTUP))
        })
    }

    /// Takes back what a link at `~/.config`, a tool directory or a `PATH`
    /// entry in `programs` led to inside something hidden on purpose. A Task
    /// can plant a link where one of them is missing, and its rule, the deeper
    /// one, would open a secret. Call it once everything hidden is.
    fn keep_linked_tools_hidden(&mut self, programs: &[PathBuf]) {
        let mut paths = self.tool_paths(programs);
        paths.push(self.home.join(".config"));
        for path in paths {
            let Ok(real) = fs::canonicalize(&path) else {
                continue;
            };
            let hidden = real.parent().is_some_and(|around| self.hides(around, true));
            if real != path && hidden {
                self.shown.remove(&real);
            }
        }
    }

    /// Whether `path` is the home directory or holds it, links resolved.
    fn holds_home(&self, path: &Path) -> bool {
        holds_home(&self.home, path)
    }

    /// Covers each entry of [`STARTUP`], and of this platform's own list,
    /// read-only wherever the home directory around it is writable: at Home
    /// access, or in a directory of `written` ([`Builder::written_roots`]) that is the
    /// home directory or holds it. One that is itself such a directory stays
    /// writable; the user granted it.
    fn startup(&mut self, level: AccessLevel, written: &[PathBuf]) {
        let home = fs::canonicalize(&self.home).unwrap_or_else(|_| self.home.clone());
        for relative in STARTUP.iter().chain(PLATFORM_STARTUP) {
            let path = home.join(relative);
            let in_root = written
                .iter()
                .any(|root| path != *root && path.starts_with(root));
            if level == AccessLevel::HomeAccess || in_root {
                self.cover(&self.home.join(relative), Show::Read);
            }
        }
    }

    /// The Task's own Project's Memory, writable, and Concierge Skills,
    /// read-only, whatever the Harness (ADR 0090). Both are in the daemon's
    /// data directory, which hides every other Project's Memory.
    ///
    /// Only the Memory directory itself is shown: a link a Task left in its
    /// place would hand the next Task wherever it points.
    fn knowledge(&mut self, places: &Places) {
        if let Some(memory) = places.memory.as_deref().filter(|memory| unlinked(memory)) {
            self.show(memory, Show::Write);
            self.editable.set(memory, true);
        }
        if let Some(skills) = &places.skills {
            self.show(skills, Show::Read);
        }
    }

    /// Shows the Scratch, the Project directory and the Folders of a Task at
    /// `level` writable, those of them the sandbox follows
    /// ([`Builder::follows_root`]). In the Project directory only a
    /// configuration entry that is a link or missing is covered:
    /// [`Builder::protect`] binds what is there over it, so it stays one. The
    /// next Task in the Project loads them, at Full access too.
    fn workspace(&mut self, level: AccessLevel, places: &Places) {
        for path in workspace_roots(level, places) {
            if !self.follows_root(&path, places) {
                continue;
            }
            self.show(&path, Show::Write);
            if let Some(real) = self.real(&path) {
                self.editable.set(real, true);
            }
        }
        if let Some(project) = &places.project {
            for name in project_configuration() {
                let entry = project.join(name);
                if matches!(tree::entry(&entry), None | Some(Entry::Link(_))) {
                    self.cover(&entry, Show::Read);
                }
            }
        }
    }

    /// Shows what the MCP servers' exceptions in `config` name, those of them
    /// the sandbox follows ([`Builder::follows_exception`]).
    fn exceptions(&mut self, places: &Places, config: &Config) {
        for server in &config.servers {
            let paths = server
                .read
                .iter()
                .map(|path| (path, Show::Read))
                .chain(server.write.iter().map(|path| (path, Show::Write)));
            for (path, show) in paths {
                if !self.follows_exception(path, places) {
                    continue;
                }
                self.show(path, show);
                if let Some(real) = self.real(path) {
                    self.editable.set(&real, false);
                    self.exceptions.push(real);
                }
            }
        }
    }
}

/// Whether `real`, a path without links, is `place` or lies under it, with
/// `place`'s links resolved where it is there.
fn lies_in(real: &Path, place: &Path) -> bool {
    fs::canonicalize(place)
        .map_or_else(|_| real.starts_with(place), |place| real.starts_with(place))
}

/// Whether `path` is there, is no link and has none on its way.
fn unlinked(path: &Path) -> bool {
    fs::canonicalize(path).is_ok_and(|real| real == path)
}

/// Whether `path` itself is a link.
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

/// Whether `path` is one of the [`PRIVATE_SYSTEM`] directories itself.
fn private_system(path: &Path) -> bool {
    PRIVATE_SYSTEM
        .iter()
        .any(|directory| path == Path::new(directory))
}

#[cfg(test)]
mod tests;
