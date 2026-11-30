//! Identities and self-check reports for the two copies an install exchanges.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The version and formats returned by one copy's self-check.
#[derive(Debug)]
pub(crate) struct CopyReport {
    pub(crate) version: semver::Version,
    pub(crate) formats: Option<BTreeMap<String, u32>>,
}

/// The file examined by self-check and its enclosing bundle, if applicable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CopyStamp {
    pub(crate) entry: (u64, u64),
    daemon: Option<String>,
    file: (u64, u64),
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl CopyStamp {
    /// Opens the executable at `entry` or inside its `daemon` bundle without following links.
    pub(crate) fn read(entry: &Path, daemon: Option<&str>) -> io::Result<Self> {
        let binary = if let Some(name) = daemon {
            bundle_binary(entry, name)?
        } else {
            entry.to_owned()
        };
        let metadata = OpenOptions::new()
            .read(true)
            .custom_flags(
                (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                    .bits()
                    .cast_signed(),
            )
            .open(binary)?
            .metadata()?;
        if !metadata.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let file = (metadata.dev(), metadata.ino());
        let identity = if daemon.is_some() {
            crate::marker::identity(entry)?
        } else {
            file
        };
        Ok(Self {
            entry: identity,
            daemon: daemon.map(str::to_owned),
            file,
            bytes: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }

    /// Matches `entry` after rename, which can change the inode's ctime.
    pub(crate) fn matches_after_exchange(&self, entry: &Path) -> bool {
        Self::read(entry, self.daemon.as_deref()).is_ok_and(|now| {
            now.entry == self.entry
                && now.file == self.file
                && now.bytes == self.bytes
                && now.modified == self.modified
        })
    }

    /// Matches `entry` before moving it, including ctime.
    pub(crate) fn matches_before_exchange(&self, entry: &Path) -> bool {
        Self::read(entry, self.daemon.as_deref()).is_ok_and(|now| &now == self)
    }
}

/// Resolves the daemon binary without following symlinks in a bundle.
fn bundle_binary(bundle: &Path, name: &str) -> io::Result<PathBuf> {
    let contents = bundle.join("Contents");
    let macos = contents.join("MacOS");
    for directory in [bundle, &contents, &macos] {
        if !fs::symlink_metadata(directory)?.is_dir() {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(macos.join(name))
}
