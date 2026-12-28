//! A file the UI keeps its own settings or state in, such as the Main
//! window's layout and the keyboard shortcuts. It lives under an XDG base
//! directory, is read whole, and each save replaces it whole, so a crash
//! leaves the old file or the new one.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ensemblr_host::replace::write_replacing;

/// The mode a saved file is made with, before the umask takes its share:
/// these hold settings and window state, no secrets.
const MODE: u32 = 0o666;

/// A file the UI saves to.
#[derive(Debug)]
pub(crate) struct SavedFile {
    path: PathBuf,
    /// The newest change written, so a write that runs late can't put back
    /// something the user has changed since.
    written: Mutex<u64>,
}

/// Returns the XDG base directory: `xdg` when it holds an absolute path, as
/// the specification says, and otherwise `fallback` in `home`. `None` when
/// neither holds an absolute path.
pub(crate) fn xdg_base(
    home: Option<OsString>,
    xdg: Option<OsString>,
    fallback: &str,
) -> Option<PathBuf> {
    let absolute =
        |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
    absolute(xdg).or_else(|| absolute(home).map(|home| home.join(fallback)))
}

impl SavedFile {
    /// Returns `name` under the XDG base directory [`xdg_base`] finds from
    /// `home`, `xdg` and `fallback`, or `None` when it finds none.
    pub(crate) fn under_xdg(
        home: Option<OsString>,
        xdg: Option<OsString>,
        fallback: &str,
        name: &str,
    ) -> Option<Self> {
        Some(Self::at(xdg_base(home, xdg, fallback)?.join(name)))
    }

    /// The file at `path`.
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            path,
            written: Mutex::new(0),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// What the file holds, or `None` while there is no file.
    pub(crate) fn read(&self) -> io::Result<Option<String>> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Writes `text`, the user's `change`th change, unless a later one is
    /// already written.
    ///
    /// The new file is staged under a name of this write's own, so two
    /// copies of the app don't write into or rename away each other's.
    pub(crate) fn write(&self, change: u64, text: &str) -> io::Result<()> {
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if change <= *written {
            return Ok(());
        }
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        write_replacing(&self.path, text.as_bytes(), MODE)?;
        *written = change;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::SavedFile;

    #[test]
    fn a_write_leaves_another_copys_staged_file_alone() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("main-window.json");
        let theirs = directory.path().join("main-window.json.partial");
        fs::write(&theirs, "half of theirs").unwrap();

        SavedFile::at(path.clone()).write(1, "ours").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "ours");
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "half of theirs");
    }
}
