//! Where everything is in the staging folder, and the lock that serialises
//! the steps that decide an install's fate.

use std::ffi::OsString;
use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::OFlags;

mod private;
pub(crate) use private::PrivateDir;

/// Limit for an updater state record, including the history of failed versions.
pub(crate) const STATE_LIMIT: u64 = 1024 * 1024;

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
    pub(crate) directory: PrivateDir,
}

impl LockGuard {
    /// Reads the swap marker from the locked staging directory.
    pub(crate) fn marker(&self) -> io::Result<Option<crate::marker::Marker>> {
        crate::marker::decode(self.directory.read("pending-install".as_ref(), STATE_LIMIT))
    }

    /// Writes the swap `marker` into the directory held by this lock.
    pub(crate) fn arm(&self, marker: &crate::marker::Marker) -> io::Result<()> {
        let bytes = serde_json::to_vec(marker).map_err(io::Error::other)?;
        self.directory
            .write("pending-install".as_ref(), &bytes, STATE_LIMIT)
    }

    /// Clears the swap marker in the directory held by this lock.
    pub(crate) fn clear(&self) -> io::Result<()> {
        self.directory
            .remove("pending-install".as_ref(), STATE_LIMIT)
    }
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
        let directory = self.private(true)?;
        let file = directory.file("update.lock".as_ref(), OFlags::WRONLY | OFlags::CREATE, 0)?;
        file.lock()?;
        Ok(LockGuard {
            _file: file,
            directory,
        })
    }

    /// Reserves the download directory for a transfer or cleanup.
    pub(crate) fn try_download_lock(&self) -> Result<LockGuard, TryLockError> {
        let directory = self.private(false).map_err(TryLockError::Error)?;
        let file = directory
            .file("download.lock".as_ref(), OFlags::WRONLY | OFlags::CREATE, 0)
            .map_err(TryLockError::Error)?;
        file.try_lock()?;
        Ok(LockGuard {
            _file: file,
            directory,
        })
    }

    /// Opens and checks the staging root and its existing update records.
    pub(crate) fn private(&self, create: bool) -> io::Result<PrivateDir> {
        let directory = PrivateDir::open(&self.staging, create)?;
        for file in ["update.lock", "download.lock"] {
            directory.check_optional(file.as_ref(), 0)?;
        }
        for file in [
            "pending-install",
            "pending-install.tmp",
            "install-at-startup",
            "install-at-startup.tmp",
            "staged.json",
            "staged.json.tmp",
            "rolled-back.json",
            "rolled-back.json.tmp",
        ] {
            directory.check_optional(file.as_ref(), STATE_LIMIT)?;
        }
        for child in ["download", "unpacked", "ready", "backup", "failed"] {
            match directory.child(Path::new(child), false) {
                Ok(directory) => Self::check_children(child, &directory)?,
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(directory)
    }

    /// Checks the private per-version and per-download folders and the Linux staged files.
    fn check_children(name: &str, directory: &PrivateDir) -> io::Result<()> {
        match name {
            "download" | "unpacked" => {
                for child in directory.names()? {
                    match directory.child(Path::new(&child), false) {
                        Ok(_) => {}
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        Err(error) => return Err(error),
                    }
                }
            }
            "ready" => {
                for file in directory.names()? {
                    if Path::new(&file)
                        .extension()
                        .is_none_or(|extension| extension != "AppImage")
                    {
                        directory.check_optional(&file, crate::fetch::MAX_SIGNATURE_BYTES)?;
                    } else {
                        match directory.copy_file(&file, crate::download::MAX_ARTIFACT_BYTES) {
                            Ok(_) => {}
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                            Err(error) => return Err(error),
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Resolves the parent of a staging `path` through the verified root.
    pub(crate) fn private_parent(&self, path: &Path, create: bool) -> io::Result<PrivateDir> {
        let relative = path.strip_prefix(&self.staging).map_err(io::Error::other)?;
        let parent = relative.parent().ok_or(io::ErrorKind::InvalidInput)?;
        self.private(false)?.child(parent, create)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
        let folder = crate::test_support::private_tempdir();
        let layout = Layout::new(folder.path(), &folder.path().join("App")).expect("layout");
        let first = layout.lock().expect("locked");
        let second = File::open(folder.path().join("update.lock")).expect("lock file");
        assert!(matches!(second.try_lock(), Err(TryLockError::WouldBlock)));
        drop(first);
        assert!(second.try_lock().is_ok());
    }

    #[test]
    fn an_untrusted_staging_directory_is_left_untouched() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = crate::test_support::private_tempdir();
        let stage = folder.path().join("stage");
        let layout = Layout::new(&stage, &folder.path().join("App")).unwrap();
        for mode in [0o720, 0o702] {
            fs::create_dir(&stage).unwrap();
            fs::set_permissions(&stage, fs::Permissions::from_mode(mode)).unwrap();
            assert!(
                matches!(layout.lock(), Err(error) if error.kind() == io::ErrorKind::PermissionDenied)
            );
            assert!(!stage.join("update.lock").exists());
            assert_eq!(
                fs::metadata(&stage).unwrap().permissions().mode() & 0o777,
                mode
            );
            fs::remove_dir(&stage).unwrap();
        }
    }

    #[test]
    fn an_untrusted_lock_is_never_opened_or_replaced() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let folder = crate::test_support::private_tempdir();
        let layout = Layout::new(folder.path(), &folder.path().join("App")).unwrap();
        let lock = folder.path().join("update.lock");
        let target = folder.path().join("sentinel");
        fs::write(&target, "kept").unwrap();
        symlink(&target, &lock).unwrap();
        assert!(layout.lock().is_err());
        assert!(lock.is_symlink());
        assert_eq!(fs::read_to_string(target).unwrap(), "kept");
        fs::remove_file(&lock).unwrap();
        fs::write(&lock, "").unwrap();
        fs::set_permissions(&lock, fs::Permissions::from_mode(0o620)).unwrap();
        assert!(layout.lock().is_err());
        assert_eq!(
            fs::metadata(lock).unwrap().permissions().mode() & 0o777,
            0o620
        );
    }

    #[test]
    fn a_lock_never_follows_a_replaced_staging_name() {
        let scratch = crate::test_support::private_tempdir();
        let stage = scratch.path().join("stage");
        let layout = Layout::new(&stage, &scratch.path().join("App")).unwrap();
        let first = layout.lock().unwrap();
        first
            .directory
            .write("staged.json".as_ref(), b"original", STATE_LIMIT)
            .unwrap();
        fs::rename(&stage, scratch.path().join("displaced")).unwrap();
        let second = layout.lock().unwrap();
        second
            .directory
            .write("staged.json".as_ref(), b"replacement", STATE_LIMIT)
            .unwrap();
        assert!(!first.directory.still_at(&stage).unwrap());
        assert_eq!(
            first
                .directory
                .read("staged.json".as_ref(), STATE_LIMIT)
                .unwrap(),
            b"original"
        );
        assert_eq!(
            second
                .directory
                .read("staged.json".as_ref(), STATE_LIMIT)
                .unwrap(),
            b"replacement"
        );
    }
}
