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
    sync_pair([current, incoming].map(|path| {
        let folder = path.parent().unwrap_or_else(|| Path::new("."));
        (folder, File::open(folder).and_then(|file| file.sync_all()))
    }))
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
