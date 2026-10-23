//! Names that differ only by case, on a file system that can't hold both.
//!
//! The log may name `Report.md` and `report.md` in one Task, written on a
//! Machine whose file system tells them apart. On macOS and on any volume
//! that ignores case they are one file here: writing the second would
//! replace the first. So the first in the log is brought down and the other
//! is left out, and is shown as being on the Machine that has it (ADR 0074,
//! 0075).
//!
//! Whether a volume ignores case isn't asked of the platform: it is seen
//! in the files themselves. A name that isn't there but opens the file
//! another name made is a name of the same file.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The names put in a directory so far, by their lower case.
#[derive(Debug, Default)]
pub(super) struct Placed {
    by_fold: HashMap<String, Vec<PathBuf>>,
}

impl Placed {
    /// Notes that the file at `relative` is here, or is to be.
    pub(super) fn add(&mut self, relative: &Path) {
        let names = self.by_fold.entry(fold(relative)).or_default();
        if !names.iter().any(|name| name == relative) {
            names.push(relative.to_owned());
        }
    }

    /// Whether `relative`, under `root`, is the same file on this computer
    /// as a name added before that differs from it only by case: the file
    /// system doesn't tell them apart, so writing `relative` would replace
    /// that file.
    pub(super) fn shadowed(&self, root: &Path, relative: &Path) -> bool {
        self.shadowed_by(relative, |a, b| same_file(&root.join(a), &root.join(b)))
    }

    fn shadowed_by(&self, relative: &Path, same: impl Fn(&Path, &Path) -> bool) -> bool {
        self.by_fold.get(&fold(relative)).is_some_and(|names| {
            names
                .iter()
                .any(|other| other != relative && same(other, relative))
        })
    }
}

/// `path` in lower case, to compare names that differ only by case.
fn fold(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Whether `a` and `b` are one file: both there, and the same inode on the
/// same volume.
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::symlink_metadata(a), std::fs::symlink_metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::Placed;

    fn placed(names: &[&str]) -> Placed {
        let mut placed = Placed::default();
        for name in names {
            placed.add(Path::new(name));
        }
        placed
    }

    #[test]
    fn a_name_that_differs_only_by_case_from_one_that_is_the_same_file_is_shadowed() {
        let placed = placed(&["report.md", "notes/a.md"]);
        let same = |_: &Path, _: &Path| true;

        assert!(placed.shadowed_by(Path::new("Report.md"), same));
        assert!(placed.shadowed_by(Path::new("notes/A.MD"), same));
    }

    #[test]
    fn names_the_file_system_tells_apart_dont_shadow_each_other() {
        let placed = placed(&["report.md"]);

        assert!(!placed.shadowed_by(Path::new("Report.md"), |_, _| false));
    }

    #[test]
    fn a_name_is_never_shadowed_by_itself_or_by_a_different_name() {
        let placed = placed(&["report.md", "other.md"]);
        let same = |_: &Path, _: &Path| true;

        assert!(!placed.shadowed_by(Path::new("report.md"), same));
        assert!(!placed.shadowed_by(Path::new("summary.md"), same));
        assert!(!Placed::default().shadowed_by(Path::new("a.md"), same));
    }

    #[test]
    fn this_file_system_is_asked_about_the_two_names() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("report.md"), "one").unwrap();
        let placed = placed(&["report.md"]);

        // Where case doesn't matter the other spelling opens the same file.
        let ignores_case = root.path().join("Report.md").exists();

        assert_eq!(
            placed.shadowed(root.path(), Path::new("Report.md")),
            ignores_case
        );
    }
}
