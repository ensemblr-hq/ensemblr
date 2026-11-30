//! Replacing the running bundle or AppImage so that a failure or a crash
//! leaves an app at the install path (ADR 0220).
//!
//! An atomic exchange (`renamex_np(RENAME_SWAP)` on
//! macOS, `renameat2(RENAME_EXCHANGE)` on Linux) trades the copies in one step. Both install and rollback require that exchange
//! when a copy is already at the install path.
//!
//! The old copy stays at the staging path until confirmation.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(test)]
use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;

/// What replacing a copy fails with. Each case says where the old copy is.
#[derive(Debug, thiserror::Error)]
pub enum SwapError {
    /// The old copy couldn't be moved aside or the way cleared for it.
    /// Nothing changed.
    #[error("couldn't move {path} aside: {source}")]
    Aside {
        /// The path that couldn't be moved or cleared.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// The file system or kernel cannot exchange two paths atomically.
    #[error("the file system does not support an atomic exchange")]
    Unsupported,
    /// A move happened, but its directory entries could not be made durable.
    #[error("couldn't sync swap directory {path}: {source}")]
    Durability {
        /// Directory whose entries could not be synced.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
}

/// The exchange and directory sync, injectable at the filesystem boundary.
pub(crate) trait Mover {
    /// Exchanges the two existing entries atomically.
    #[cfg(test)]
    fn exchange(&self, first: &Path, second: &Path) -> io::Result<()>;

    /// Persists the directory entries in `folder`.
    fn sync(&self, folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }
}

struct Real;

impl Mover for Real {
    /// Exchanges the existing entries at `first` and `second`.
    #[cfg(test)]
    fn exchange(&self, first: &Path, second: &Path) -> io::Result<()> {
        renameat_with(CWD, first, CWD, second, RenameFlags::EXCHANGE).map_err(io::Error::from)
    }
}

/// Exchanges `current` and `other` and syncs both parent directories.
#[cfg(test)]
pub(crate) fn exchange_installed(current: &Path, other: &Path) -> Result<(), SwapError> {
    exchange_with(&Real, current, other)
}

/// Exchanges and syncs the copies through `mover`.
#[cfg(test)]
fn exchange_with(mover: &dyn Mover, current: &Path, other: &Path) -> Result<(), SwapError> {
    mover
        .exchange(current, other)
        .map_err(|source| exchange_error(other, source))?;
    sync_parents(mover, &[current, other])
}

/// Classifies an exchange failure for the `other` copy.
pub(crate) fn exchange_error(other: &Path, source: io::Error) -> SwapError {
    if is_unsupported(&source) {
        SwapError::Unsupported
    } else {
        SwapError::Aside {
            path: other.to_owned(),
            source,
        }
    }
}

/// Whether `error` means the file system or kernel lacks atomic exchange.
fn is_unsupported(error: &io::Error) -> bool {
    [Errno::INVAL, Errno::NOTSUP, Errno::NOSYS]
        .iter()
        .any(|errno| error.raw_os_error() == Some(errno.raw_os_error()))
}

/// Syncs each directory containing an entry in `paths`, returning a
/// durability error if any of them cannot be synced.
fn sync_parents(mover: &dyn Mover, paths: &[&Path; 2]) -> Result<(), SwapError> {
    sync_pair(paths.map(|path| {
        let folder = path.parent().unwrap_or_else(|| Path::new("."));
        (folder, mover.sync(folder))
    }))
}

/// Accepts a swap only after both directory syncs have succeeded.
pub(crate) fn sync_pair(syncs: [(&Path, io::Result<()>); 2]) -> Result<(), SwapError> {
    for (path, result) in syncs {
        result.map_err(|source| SwapError::Durability {
            path: path.to_owned(),
            source,
        })?;
    }
    Ok(())
}

/// Syncs directories for an exchange that may have been interrupted.
pub(crate) fn sync_exchange(current: &Path, incoming: &Path) -> Result<(), SwapError> {
    sync_parents(&Real, &[current, incoming])
}

/// Persists a verified candidate's contents and its staging directory entries.
pub(crate) fn sync_candidate(path: &Path, staging: &Path) -> io::Result<()> {
    sync_tree(path)?;
    for folder in path
        .ancestors()
        .skip(1)
        .take_while(|path| path.starts_with(staging))
    {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}

/// Syncs regular files and then directories in `path`, without following links.
fn sync_tree(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        for entry in fs::read_dir(path)? {
            sync_tree(&entry?.path())?;
        }
    }
    if metadata.is_file() || metadata.is_dir() {
        File::open(path)?.sync_all()?;
    }
    Ok(())
}

/// Deletes the file or folder at `path` if there is one.
#[cfg(all(test, feature = "daemon"))]
pub(crate) fn remove_any(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    struct FailSync {
        at: u8,
        count: Cell<u8>,
    }
    impl Mover for FailSync {
        /// Uses the real atomic exchange for fixture files.
        fn exchange(&self, first: &Path, second: &Path) -> io::Result<()> {
            Real.exchange(first, second)
        }

        /// Fails the configured sync boundary after the exchange.
        fn sync(&self, folder: &Path) -> io::Result<()> {
            let count = self.count.get() + 1;
            self.count.set(count);
            if count == self.at {
                return Err(io::Error::other("interrupted sync"));
            }
            File::open(folder)?.sync_all()
        }
    }

    #[test]
    fn a_sync_failure_at_either_directory_keeps_both_copies_and_reports_failure() {
        for at in [1, 2] {
            let folder = tempfile::tempdir().unwrap();
            let staging = folder.path().join("stage");
            fs::create_dir(&staging).unwrap();
            let old = folder.path().join("App");
            let candidate = staging.join("App");
            fs::write(&old, "original").unwrap();
            fs::write(&candidate, "candidate").unwrap();
            let mover = FailSync {
                at,
                count: Cell::new(0),
            };
            assert!(matches!(
                exchange_with(&mover, &old, &candidate),
                Err(SwapError::Durability { .. })
            ));
            assert_eq!(fs::read_to_string(old).unwrap(), "candidate");
            assert_eq!(fs::read_to_string(candidate).unwrap(), "original");
        }
    }
}
