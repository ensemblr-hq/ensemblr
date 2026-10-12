//! The files a Task made, and which of them are Work files.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::folder::{RelativePath, absolute};

/// The name of the work folder every Scratch has: where Claude keeps the
/// files only it needs, such as browser snapshots, logs and scripts it
/// runs once.
pub const WORK_FOLDER: &str = ".work";

/// Folders whose files are Work files though their names don't start with
/// a dot: what package managers and Python fill by themselves.
const WORK_FOLDER_NAMES: [&str; 2] = ["node_modules", "__pycache__"];

/// Whether the files in a folder named `name` are Work files: it is hidden,
/// as the work folder and the folders tools keep for themselves are, or
/// it is one package managers or Python fill.
#[must_use]
pub fn is_work_folder(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
        || WORK_FOLDER_NAMES.iter().any(|known| name == *known)
}

/// Whether the file at `path` is a Work file rather than an Output: a file
/// in a work folder (see [`is_work_folder`]) below the place it is in.
///
/// `roots` are the places a Task's files are judged from: its Scratch, its
/// Folders and its Project's directory. Only the folders below the deepest
/// root that holds `path` count, so a Folder the user keeps in a hidden
/// directory still has Outputs, and so does a Scratch, which sits in the
/// hidden `~/.local`. A file in none of `roots` is an Output.
#[must_use]
pub fn is_work_file<P: AsRef<Path>>(path: &Path, roots: &[P]) -> bool {
    let Some(below) = roots
        .iter()
        .filter_map(|root| path.strip_prefix(root.as_ref()).ok())
        .min_by_key(|below| below.components().count())
    else {
        return false;
    };
    let mut folders = below.components();
    // The last component is the file itself, whose own name doesn't count.
    folders.next_back();
    folders.any(|component| match component {
        Component::Normal(name) => is_work_folder(name),
        Component::CurDir | Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
            false
        }
    })
}

/// A file that a Task created or changed. It shows up in the Task's file
/// list.
///
/// It can sit anywhere the Task could write: its Scratch, one of its Folders,
/// or at Home or Full access anywhere else.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Output {
    path: PathBuf,
    change: OutputChange,
}

/// What the Task did to an Output's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputChange {
    /// The file didn't exist before the Task made it.
    Created,
    /// The file existed and the Task changed it.
    Changed,
}

impl Output {
    /// The Output at `path`.
    ///
    /// # Errors
    ///
    /// [`RelativePath`] when `path` isn't absolute.
    pub fn new(path: impl Into<PathBuf>, change: OutputChange) -> Result<Self, RelativePath> {
        absolute(path.into()).map(|path| Self { path, change })
    }

    /// Where the file is on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the Task created the file or changed one that was there.
    #[must_use]
    pub const fn change(&self) -> OutputChange {
        self.change
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::{Output, OutputChange, WORK_FOLDER, is_work_file, is_work_folder};

    const SCRATCH: &str = "/home/ada/.local/share/concierge/scratch/1";

    #[test]
    fn hidden_folders_and_the_ones_package_managers_fill_are_work_folders() {
        for name in [
            WORK_FOLDER,
            ".playwright-cli",
            ".venv",
            ".cache",
            "node_modules",
            "__pycache__",
        ] {
            assert!(is_work_folder(OsStr::new(name)), "{name}");
        }
        for name in ["charts", "work", "modules", "pycache"] {
            assert!(!is_work_folder(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn a_file_in_a_work_folder_anywhere_below_its_root_is_a_work_file() {
        let roots = [SCRATCH];
        let at = |below: &str| is_work_file(&Path::new(SCRATCH).join(below), &roots);

        assert!(at(".work/page-1.yml"));
        assert!(at("longlane-forms/.playwright-cli/console-2.log"));
        assert!(at("site/node_modules/left-pad/index.js"));
        assert!(at("tools/__pycache__/plot.cpython-312.pyc"));
        assert!(!at("field-gap-report.md"));
        assert!(!at("longlane-forms/form.png"));
    }

    #[test]
    fn a_hidden_file_outside_a_work_folder_is_still_an_output() {
        assert!(!is_work_file(&Path::new(SCRATCH).join(".env"), &[SCRATCH]));
        assert!(!is_work_file(
            &Path::new(SCRATCH).join("site/.gitignore"),
            &[SCRATCH]
        ));
    }

    #[test]
    fn only_the_folders_below_the_deepest_root_count() {
        let roots = ["/home/ada/.notes", "/home/ada/.notes/.drafts", SCRATCH];

        assert!(!is_work_file(
            Path::new(&format!("{SCRATCH}/report.md")),
            &roots
        ));
        assert!(!is_work_file(
            Path::new("/home/ada/.notes/today.md"),
            &roots
        ));
        assert!(!is_work_file(
            Path::new("/home/ada/.notes/.drafts/idea.md"),
            &roots
        ));
        assert!(is_work_file(
            Path::new("/home/ada/.notes/.cache/index"),
            &roots
        ));
    }

    #[test]
    fn a_file_in_no_root_is_an_output() {
        assert!(!is_work_file(
            Path::new("/home/ada/.config/app/settings.toml"),
            &[SCRATCH]
        ));
        assert!(!is_work_file::<&str>(Path::new("/tmp/.work/a.txt"), &[]));
    }

    #[test]
    fn an_output_records_its_file_and_what_happened_to_it() {
        let output = Output::new("/home/ada/report.pdf", OutputChange::Created).unwrap();

        assert_eq!(output.path(), Path::new("/home/ada/report.pdf"));
        assert_eq!(output.change(), OutputChange::Created);
    }

    #[test]
    fn an_output_needs_an_absolute_path() {
        assert!(Output::new("report.pdf", OutputChange::Changed).is_err());
    }
}
