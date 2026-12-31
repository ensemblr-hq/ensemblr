//! Where a Task's work goes, its Folders and its Project directory, and what a
//! sandbox that mounts what it shows lays over the directories it binds whole,
//! so a new file lasts there (ADR 0018, ADR 0301).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::{Builder, Reach, RootKind, Show, project_configuration, unlinked};
use crate::lists::{
    ATTACHMENTS, CLAUDE_HOME, CODEX_HOME, CODEX_PROJECT_CONFIGURATION, GIT, MUSE_CONFIG,
    MUSE_PROJECT_CONFIGURATION, PI_HOME, PI_PROJECT_CONFIGURATION, PROJECT_CONFIGURATION,
    PROTECTED,
};
use crate::places::{Places, moved};
use crate::tree::{self, Entry, Rules};

/// Where a Task at `level` in `places` does its work: in its Folders and its
/// Project directory, but in no Harness home, which keeps its own rules.
fn work(level: AccessLevel, places: &Places) -> Rules<bool> {
    let mut work = Rules::new(false);
    for root in Reach::roots(level, places) {
        if matches!(root.kind, RootKind::Folder | RootKind::Project)
            && let Ok(path) = fs::canonicalize(root.path)
        {
            work.set(path, true);
        }
    }
    let (defaults, moved) = harness_homes(places);
    for home in defaults.into_iter().chain(moved) {
        work.set(home, false);
    }
    work
}

/// The default homes of the Harnesses, and those a variable moved elsewhere,
/// links resolved.
fn harness_homes(places: &Places) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let defaults: Vec<PathBuf> = [CLAUDE_HOME, CODEX_HOME, PI_HOME, MUSE_CONFIG]
        .iter()
        .filter_map(|name| fs::canonicalize(places.home.join(name)).ok())
        .collect();
    let moved = [
        &places.claude_home,
        &places.codex_home,
        &places.pi_home,
        &places.muse_config,
        &places.muse_user_data,
    ]
    .into_iter()
    .filter_map(|value| moved(&places.home, value.as_deref()))
    .filter_map(|home| fs::canonicalize(home).ok())
    .filter(|home| !defaults.contains(home))
    .collect();
    (defaults, moved)
}

impl Builder {
    /// What goes over the directories bound whole, so a new file in one lasts,
    /// and what is built entry by entry and sealed, so a new name in it fails
    /// instead of vanishing. Where a Task at `level` does its [`work`], each
    /// directory it only reads, such as its Harness's `node_modules`, goes over.
    /// A directory there that directly holds what can't be mounted over for
    /// good (something hidden, a link, a file or a missing path) is sealed. A
    /// moved home in a written directory goes over it too, and another
    /// Harness's is an empty sealed one. Call it once every rule is on.
    ///
    /// A home the Task only reads, and what holds it, is never laid over: a
    /// sandbox seals what it lays over, and Pi makes its locks in that home.
    /// Something outside the sandbox that replaces a directory laid over takes
    /// the mount with it until the next start, as for a protected entry.
    pub(super) fn laid_over(
        &self,
        level: AccessLevel,
        places: &Places,
    ) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let work = work(level, places);
        let written = |path: &Path| {
            path.parent()
                .is_some_and(|around| self.shown.get(around) == Show::Write)
        };
        let in_work =
            |path: &Path| written(path) && path.parent().is_some_and(|around| work.get(around));
        let read = self.read_home(places);
        let holds_read = |path: &Path| read.as_ref().is_some_and(|own| own.starts_with(path));
        let apart: Vec<PathBuf> = harness_homes(places)
            .1
            .into_iter()
            .filter(|home| home.is_dir() && written(home) && !holds_read(home))
            .collect();
        let (whole, others): (Vec<_>, Vec<_>) = self
            .shown
            .iter()
            .filter(|(path, show)| *show != Show::Write && in_work(path))
            .filter(|(path, _)| !apart.iter().any(|home| home == path))
            .partition(|(path, show)| {
                matches!(show, Show::Read | Show::Cache)
                    && tree::entry(path) == Some(Entry::Directory)
                    && !holds_read(path)
            });
        let entrywise: BTreeSet<&Path> = others
            .into_iter()
            .filter_map(|(path, _)| path.parent())
            .collect();
        let over = whole
            .into_iter()
            .map(|(path, _)| path)
            .chain(entrywise.iter().copied().filter(|path| in_work(path)))
            .filter(|path| {
                path.parent()
                    .is_none_or(|around| !entrywise.contains(around))
            })
            .map(Path::to_owned)
            .chain(apart.iter().cloned())
            .collect();
        (over, entrywise.into_iter().map(Path::to_owned).collect())
    }

    /// The home of the Task's own Harness, links resolved, if the Task only
    /// reads it.
    fn read_home(&self, places: &Places) -> Option<PathBuf> {
        let own = match places.harness {
            Harness::ClaudeCode => self.claude_home(places),
            Harness::Codex => self.codex_home(places),
            Harness::Pi => self.pi_home(places),
            Harness::Muse => self.muse_config(places),
        };
        fs::canonicalize(own)
            .ok()
            .filter(|own| self.shown.get(own) != Show::Write)
    }

    /// Protects the entries of [`PROTECTED`] at the top of each writable
    /// Folder and of the Project directory, a [`GIT`] there that's a file,
    /// the Project directory's [`PROJECT_CONFIGURATION`], and the Scratch's
    /// own Claude Code, Codex, Pi and Muse settings and its [`ATTACHMENTS`], which
    /// the daemon makes before the sandbox starts. Every harness's, whatever
    /// the Task runs on: a Claude Code Task could otherwise plant what a later
    /// Codex or Pi Task in the Project loads.
    pub(super) fn protect(&mut self, level: AccessLevel, places: &Places) {
        let folders = places.folders.iter().filter(|_| level.reaches_folders());
        for root in places.project.iter().chain(folders) {
            let Ok(root) = fs::canonicalize(root) else {
                continue;
            };
            let harnesses = CODEX_PROJECT_CONFIGURATION
                .iter()
                .chain(PI_PROJECT_CONFIGURATION)
                .chain(MUSE_PROJECT_CONFIGURATION);
            for relative in PROTECTED.iter().chain(harnesses) {
                self.protect_entry(root.join(relative));
            }
            let git = root.join(GIT);
            if fs::symlink_metadata(&git).is_ok_and(|metadata| metadata.is_file()) {
                self.protect_entry(git);
            }
        }
        if let Some(Ok(project)) = places.project.as_ref().map(fs::canonicalize) {
            for name in PROJECT_CONFIGURATION {
                self.protect_entry(project.join(name));
            }
        }
        if let Ok(scratch) = fs::canonicalize(&places.scratch) {
            for name in project_configuration().chain([ATTACHMENTS]) {
                self.protect_entry(scratch.join(name));
            }
        }
    }

    /// Binds `path` read-only over the rest. Only an entry that's there,
    /// with no link on the way from its root, can be bound over; and only
    /// one that's otherwise writable needs it.
    fn protect_entry(&mut self, path: PathBuf) {
        let writable = self.shown.get(&path) == Show::Write;
        if unlinked(&path) && writable && !self.protected.contains(&path) {
            self.editable.set(&path, false);
            self.protected.push(path);
        }
    }
}
