//! Where everything is in the staging folder, and the lock that serialises
//! the steps that decide an install's fate.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

/// The paths for one installation's staged updates and recovery evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    staging: PathBuf,
    install_path: PathBuf,
    name: OsString,
}

/// Holds the staging folder's lock until dropped.
#[derive(Debug)]
pub struct LockGuard {
    _file: File,
}

impl Layout {
    /// The layout for an app installed at `install_path`, staging in
    /// `staging`. `None` when the install path has no file name.
    #[must_use]
    pub fn new(staging: &Path, install_path: &Path) -> Option<Self> {
        Some(Self {
            staging: staging.to_owned(),
            install_path: install_path.to_owned(),
            name: install_path.file_name()?.to_owned(),
        })
    }

    /// The staging folder.
    #[must_use]
    pub fn staging(&self) -> &Path {
        &self.staging
    }

    /// The running app: its bundle on macOS, its AppImage on Linux.
    #[must_use]
    pub fn install_path(&self) -> &Path {
        &self.install_path
    }

    /// Where a download lands.
    #[must_use]
    pub fn download_dir(&self) -> PathBuf {
        self.staging.join("download")
    }

    /// Where a macOS bundle is unpacked, one folder per version.
    #[must_use]
    pub fn unpacked_dir(&self) -> PathBuf {
        self.staging.join("unpacked")
    }

    /// Where a Linux AppImage waits with its signature.
    #[must_use]
    pub fn ready_dir(&self) -> PathBuf {
        self.staging.join("ready")
    }

    /// Where the old copy goes during a swap.
    #[must_use]
    pub fn backup(&self) -> PathBuf {
        self.staging.join("backup").join(&self.name)
    }

    /// Where a rolled-back copy goes.
    #[must_use]
    pub fn failed(&self) -> PathBuf {
        self.staging.join("failed").join(&self.name)
    }

    /// The marker file of a swap in flight.
    #[must_use]
    pub fn marker(&self) -> PathBuf {
        self.staging.join("pending-install")
    }

    /// The version requested for installation at the next start.
    #[must_use]
    pub(crate) fn deferred_file(&self) -> PathBuf {
        self.staging.join("install-at-startup")
    }

    /// The file that records the staged update.
    #[must_use]
    pub fn staged_file(&self) -> PathBuf {
        self.staging.join("staged.json")
    }

    /// The file that records versions that were rolled back.
    #[must_use]
    pub fn rolled_back_file(&self) -> PathBuf {
        self.staging.join("rolled-back.json")
    }

    /// Takes the staging folder's lock, waiting for whoever holds it:
    /// confirming a start, rolling back and clearing the backup all happen
    /// under it, so that a late confirm can't race a rollback.
    ///
    /// # Errors
    ///
    /// The file system's error when the lock file can't be made or locked.
    pub fn lock(&self) -> io::Result<LockGuard> {
        let file = self.open_lock()?;
        file.lock()?;
        Ok(LockGuard { _file: file })
    }

    /// Reserves the download directory for a transfer or cleanup.
    pub(crate) fn try_download_lock(&self) -> Result<LockGuard, TryLockError> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.staging.join("download.lock"))
            .map_err(TryLockError::Error)?;
        file.try_lock()?;
        Ok(LockGuard { _file: file })
    }

    /// Opens the stable lock file for this staging folder.
    fn open_lock(&self) -> io::Result<File> {
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&self.staging)?;
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(self.staging.join("update.lock"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout for `/apps/Ensemblr.app`, staging in `/stage`.
    fn layout() -> Layout {
        Layout::new(Path::new("/stage"), Path::new("/apps/Ensemblr.app")).expect("layout")
    }

    #[test]
    fn the_backup_and_the_failed_copy_keep_the_install_name() {
        let layout = layout();
        assert_eq!(layout.backup(), Path::new("/stage/backup/Ensemblr.app"));
        assert_eq!(layout.failed(), Path::new("/stage/failed/Ensemblr.app"));
        assert_eq!(layout.marker(), Path::new("/stage/pending-install"));
    }

    #[test]
    fn an_install_path_without_a_name_has_no_layout() {
        assert_eq!(Layout::new(Path::new("/stage"), Path::new("/")), None);
    }

    #[test]
    fn the_lock_excludes_a_second_holder_until_it_is_dropped() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let layout = Layout::new(folder.path(), &folder.path().join("App")).expect("layout");
        let first = layout.lock().expect("locked");
        let second = File::open(folder.path().join("update.lock")).expect("lock file");
        assert!(matches!(second.try_lock(), Err(TryLockError::WouldBlock)));
        drop(first);
        assert!(second.try_lock().is_ok());
    }
}
