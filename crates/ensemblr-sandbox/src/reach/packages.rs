//! What a program needs beside the directory it is in, which is on the
//! user's `PATH`, and can't start without: the packages of a Harness
//! installed with npm or pnpm, whose `package.json` and dependencies are not
//! in that directory (ADR 0298), and the parts of the Homebrew prefix around
//! a program installed with Homebrew (ADR 0311).

use std::collections::BTreeSet;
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

/// The command whose presence in `bin` makes a directory a Homebrew prefix,
/// with one of [`KEGS`].
const BREW: &str = "bin/brew";

/// Where Homebrew installs formulae and casks.
const KEGS: [&str; 2] = ["Cellar", "Caskroom"];

/// What of a Homebrew prefix its programs need: the kegs, the links formulae
/// name each other by, the loader, libraries and global npm packages, the
/// headers, terminfo and data, and the certificates.
const HOMEBREW: [&str; 7] = [
    "Cellar",
    "Caskroom",
    "opt",
    "lib",
    "include",
    "share",
    "etc/ca-certificates",
];

/// What TLS needs of an `etc/openssl@*` in a prefix. `private`, beside them,
/// holds keys.
const OPENSSL: [&str; 3] = ["cert.pem", "certs", "openssl.cnf"];

/// What else of a prefix the user's next `brew` runs or reads outside the
/// sandbox: its commands, its own code, the taps, its environment files and,
/// where the prefix is Homebrew's repository, the Git hooks.
const BREW_RUNS: [&str; 6] = [".git", "bin", "sbin", "etc", "Homebrew", "Library"];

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

    /// Shows read-only the parts of the Homebrew prefix around each of
    /// `programs`, the directories the user's programs are in. A part that a
    /// rule already hides, and a prefix that holds the home directory, is left
    /// as it was. `written` are the directories the Task writes whole, but the
    /// home directory at Home access ([`Builder::written_roots`]).
    ///
    /// Call it when [`Builder::packages`] is called, for the same reasons.
    pub(super) fn homebrew(&mut self, programs: &[PathBuf], written: &[PathBuf]) {
        let prefixes: BTreeSet<PathBuf> = programs
            .iter()
            .filter(|program| program.is_absolute())
            .flat_map(|program| homebrew_prefixes(program))
            .filter(|prefix| !self.holds_home(prefix))
            .collect();
        for prefix in prefixes {
            self.homebrew_prefix(&prefix, written);
        }
    }

    /// Shows read-only what a program of the Homebrew prefix at `prefix`
    /// needs of it, leaving out its services' data in `var` and the rest of
    /// `etc`, which holds passwords and keys. A place that leads out of the
    /// prefix isn't shown.
    ///
    /// Where the Task writes the prefix, what the user's next `brew` runs
    /// outside the sandbox is read-only too, and a missing one can't be made.
    fn homebrew_prefix(&mut self, prefix: &Path, written: &[PathBuf]) {
        let writable = self.writes(prefix, written);
        let needed = HOMEBREW
            .iter()
            .map(|name| prefix.join(name))
            .chain(openssl(prefix));
        for place in needed {
            let inside = fs::canonicalize(&place).is_ok_and(|real| real.starts_with(prefix));
            if inside && !self.hides(&place, true) {
                self.show(&place, Show::Read);
            }
        }
        if writable {
            for name in HOMEBREW.iter().chain(&BREW_RUNS) {
                self.keep_from_writing(prefix, &prefix.join(name), written);
            }
        }
    }

    /// Covers `place` of the prefix at `prefix` read-only, `written` as in
    /// [`Builder::homebrew`]. One that leads out of the prefix to what the
    /// Task doesn't write keeps only the read-only rule for its link, since
    /// covering its target would show what was hidden.
    fn keep_from_writing(&mut self, prefix: &Path, place: &Path, written: &[PathBuf]) {
        let opens = self
            .real(place)
            .is_some_and(|real| !real.starts_with(prefix) && !self.writes(&real, written));
        if !opens {
            self.cover(place, Show::Read);
        }
    }

    /// Whether the Task writes `real`, a path without links: it is shown
    /// writable already, or a directory of `written`, whose rules come later,
    /// holds it and nothing hides it.
    fn writes(&self, real: &Path, written: &[PathBuf]) -> bool {
        self.shown.get(real) == Show::Write
            || written.iter().any(|root| real.starts_with(root)) && !self.hides(real, true)
    }
}

/// The Homebrew prefixes the program directory `program` belongs to, links
/// resolved: the directory it is in, as `bin` is in its prefix, and the one
/// around a `Cellar` or `Caskroom` above it, where a keg-only `opt/*/bin`
/// leads. A prefix has [`BREW`] and one of [`KEGS`].
fn homebrew_prefixes(program: &Path) -> Vec<PathBuf> {
    let Ok(program) = fs::canonicalize(program) else {
        return Vec::new();
    };
    let kegs = program
        .ancestors()
        .filter(|ancestor| {
            ancestor
                .file_name()
                .is_some_and(|name| KEGS.iter().any(|keg| name == *keg))
        })
        .filter_map(Path::parent);
    program
        .parent()
        .into_iter()
        .chain(kegs)
        .filter(|prefix| is_prefix(prefix))
        .map(Path::to_owned)
        .collect()
}

/// Whether `prefix` holds a `brew` and formulae or casks.
fn is_prefix(prefix: &Path) -> bool {
    fs::symlink_metadata(prefix.join(BREW)).is_ok()
        && KEGS.iter().any(|keg| prefix.join(keg).is_dir())
}

/// What TLS needs of each `etc/openssl@*` in `prefix`, there or not.
fn openssl(prefix: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(prefix.join("etc")) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("openssl@"))
        .flat_map(|entry| OPENSSL.iter().map(move |name| entry.path().join(name)))
        .collect()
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
