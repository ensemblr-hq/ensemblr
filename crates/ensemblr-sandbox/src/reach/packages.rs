//! The packages around a program installed with npm or pnpm. Its directory
//! is on the user's `PATH`, but its `package.json` and its dependencies are
//! above it, so it can't start without them (ADR 0298).

use std::fs;
use std::path::{Path, PathBuf};

use super::{Builder, Show};

/// The directory npm and pnpm install packages in.
const PACKAGES: &str = "node_modules";

/// The directory in it that holds the commands a project installed. As a
/// `PATH` entry it stands for those commands and not for a package, so it
/// shows no more than itself.
const COMMANDS: &str = ".bin";

impl Builder {
    /// Shows read-only the outermost `node_modules` around each of
    /// `programs`, the directories the user's programs are in. One that a
    /// rule already hides, or that holds the home directory, is left as it
    /// was.
    ///
    /// Call it once everything hidden on purpose is, since a rule deeper than
    /// theirs would open what they hid, and before the Task's own directories
    /// are shown, so that a Folder that is a `node_modules` stays writable.
    pub(super) fn packages(&mut self, programs: &[PathBuf]) {
        let around = programs
            .iter()
            .filter(|program| program.is_absolute())
            .filter_map(|program| packages_around(program));
        for packages in around {
            if !self.holds_home(&packages) && !self.hides(&packages, true) {
                self.show(&packages, Show::Read);
            }
        }
    }
}

/// The outermost `node_modules` directory that `program` is inside, links
/// resolved. `None` for a program outside any, for one that isn't there and
/// for a `node_modules/.bin`.
fn packages_around(program: &Path) -> Option<PathBuf> {
    let program = fs::canonicalize(program).ok()?;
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
