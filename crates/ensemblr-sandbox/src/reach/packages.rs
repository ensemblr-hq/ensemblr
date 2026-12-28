//! The packages of a program installed with npm or pnpm. Its directory is on
//! the user's `PATH`, but its `package.json` and its dependencies are not in
//! it, so it can't start without them (ADR 0298).

use std::fs;
use std::path::{Path, PathBuf};

use super::{Builder, Show};

/// The directory npm and pnpm install packages in.
const PACKAGES: &str = "node_modules";

/// The directory in it that holds the commands a project installed. As a
/// `PATH` entry it stands for those commands and not for a package, so it
/// shows no more than itself.
const COMMANDS: &str = ".bin";

/// Where pnpm 11 puts the commands of what it installed globally, in its own
/// home, each a script that runs a package from [`PNPM_PACKAGES`].
const PNPM_COMMANDS: &str = "bin";

/// The directory beside [`PNPM_COMMANDS`] that names a pnpm home: what pnpm
/// 11 installed globally.
const PNPM_GLOBAL: &str = "global/v11";

/// The directories of a pnpm home that hold global packages: the installs,
/// and the store they link into.
const PNPM_PACKAGES: [&str; 2] = ["global", "store"];

impl Builder {
    /// Shows read-only the packages of each of `programs`, the directories
    /// the user's programs are in: the outermost `node_modules` around it, and
    /// for pnpm's command directory its global packages and store. One that a
    /// rule already hides or decides for itself, such as a cache, or that
    /// holds the home directory, is left as it was.
    ///
    /// Call it once everything hidden on purpose is, since a rule deeper than
    /// theirs would open what they hid, and before the Task's own directories
    /// are shown, so that a Folder that is one of these stays writable.
    pub(super) fn packages(&mut self, programs: &[PathBuf]) {
        let found = programs
            .iter()
            .filter(|program| program.is_absolute())
            .filter_map(|program| fs::canonicalize(program).ok())
            .flat_map(|program| packages_around(&program).into_iter().chain(pnpm(&program)));
        for packages in found {
            if !self.shown.has(&packages)
                && !self.holds_home(&packages)
                && !self.hides(&packages, true)
            {
                self.show(&packages, Show::Read);
            }
        }
    }
}

/// The outermost `node_modules` directory that `program`, a path without
/// links, is inside. `None` for a program outside any and for a
/// `node_modules/.bin`.
fn packages_around(program: &Path) -> Option<PathBuf> {
    if program.file_name().is_some_and(|name| name == COMMANDS) {
        return None;
    }
    program
        .ancestors()
        .skip(1)
        .filter(|ancestor| ancestor.file_name().is_some_and(|name| name == PACKAGES))
        .last()
        .map(Path::to_owned)
}

/// The directories of [`PNPM_PACKAGES`] that are there, when `program`, a
/// path without links, is a pnpm home's command directory; else none.
fn pnpm(program: &Path) -> Vec<PathBuf> {
    let home = program
        .parent()
        .filter(|_| {
            program
                .file_name()
                .is_some_and(|name| name == PNPM_COMMANDS)
        })
        .filter(|home| home.join(PNPM_GLOBAL).is_dir());
    home.into_iter()
        .flat_map(|home| PNPM_PACKAGES.map(|name| home.join(name)))
        .filter(|directory| directory.is_dir())
        .collect()
}
