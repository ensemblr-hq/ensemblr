//! Where Codex, Pi and Muse keep their state, as a Task on each reaches it
//! (ADR 0087, ADR 0089), and what a home two Harnesses share keeps
//! (ADR 0301). Claude Code's is in `claude`.

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use ensemblr_base::Harness;

use super::{Builder, Show, is_link, unlinked};
use crate::lists::{
    CLAUDE_CREDENTIALS, CLAUDE_HOME, CLAUDE_STATE, CODEX_CONFIGURATION, CODEX_DATABASES,
    CODEX_HISTORY, CODEX_HOME, MUSE_CONFIG, MUSE_CONFIGURATION, MUSE_DATA, MUSE_REGISTRY,
    MUSE_SKILL_HOMES, MUSE_SKILLS, MUSE_SUPPORT, PI_HOME, PI_LOCKS, PI_SESSIONS, SQLITE,
    SQLITE_JOURNALS,
};
use crate::places::{Places, holds_home, moved};

impl Builder {
    /// Codex's home is writable, its configuration read-only: Codex keeps
    /// its login, its threads' rollouts and its caches there, and the daemon
    /// never opens any of it. Claude Code's state is out of reach, at Home
    /// access too. The prompt history of every session is left out, as
    /// Claude Code's is, and so are every session's databases and logs: a
    /// sandboxed Codex keeps its own in [`Places::codex_state`].
    ///
    /// Every thread's rollout lies in `sessions`, so unlike Claude Code's
    /// transcripts a Codex Task can read the others'; Codex finds the one it
    /// resumes by its name, which no sandbox can give it alone. Claude
    /// Code's file tools have no business in Codex's home, so it is never
    /// theirs to edit.
    pub(super) fn codex_state(&mut self, places: &Places) {
        self.relative(CLAUDE_STATE, Show::Omit);
        let codex = self.codex_home(places);
        if self.home_leads_into_hidden(&codex, CODEX_HOME, places) {
            return;
        }
        self.show(&codex, Show::Write);
        self.guard_codex(&codex);
        if let Some(real) = self.real(&codex) {
            self.editable.set(real, false);
        }
        self.guard_shared(&codex, places);
    }

    /// Covers what configures Codex in the home at `codex`, and what its
    /// sessions left there.
    fn guard_codex(&mut self, codex: &Path) {
        self.cover_in(codex, CODEX_CONFIGURATION, Show::Read);
        self.cover(&codex.join(CODEX_HISTORY), Show::Omit);
        let known = CODEX_DATABASES.iter().map(|name| codex.join(name));
        for database in known.chain(databases(codex)) {
            for path in journals(&database).into_iter().chain([database]) {
                self.cover(&path, Show::Omit);
            }
        }
    }

    /// Keeps what each other Harness configures in `own`, the home the Task
    /// writes, when a variable made it that Harness's home too.
    ///
    /// A Claude Code Task in Pi's home only reads it, but for its transcript
    /// and its sign-in's file: Pi's packages name their own settings files,
    /// so no list holds them. Codex and Muse are checked against `~/.claude`
    /// as well as a moved home. No other Harness writes what configures Muse
    /// in a home that is Muse's too.
    pub(super) fn guard_shared(&mut self, own: &Path, places: &Places) {
        let Ok(own) = fs::canonicalize(own) else {
            return;
        };
        let is_own = |home: PathBuf| fs::canonicalize(home).is_ok_and(|home| home == own);
        if places.harness != Harness::Muse && is_own(self.muse_config(places)) {
            self.cover_in(&own, MUSE_CONFIGURATION, Show::Read);
        }
        match places.harness {
            Harness::ClaudeCode => {
                if is_own(self.codex_home(places)) {
                    self.guard_codex(&own);
                }
                if is_own(self.pi_home(places)) {
                    self.show(&own, Show::Read);
                    self.show(&own.join(CLAUDE_CREDENTIALS), Show::Write);
                }
            }
            Harness::Codex => {
                let claude = [self.home.join(CLAUDE_HOME), self.claude_home(places)];
                if claude.into_iter().any(is_own) {
                    self.guard_claude(&own);
                }
            }
            Harness::Muse => {
                if is_own(self.codex_home(places)) {
                    self.guard_codex(&own);
                }
                let claude = [self.home.join(CLAUDE_HOME), self.claude_home(places)];
                if claude.into_iter().any(is_own) {
                    self.guard_claude(&own);
                }
            }
            Harness::Pi => {}
        }
    }

    /// The homes of the Task's own Harness that the Task in `places` writes:
    /// `~/.claude` and the home `CLAUDE_CONFIG_DIR` moved, or Codex's home or
    /// Muse's configuration folder, moved or not. Pi's stays read-only, and
    /// one that leads into what is hidden or into a startup place isn't shown.
    ///
    /// The default home counts too: the user may have linked it to a
    /// directory around the startup places, such as `~/.config`. A moved
    /// Codex home leaves `~/.codex` among the secrets, so it isn't listed.
    pub(super) fn written_homes(&self, places: &Places) -> Vec<PathBuf> {
        let (homes, default) = match places.harness {
            Harness::ClaudeCode => (
                [
                    Some(self.home.join(CLAUDE_HOME)),
                    moved(&places.home, places.claude_home.as_deref()).map(Path::to_owned),
                ],
                CLAUDE_HOME,
            ),
            Harness::Codex => ([Some(self.codex_home(places)), None], CODEX_HOME),
            Harness::Muse => ([Some(self.muse_config(places)), None], MUSE_CONFIG),
            Harness::Pi => return Vec::new(),
        };
        homes
            .into_iter()
            .flatten()
            .filter(|home| !self.home_leads_into_hidden(home, default, places))
            .collect()
    }

    /// Whether a Harness's home at `moved` may not be shown: a link leads it
    /// into what is hidden ([`Builder::leads_into_hidden`], for `places`) or
    /// into a startup place ([`Builder::leads_into_startup`]). One that leads
    /// where `default` under the home directory does is judged as `default`,
    /// which names its own hidden entry.
    pub(super) fn home_leads_into_hidden(
        &self,
        moved: &Path,
        default: &str,
        places: &Places,
    ) -> bool {
        let default = self.home.join(default);
        let to_default = fs::canonicalize(moved)
            .is_ok_and(|real| fs::canonicalize(&default).is_ok_and(|default| default == real));
        let judged = if to_default { &default } else { moved };
        self.leads_into_hidden(judged, places) || self.leads_into_startup(judged)
    }

    /// Hides the homes of the Harnesses the Task doesn't run on, wherever
    /// `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `PI_CODING_AGENT_DIR`,
    /// `XDG_CONFIG_HOME` or `XDG_DATA_HOME` put them, since each holds a
    /// sign-in. The Task's own home is left as it was, also where another
    /// Harness shares it or has a directory around it. Call it after the
    /// Task's own Harness's state.
    pub(super) fn hide_other_homes(&mut self, places: &Places) {
        let homes = [
            (
                Harness::ClaudeCode,
                self.hidden_home(places.claude_home.as_deref(), CLAUDE_HOME),
            ),
            (
                Harness::Codex,
                self.hidden_home(places.codex_home.as_deref(), CODEX_HOME),
            ),
            (
                Harness::Pi,
                self.hidden_home(places.pi_home.as_deref(), PI_HOME),
            ),
            (
                Harness::Muse,
                self.hidden_home(places.muse_config.as_deref(), MUSE_CONFIG),
            ),
            (
                Harness::Muse,
                self.hidden_home(places.muse_user_data.as_deref(), MUSE_DATA),
            ),
        ];
        let own = match places.harness {
            Harness::ClaudeCode => self.claude_home(places),
            Harness::Codex => self.codex_home(places),
            Harness::Pi => self.pi_home(places),
            Harness::Muse => self.muse_config(places),
        };
        let own = self
            .real(&own)
            .map(|home| (self.shown.get(&home), self.editable.get(&home), home));
        for (_, other) in homes
            .into_iter()
            .filter(|(harness, _)| *harness != places.harness)
        {
            let Some(other) = self.real(&other) else {
                continue;
            };
            if own.as_ref().is_some_and(|(.., home)| *home == other) {
                continue;
            }
            self.show(&other, Show::Omit);
            if let Some((shown, editable, home)) = &own
                && home.starts_with(&other)
            {
                self.shown.set(home, *shown);
                self.editable.set(home, *editable);
            }
        }
    }

    /// Returns the home from `value` to hide, or `default` under the user's
    /// home. Startup and secret destinations must stay hidden even when they
    /// cannot grant the owning Harness access; ancestors of the user's home
    /// and relative paths are ignored.
    fn hidden_home(&self, value: Option<&Path>, default: &str) -> PathBuf {
        value
            .filter(|path| path.is_absolute() && !self.holds_home(path))
            .map_or_else(|| self.home.join(default), Path::to_owned)
    }

    /// Where Claude Code keeps its state: [`Places::claude_home`] as
    /// [`Builder::moved_or`] takes it, else `~/.claude`.
    pub(super) fn claude_home(&self, places: &Places) -> PathBuf {
        self.moved_or(places.claude_home.as_deref(), CLAUDE_HOME)
    }

    /// Where Codex keeps its state: [`Places::codex_home`] as
    /// [`Builder::moved_or`] takes it, else `~/.codex`.
    pub(super) fn codex_home(&self, places: &Places) -> PathBuf {
        self.moved_or(places.codex_home.as_deref(), CODEX_HOME)
    }

    /// Where Pi keeps its state: [`Places::pi_home`] as [`Builder::moved_or`]
    /// takes it, else `~/.pi/agent`.
    pub(super) fn pi_home(&self, places: &Places) -> PathBuf {
        self.moved_or(places.pi_home.as_deref(), PI_HOME)
    }

    /// Where Muse keeps its configuration: [`Places::muse_config`] as
    /// [`Builder::moved_or`] takes it, else `~/.config/muse`.
    pub(super) fn muse_config(&self, places: &Places) -> PathBuf {
        self.moved_or(places.muse_config.as_deref(), MUSE_CONFIG)
    }

    /// Muse's configuration folder is writable but for what configures the
    /// next Muse ([`MUSE_CONFIGURATION`], which says what becomes of a
    /// refreshed sign-in). Of the user's data folder, moved or not, a Muse
    /// Task reads only their skills: its own sessions are in
    /// [`Places::muse_data`]. On macOS it also reads Muse's model catalog in
    /// `Library/Application Support` ([`MUSE_SUPPORT`]). Claude Code's state
    /// is out of reach, at Home access too.
    ///
    /// `places` says where those are.
    pub(super) fn muse_state(&mut self, places: &Places) {
        self.relative(CLAUDE_STATE, Show::Omit);
        self.relative(MUSE_SUPPORT, Show::Read);
        let data = self.hidden_home(places.muse_user_data.as_deref(), MUSE_DATA);
        self.show(&data, Show::Omit);
        self.muse_skills(&data.join(MUSE_SKILLS), places);
        let config = self.muse_config(places);
        if self.home_leads_into_hidden(&config, MUSE_CONFIG, places) {
            return;
        }
        self.show(&config, Show::Write);
        self.cover_in(&config, MUSE_CONFIGURATION, Show::Read);
        if let Some(real) = self.real(&config) {
            self.editable.set(real, false);
        }
        self.guard_shared(&config, places);
    }

    /// Shows the user's skills `folder` read-only, and what each link in it
    /// names, since the skills folder Muse is handed links to those. A link
    /// into what `places` keeps hidden, or one that holds the home directory,
    /// isn't followed.
    fn muse_skills(&mut self, folder: &Path, places: &Places) {
        if self.leads_into_hidden(folder, places) {
            return;
        }
        self.show(folder, Show::Read);
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for skill in entries.filter_map(Result::ok).map(|entry| entry.path()) {
            if is_link(&skill)
                && !self.leads_into_hidden(&skill, places)
                && !self.holds_home(&skill)
            {
                self.show(&skill, Show::Read);
            }
        }
    }

    /// Shows the data folder of the Task in `places`, [`Places::muse_data`],
    /// writable, and hides the folder around it, which holds every other Muse
    /// Task's. A folder that isn't there, or has a link on its way, isn't
    /// shown.
    ///
    /// Inside it, the plugin registry and the linked skills folders are never
    /// written, there or not; [`Sandbox::prepare`](crate::Sandbox::prepare)
    /// makes them, since what bubblewrap can't bind it can't keep.
    pub(super) fn muse_task_data(&mut self, places: &Places) {
        let Some(own) = places.muse_data.as_deref().filter(|own| unlinked(own)) else {
            return;
        };
        if let Some((around, _)) = set_apart(places) {
            self.show(&around, Show::Omit);
        }
        self.show(own, Show::Write);
        self.protected
            .extend([MUSE_REGISTRY, MUSE_SKILL_HOMES].map(|name| own.join(name)));
    }

    /// The directory a variable moved a Harness's state to, `value`, if
    /// [`moved`] takes it, else `default` under the home directory.
    fn moved_or(&self, value: Option<&Path>, default: &str) -> PathBuf {
        moved(&self.home, value).map_or_else(|| self.home.join(default), Path::to_owned)
    }

    /// Pi's home is read-only: its login, settings, models, MCP servers,
    /// instructions, extensions, skills, prompts, themes, packages and
    /// caches, so a Task can't plant anything the next Pi loads or runs
    /// outside the sandbox. Pi can write the locks for its sign-in,
    /// settings and project trust stores and the Task's session directory.
    /// Every other session stays out of reach. Any token Pi refreshes in the
    /// sandbox is discarded. Claude Code's state is out of reach at Home
    /// access too (ADR 0089).
    pub(super) fn pi_state(&mut self, places: &Places) {
        self.relative(CLAUDE_STATE, Show::Omit);
        let pi = self.pi_home(places);
        if self.home_leads_into_hidden(&pi, PI_HOME, places) {
            return;
        }
        self.show(&pi, Show::Read);
        let sessions = pi.join(PI_SESSIONS);
        self.cover(&sessions, Show::Omit);
        for lock in PI_LOCKS {
            self.room(&pi.join(lock));
        }
        if let Some(session) = places
            .pi_session
            .as_deref()
            .filter(|session| is_in(session, &sessions))
        {
            self.show(session, Show::Write);
        }
        if let Some(real) = self.real(&pi) {
            self.editable.set(real, false);
        }
    }

    /// Shows `path` writable whether it's there or not, so a program in the
    /// sandbox can make it. Seatbelt allows it by name; bubblewrap builds
    /// the directory around it entry by entry, so one made there lands in
    /// the sandbox's own tmpfs. A link there is left out, so it can't make
    /// whatever it points at writable. Linux omits existing locks from the
    /// private parent tmpfs so Pi can create and remove a fresh directory;
    /// binding even an empty directory would make its mount point unremovable.
    fn room(&mut self, path: &Path) {
        if is_link(path) {
            return;
        }
        if let Some(real) = self.real(path) {
            let show = if cfg!(target_os = "linux") {
                Show::Omit
            } else {
                Show::Write
            };
            self.show(path, show);
            self.rooms.push(real);
        } else if let Some(would_be) = self.would_be(path) {
            self.editable.set(&would_be, false);
            self.rooms.push(would_be.clone());
            self.shown.set(would_be, Show::Write);
        }
    }
}

/// The folder around the data folders of Muse's Tasks and this Task's own in
/// it, for a Muse Task whose folder is there and has no link on its way. One
/// around the home directory isn't taken for the former.
pub(super) fn set_apart(places: &Places) -> Option<(PathBuf, PathBuf)> {
    if places.harness != Harness::Muse {
        return None;
    }
    let own = places.muse_data.as_deref().filter(|own| unlinked(own))?;
    let around = own.parent()?;
    (!holds_home(&places.home, around)).then(|| (around.to_owned(), own.to_owned()))
}

/// The folders above the working directory of a Muse Task, which it may
/// list: Muse fails to start a session there without that. None for another
/// Task.
pub(super) fn listed_folders(places: &Places) -> Vec<PathBuf> {
    if places.harness != Harness::Muse {
        return Vec::new();
    }
    fs::canonicalize(&places.working_directory)
        .map(|directory| directory.ancestors().skip(1).map(Path::to_owned).collect())
        .unwrap_or_default()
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

/// Whether `path` is a directory, not a link, in `directory`, links on the
/// way resolved.
fn is_in(path: &Path, directory: &Path) -> bool {
    let unlinked = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir());
    let within = fs::canonicalize(path)
        .ok()
        .zip(fs::canonicalize(directory).ok())
        .is_some_and(|(path, directory)| path != directory && path.starts_with(directory));
    unlinked && within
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
