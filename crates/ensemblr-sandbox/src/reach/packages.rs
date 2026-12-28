//! The packages of a Harness installed with npm or pnpm. Its directory is on
//! the user's `PATH`, but its `package.json` and its dependencies are not in
//! it, so it can't start without them (ADR 0298).

use std::fs;
use std::path::{Path, PathBuf};

use super::{Builder, Show, unlinked};

/// The directory npm and pnpm install packages in.
const PACKAGES: &str = "node_modules";

/// The directory in it that holds the commands a project installed. A program
/// in it stands for those commands and not for a package, so it shows no more
/// than its own directory.
const COMMANDS: &str = ".bin";

/// Where pnpm 11 puts the commands of what it installed globally, in its own
/// home, each a script that runs a package from [`PNPM_PACKAGES`].
const PNPM_COMMANDS: &str = "bin";

/// The directory beside [`PNPM_COMMANDS`] that names a pnpm home: what pnpm
/// 11 installed globally.
const PNPM_GLOBAL: &str = "global/v11";

/// The directories of a pnpm home that a global program needs: the installs,
/// and the part of the store they link into.
const PNPM_PACKAGES: [&str; 2] = [PNPM_GLOBAL, "store/v11/links"];

impl Builder {
    /// Shows read-only the packages of `program`, the program of the Harness
    /// the Task runs: the outermost `node_modules` around it, and for one in
    /// pnpm's command directory its global packages and their links in the
    /// store. No other program brings any. A directory that a rule already
    /// hides or decides for itself, such as a cache, or that holds the home
    /// directory, is left as it was.
    ///
    /// Call it once everything hidden on purpose is, since a rule deeper than
    /// theirs would open what they hid, and before the Task's own directories
    /// are shown, so that a Folder that is one of these stays writable.
    pub(super) fn packages(&mut self, program: Option<&Path>) {
        let Some(directory) = program.and_then(directory_of) else {
            return;
        };
        let pnpm: Vec<PathBuf> = pnpm(&directory)
            .into_iter()
            .filter(|packages| self.shown.get(packages) != Show::Cache)
            .collect();
        for packages in packages_around(&directory).into_iter().chain(pnpm) {
            if !self.shown.has(&packages)
                && !self.holds_home(&packages)
                && !self.hides(&packages, true)
            {
                self.show(&packages, Show::Read);
            }
        }
    }
}

/// The directory that `program` is in, links resolved. `None` for a path that
/// is relative or leads nowhere.
fn directory_of(program: &Path) -> Option<PathBuf> {
    let program = program
        .is_absolute()
        .then(|| fs::canonicalize(program).ok())?;
    program?.parent().map(Path::to_owned)
}

/// The outermost `node_modules` directory that `directory`, a path without
/// links, is inside. `None` for one outside any and for a
/// `node_modules/.bin`.
fn packages_around(directory: &Path) -> Option<PathBuf> {
    if directory.file_name().is_some_and(|name| name == COMMANDS) {
        return None;
    }
    directory
        .ancestors()
        .skip(1)
        .filter(|ancestor| ancestor.file_name().is_some_and(|name| name == PACKAGES))
        .last()
        .map(Path::to_owned)
}

/// The directories of [`PNPM_PACKAGES`] that are there, when `directory`, a
/// path without links, is a pnpm home's command directory; else none.
///
/// One that is a link, or has one on the way from the pnpm home, is left out:
/// a Task that can write the home could have planted it, and showing it would
/// show a later Task whatever it points at.
fn pnpm(directory: &Path) -> Vec<PathBuf> {
    let home = directory
        .parent()
        .filter(|_| {
            directory
                .file_name()
                .is_some_and(|name| name == PNPM_COMMANDS)
        })
        .filter(|home| home.join(PNPM_GLOBAL).is_dir());
    home.into_iter()
        .flat_map(|home| PNPM_PACKAGES.map(|name| home.join(name)))
        .filter(|packages| packages.is_dir() && unlinked(packages))
        .collect()
}
