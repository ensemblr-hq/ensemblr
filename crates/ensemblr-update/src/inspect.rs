//! Identities and self-check reports for the two copies an install exchanges.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io;
#[cfg(any(feature = "daemon", test))]
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The version and formats returned by one copy's self-check.
#[derive(Debug)]
pub(crate) struct CopyReport {
    pub(crate) version: semver::Version,
    pub(crate) formats: Option<BTreeMap<String, u32>>,
}

/// A local I/O failure while preparing or collecting a copy's self-check.
#[derive(Debug, thiserror::Error)]
#[error("couldn't run the daemon self-check: {0}")]
pub(crate) struct CheckSetup(pub(crate) io::Error);

/// Classifies setup failures separately from a copy's own failed report.
pub(crate) fn backup_check_error(error: io::Error) -> crate::UpdateError {
    if check_setup_failed(&error) {
        crate::UpdateError::Io(error)
    } else {
        crate::UpdateError::InstalledSelfCheck(error)
    }
}

/// Whether `error` came from local self-check preparation or report collection.
pub(crate) fn check_setup_failed(error: &io::Error) -> bool {
    error
        .get_ref()
        .is_some_and(<dyn std::error::Error + Send + Sync>::is::<CheckSetup>)
}

/// Whether `error` from spawning an executable proves its format cannot run here.
#[cfg(any(feature = "daemon", test))]
pub(crate) fn bad_executable(error: &io::Error) -> bool {
    let raw = error.raw_os_error();
    #[cfg(target_os = "macos")]
    if matches!(
        raw,
        Some(libc::EBADEXEC | libc::EBADARCH | libc::ESHLIBVERS | libc::EBADMACHO)
    ) {
        return true;
    }
    raw == Some(rustix::io::Errno::NOEXEC.raw_os_error())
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
    bundle: Option<BundleStamp>,
}

/// The containing bundle's properties that an exchange must preserve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct BundleStamp {
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

/// Hashes an open AppImage, through one handle for all bytes.
pub(crate) fn appimage_hash(file: &mut File) -> io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    io::copy(file, &mut digest)?;
    Ok(digest.finalize().into())
}

/// Opens an installed AppImage without following its leaf and checks its bytes.
pub(crate) fn open_image(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                .bits()
                .cast_signed(),
        )
        .open(path)?;
    let metadata = file.metadata()?;
    require_owner(&metadata)?;
    if !metadata.is_file() || metadata.len() > crate::download::MAX_ARTIFACT_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

/// Validates ownership of an open copy whose metadata came from its handle.
fn require_owner(metadata: &fs::Metadata) -> io::Result<()> {
    if metadata.uid() == rustix::process::geteuid().as_raw() {
        Ok(())
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

/// Opens the root of a bundle without following a link and checks ownership.
fn open_bundle(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};
    let directory = File::from(rustix::fs::open(
        path,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    require_owner(&directory.metadata()?)?;
    Ok(directory)
}

/// Preserves access to `old` on the replacement `new` while it is private.
#[cfg(any(feature = "daemon", test))]
pub(crate) fn preserve_access(old: &Path, new: &Path, bundle: bool) -> io::Result<()> {
    if bundle {
        for part in ["", "Contents", "Contents/MacOS"] {
            let old = open_bundle(&old.join(part))?;
            preserve_permissions(&old, &open_bundle(&new.join(part))?)?;
        }
        return preserve_bundle_executables(
            &old.join("Contents/MacOS"),
            &new.join("Contents/MacOS"),
        );
    }
    preserve_permissions(&open_image(old)?, &open_image(new)?)
}

/// Preserves access to existing regular launchers in `new` from the previous
/// bundle's executable directory `old`. New launchers keep their release modes.
#[cfg(any(feature = "daemon", test))]
fn preserve_bundle_executables(old: &Path, new: &Path) -> io::Result<()> {
    for entry in fs::read_dir(new)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let old = old.join(entry.file_name());
        let metadata = match old.symlink_metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_file() {
            preserve_permissions(&open_image(&old)?, &open_image(&entry.path())?)?;
        }
    }
    Ok(())
}

/// Gives `new` the owner's access and preserves the group and access of `old`.
#[cfg(any(feature = "daemon", test))]
fn preserve_permissions(old: &File, new: &File) -> io::Result<()> {
    let original = old.metadata()?;
    apply_permissions(
        new,
        original.gid(),
        0o700 | (original.mode() & 0o077),
        |file, group| {
            Ok(rustix::fs::fchown(
                file,
                None,
                Some(rustix::process::Gid::from_raw(group)),
            )?)
        },
    )
}

/// Applies `group` to `new` through `assign_group` before exposing `mode` to that group.
#[cfg(any(feature = "daemon", test))]
fn apply_permissions(
    new: &File,
    group: u32,
    mode: u32,
    assign_group: impl FnOnce(&File, u32) -> io::Result<()>,
) -> io::Result<()> {
    let current = new.metadata()?;
    let group_changed = current.gid() != group;
    let mode_changed = current.mode() & 0o7777 != mode;
    if group_changed {
        assign_group(new, group)?;
    }
    if mode_changed {
        new.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    if group_changed || mode_changed {
        new.sync_all()?;
    }
    Ok(())
}

impl CopyStamp {
    /// Whether this stamp identifies both a bundle and the daemon inside it.
    pub(crate) const fn is_bundle(&self) -> bool {
        self.daemon.is_some() && self.bundle.is_some()
    }
    /// Reads the same kind of copy again at `entry`.
    pub(crate) fn read_again(&self, entry: &Path) -> io::Result<Self> {
        Self::read(entry, self.daemon.as_deref())
    }

    /// Opens the executable at `entry` or inside its `daemon` bundle without following links.
    pub(crate) fn read(entry: &Path, daemon: Option<&str>) -> io::Result<Self> {
        let binary = if let Some(name) = daemon {
            bundle_binary(entry, name)?
        } else {
            entry.to_owned()
        };
        let metadata = open_image(&binary)?.metadata()?;
        let file = (metadata.dev(), metadata.ino());
        let (identity, bundle) = if daemon.is_some() {
            let directory = open_bundle(entry)?.metadata()?;
            (
                (directory.dev(), directory.ino()),
                Some(BundleStamp {
                    bytes: directory.len(),
                    modified: (directory.mtime(), directory.mtime_nsec()),
                    changed: (directory.ctime(), directory.ctime_nsec()),
                }),
            )
        } else {
            (file, None)
        };
        Ok(Self {
            entry: identity,
            daemon: daemon.map(str::to_owned),
            file,
            bytes: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
            bundle,
        })
    }

    /// Matches `entry` across a rename and reboot, ignoring ctime and device numbers.
    /// Recovery also checks the bytes or bundle signature before using a fresh
    /// stamp to compare exact identities within this boot.
    ///
    /// # Errors
    ///
    /// Returns the file system error when a fresh stamp cannot be read.
    pub(crate) fn matches_after_exchange(&self, entry: &Path) -> io::Result<bool> {
        let now = self.read_again(entry)?;
        Ok(now.entry.1 == self.entry.1
            && now.file.1 == self.file.1
            && now.bytes == self.bytes
            && now.modified == self.modified
            && now
                .bundle
                .as_ref()
                .map(|bundle| (bundle.bytes, bundle.modified))
                == self
                    .bundle
                    .as_ref()
                    .map(|bundle| (bundle.bytes, bundle.modified)))
    }

    /// Matches `entry` before moving it, including ctime.
    pub(crate) fn matches_before_exchange(&self, entry: &Path) -> bool {
        Self::read(entry, self.daemon.as_deref()).is_ok_and(|now| &now == self)
    }

    /// Changes the recorded device for a simulated reboot.
    #[cfg(test)]
    pub(crate) fn change_recorded_device(&mut self) {
        self.entry.0 ^= 1;
        self.file.0 ^= 1;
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

#[cfg(test)]
mod permissions_tests {
    use super::*;

    /// A refused group change leaves the candidate's private mode intact.
    #[test]
    fn refusing_the_group_does_not_copy_access_bits() {
        let file = tempfile::tempfile().unwrap();
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .unwrap();
        let different = file.metadata().unwrap().gid().wrapping_add(1);
        let result = apply_permissions(&file, different, 0o775, |_, requested| {
            assert_eq!(requested, different);
            Err(io::ErrorKind::PermissionDenied.into())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(file.metadata().unwrap().mode() & 0o7777, 0o700);
    }
}
