//! Where Codex and Pi keep their state, as a Task on each reaches it
//! (ADR 0087, ADR 0089). Claude Code's is in [`Builder::claude_state`].

use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use super::{Builder, Show};
use crate::lists::{
    CLAUDE_STATE, CODEX_CONFIGURATION, CODEX_DATABASES, CODEX_HISTORY, CODEX_HOME, PI_HOME,
    PI_LOCKS, PI_SESSIONS, SQLITE, SQLITE_JOURNALS,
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
    /// resumes by its name, which no sandbox can give it alone.
    pub(super) fn codex_state(&mut self, places: &Places) {
        self.relative(CLAUDE_STATE, Show::Omit);
        let codex = self.codex_home(places);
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

    /// Where Codex keeps its state: [`Places::codex_home`] if it's absolute
    /// and doesn't hold the home directory, else `~/.codex`.
    pub(super) fn codex_home(&self, places: &Places) -> PathBuf {
        places
            .codex_home
            .clone()
            .filter(|path| path.is_absolute() && !self.holds_home(path))
            .unwrap_or_else(|| self.home.join(CODEX_HOME))
    }

    /// Where Pi keeps its state: [`Places::pi_home`] if it's absolute and
    /// doesn't hold the home directory, else `~/.pi/agent`.
    pub(super) fn pi_home(&self, places: &Places) -> PathBuf {
        places
            .pi_home
            .clone()
            .filter(|path| path.is_absolute() && !self.holds_home(path))
            .unwrap_or_else(|| self.home.join(PI_HOME))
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
        if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return;
        }
        if self.real(path).is_some() {
            let show = if cfg!(target_os = "linux") {
                Show::Omit
            } else {
                Show::Write
            };
            self.show(path, show);
        } else if let Some(would_be) = self.would_be(path) {
            self.editable.set(&would_be, false);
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
