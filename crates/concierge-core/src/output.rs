//! The files a Task made.

use std::path::{Path, PathBuf};

use crate::folder::{RelativePath, absolute};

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
    use std::path::Path;

    use super::{Output, OutputChange};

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
