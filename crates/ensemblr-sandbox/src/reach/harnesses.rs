//! Where Codex and Pi keep their state, as a Task on each reaches it
//! (ADR 0087, ADR 0089). Claude Code's is in [`Builder::claude_state`].

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use ensemblr_base::Harness;

use super::{Builder, Show, is_link};
use crate::lists::{
    CLAUDE_HOME, CLAUDE_STATE, CODEX_CONFIGURATION, CODEX_DATABASES, CODEX_HISTORY, CODEX_HOME,
    PI_HOME, PI_LOCKS, PI_SESSIONS, SQLITE, SQLITE_JOURNALS,
};
use crate::places::Places;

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
        if let Some(real) = self.real(&codex) {
            self.editable.set(real, false);
        }
    }

    /// Whether a Harness's home at `moved` may not be shown, as
    /// [`Builder::leads_into_hidden`] decides for `places`. One that leads
    /// where `default` under the home directory does is judged as `default`,
    /// which names its own hidden entry.
    fn home_leads_into_hidden(&self, moved: &Path, default: &str, places: &Places) -> bool {
        let default = self.home.join(default);
        let to_default = fs::canonicalize(moved)
            .is_ok_and(|real| fs::canonicalize(&default).is_ok_and(|default| default == real));
        self.leads_into_hidden(if to_default { &default } else { moved }, places)
    }

    /// Hides the homes of the Harnesses the Task doesn't run on, wherever
    /// `CLAUDE_CONFIG_DIR`, `CODEX_HOME` or `PI_CODING_AGENT_DIR` put them,
    /// since each holds a sign-in. The Task's own home is left as it was,
    /// also where another Harness shares it or has a directory around it.
    /// Call it after the Task's own Harness's state.
    pub(super) fn hide_other_homes(&mut self, places: &Places) {
        let homes = [
            (Harness::ClaudeCode, self.claude_home(places)),
            (Harness::Codex, self.codex_home(places)),
            (Harness::Pi, self.pi_home(places)),
        ];
        let (own, others): (Vec<_>, Vec<_>) = homes
            .into_iter()
            .partition(|(harness, _)| *harness == places.harness);
        let own = own
            .into_iter()
            .find_map(|(_, home)| self.real(&home))
            .map(|home| (self.shown.get(&home), self.editable.get(&home), home));
        for (_, other) in others {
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

    /// Where Claude Code keeps its state: [`Places::claude_home`] as
    /// [`Builder::moved_or`] takes it, else `~/.claude`.
    fn claude_home(&self, places: &Places) -> PathBuf {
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

    /// The directory a variable `moved` a Harness's state to, if it's
    /// absolute and doesn't hold the home directory, else `default` under
    /// the home directory.
    fn moved_or(&self, moved: Option<&Path>, default: &str) -> PathBuf {
        moved
            .filter(|path| path.is_absolute() && !self.holds_home(path))
            .map_or_else(|| self.home.join(default), Path::to_owned)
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
