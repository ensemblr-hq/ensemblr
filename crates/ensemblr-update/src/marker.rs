//! The daemon's durable evidence for an exchanged or pending update.
//!
//! The marker names the transaction (an id bound to the version being
//! installed), where the staged copy was, and the identity of that copy's
//! file or folder, so that anyone who finds the swap half done can tell
//! whether the new copy is at the install path.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::layout::{PrivateDir, STATE_LIMIT};

/// Tells two markers made in one process at one instant apart.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The instance whose socket and history locks authorize the transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Owner {
    pub(crate) uid: u32,
    #[serde(with = "unix_path")]
    pub(crate) data: PathBuf,
    #[serde(with = "unix_path")]
    pub(crate) socket: PathBuf,
}

/// The exact desktop process that asked the daemon to restart the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopProcess {
    pub(crate) pid: i32,
    pub(crate) started: u64,
}

/// Whether to reopen after confirmation, and which desktop to wait for first.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reopen {
    pub(crate) requested: bool,
    pub(crate) desktop: Option<DesktopProcess>,
}

impl From<bool> for Reopen {
    /// Builds a reopen choice without an identified desktop.
    fn from(requested: bool) -> Self {
        Self {
            requested,
            desktop: None,
        }
    }
}

/// What the marker file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    /// This install's id: the version, the process and the time.
    pub id: String,
    /// The version being installed. Only a daemon running this version
    /// confirms the marker.
    pub version: String,
    /// Where the staged copy was before the swap; the old copy may be there
    /// after it.
    #[serde(with = "unix_path")]
    pub incoming: PathBuf,
    /// The device of the staged copy, which a rename keeps.
    pub new_dev: u64,
    /// The inode of the staged copy, which a rename keeps.
    pub new_ino: u64,
    /// Size of the reserved candidate at verification.
    #[serde(default)]
    pub new_size: u64,
    /// Modification time (seconds and nanoseconds) for a regular-file candidate.
    #[serde(default)]
    pub(crate) new_file_mtime: Option<(i64, i64)>,
    /// Inode of the original installed copy.
    #[serde(default)]
    pub old_ino: Option<u64>,
    /// Version of the original installed copy.
    #[serde(default)]
    pub(crate) old_version: String,
    /// Device of the original installed copy, paired with its inode.
    #[serde(default)]
    pub(crate) old_dev: Option<u64>,
    /// The exact daemon or AppImage inspected at the install path.
    #[serde(default)]
    pub(crate) old_stamp: Option<crate::inspect::CopyStamp>,
    /// The exact daemon or AppImage whose staged self-check was used.
    #[serde(default)]
    pub(crate) new_stamp: Option<crate::inspect::CopyStamp>,
    /// Content digest of the installed AppImage before it became the backup.
    #[serde(default)]
    pub(crate) backup_digest: Option<[u8; 32]>,
    /// Digest from the verified staged AppImage, kept across its exchange.
    #[serde(default)]
    pub(crate) candidate_digest: Option<[u8; 32]>,
    /// Trusted requirement of the installed Mac bundle.
    #[serde(default)]
    pub(crate) backup_requirement: Option<String>,
    /// Whether the verified candidate and the backup write the same store formats.
    #[serde(default)]
    pub(crate) rollback: bool,
    /// The installation's owning daemon instance.
    #[serde(default)]
    pub(crate) owner: Option<Owner>,
    /// The boot on which the owner last attempted an unconfirmed start.
    #[serde(default)]
    pub(crate) attempt: Option<String>,
    /// Whether confirmation should reopen the application's window.
    #[serde(default)]
    pub(crate) reopen: bool,
    /// The requesting desktop, when its process identity was available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) desktop: Option<DesktopProcess>,
    /// A rollback was authorized before exchange. Recovery can finish its history.
    #[serde(default)]
    pub(crate) rolling_back: bool,
}

impl Marker {
    /// Whether a marker contains complete copy identities and trusted backup evidence.
    pub(crate) fn has_copy_evidence(&self) -> bool {
        let Some((old, new)) = self.old_stamp.as_ref().zip(self.new_stamp.as_ref()) else {
            return false;
        };
        let proof = if old.is_bundle() {
            new.is_bundle() && self.backup_requirement.is_some()
        } else {
            !new.is_bundle() && self.backup_digest.is_some() && self.candidate_digest.is_some()
        };
        proof
            && self.old_ino.is_some()
            && self.old_dev.is_some()
            && crate::version::parse(&self.old_version)
                .and_then(|old| {
                    crate::version::parse(&self.version)
                        .map(|new| crate::version::is_newer(&new, &old))
                })
                .unwrap_or(false)
    }

    /// A marker for installing `version` from `incoming`. Records the
    /// candidate metadata that commit must recheck just before exchanging it.
    ///
    /// # Errors
    ///
    /// The file system's error when `incoming` can't be read.
    pub fn new(version: &str, incoming: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(incoming)?;
        let armed_at = now_secs();
        Ok(Self {
            id: format!(
                "{version}-{}-{armed_at}-{}-{}",
                std::process::id(),
                nanos(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ),
            version: version.to_owned(),
            incoming: std::path::absolute(incoming)?,
            new_dev: metadata.dev(),
            new_ino: metadata.ino(),
            new_size: metadata.len(),
            new_file_mtime: metadata
                .is_file()
                .then(|| (metadata.mtime(), metadata.mtime_nsec())),
            old_ino: None,
            old_version: String::new(),
            old_dev: None,
            old_stamp: None,
            new_stamp: None,
            backup_digest: None,
            candidate_digest: None,
            backup_requirement: None,
            rollback: false,
            owner: None,
            attempt: None,
            reopen: false,
            desktop: None,
            rolling_back: false,
        })
    }

    /// Whether the candidate still has the device, inode and size recorded
    /// before verification.
    pub(crate) fn candidate_unchanged(&self) -> io::Result<bool> {
        let metadata = fs::symlink_metadata(&self.incoming)?;
        Ok(metadata.dev() == self.new_dev
            && metadata.len() == self.new_size
            && self.matches_candidate(&metadata))
    }

    /// Whether `path` is the staged copy, wherever the swap left it.
    ///
    /// # Errors
    ///
    /// Returns the error if the path or its stamp cannot be read.
    pub fn is_new_copy(&self, path: &Path) -> io::Result<bool> {
        if !self.matches_candidate(&fs::symlink_metadata(path)?) {
            return Ok(false);
        }
        self.new_stamp
            .as_ref()
            .map_or(Ok(true), |stamp| stamp.matches_after_exchange(path))
    }

    /// Matches an inode across reboots and checks the recorded file metadata
    /// so an in-place overwrite cannot be mistaken for the committed candidate.
    pub(crate) fn matches_candidate(&self, metadata: &fs::Metadata) -> bool {
        metadata.ino() == self.new_ino
            && if let Some(mtime) = self.new_file_mtime {
                metadata.is_file()
                    && metadata.len() == self.new_size
                    && (metadata.mtime(), metadata.mtime_nsec()) == mtime
            } else {
                !metadata.is_file() || self.new_size == 0 || metadata.len() == self.new_size
            }
    }
}

/// The device and inode of the file or folder at `path`, not following a
/// symlink.
///
/// # Errors
///
/// The file system's error when `path` can't be read.
pub fn identity(path: &Path) -> io::Result<(u64, u64)> {
    let meta = fs::symlink_metadata(path)?;
    Ok((meta.dev(), meta.ino()))
}

/// Seconds since the epoch.
#[must_use]
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The sub-second part of the clock, to tell two installs in one second
/// apart.
fn nanos() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos())
}

/// Writes `bytes` to `path` so that either the old content or all of the new
/// is there after a crash: through a temporary file that is synced, renamed
/// into place, and then the folder is synced.
///
/// # Errors
///
/// The file system's error when any step fails.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (directory, name) = state_file(path)?;
    directory.write(name, bytes, STATE_LIMIT)
}

/// Arms the marker.
///
/// # Errors
///
/// The file system's error when the marker can't be written.
pub fn arm(path: &Path, marker: &Marker) -> io::Result<()> {
    let bytes = serde_json::to_vec(marker).map_err(io::Error::other)?;
    write_atomic(path, &bytes)
}

/// Reads the marker. `None` when there is none.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidData`] when the file isn't a marker, and the file
/// system's error when it can't be read.
pub fn read(path: &Path) -> io::Result<Option<Marker>> {
    let bytes = state_file(path).and_then(|(directory, name)| directory.read(name, STATE_LIMIT));
    decode(bytes)
}

/// Decodes the result of reading the marker without treating invalid data as absent.
pub(crate) fn decode(bytes: io::Result<Vec<u8>>) -> io::Result<Option<Marker>> {
    match bytes {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Opens a state file's private parent and returns that handle and the leaf name.
fn state_file(path: &Path) -> io::Result<(PrivateDir, &std::ffi::OsStr)> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    Ok((PrivateDir::open(parent, false)?, name))
}

/// Removes the marker and syncs its parent before its backup can be deleted.
///
/// # Errors
///
/// The file system's error when removal or directory sync fails.
pub fn clear(path: &Path) -> io::Result<()> {
    let (directory, name) = state_file(path)?;
    directory.remove(name, STATE_LIMIT)
}

/// Removes `path` and calls `sync` to persist its removal.
#[cfg(test)]
fn clear_with(path: &Path, sync: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => sync(path),
    }
}

/// Encodes Unix paths losslessly while continuing to read UTF-8 path records.
pub(crate) mod unix_path {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StoredPath {
        Text(String),
        Bytes(Vec<u8>),
    }

    /// Writes `path` as a string when possible and as Unix bytes otherwise.
    pub(crate) fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        match path.to_str() {
            Some(text) => serializer.serialize_str(text),
            None => path.as_os_str().as_encoded_bytes().serialize(serializer),
        }
    }

    /// Reads the string or Unix byte representation of a path.
    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(reader: D) -> Result<PathBuf, D::Error> {
        Ok(match StoredPath::deserialize(reader)? {
            StoredPath::Text(text) => text.into(),
            StoredPath::Bytes(bytes) => OsString::from_vec(bytes).into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder with a staged file in it.
    fn staged() -> (tempfile::TempDir, PathBuf) {
        let folder = crate::test_support::private_tempdir();
        let path = folder.path().join("staged");
        fs::write(&path, "new").expect("staged");
        (folder, path)
    }

    #[test]
    fn a_marker_is_armed_read_and_cleared() {
        let (folder, staged) = staged();
        let path = folder.path().join("pending");
        assert_eq!(read(&path).expect("read"), None);
        let marker = Marker::new("0.3.1", &staged).expect("marker");
        arm(&path, &marker).expect("armed");
        assert_eq!(read(&path).expect("read"), Some(marker));
        clear(&path).expect("cleared");
        assert_eq!(read(&path).expect("read"), None);
        clear(&path).expect("clearing twice is fine");
    }

    #[test]
    fn clearing_a_marker_syncs_after_unlink_and_reports_a_sync_failure() {
        let (folder, staged) = staged();
        let path = folder.path().join("pending");
        arm(&path, &Marker::new("0.3.1", &staged).expect("marker")).expect("armed");
        let result = clear_with(&path, |removed| {
            assert_eq!(removed, path);
            assert!(!removed.exists());
            Err(io::Error::other("injected sync failure"))
        });
        assert!(result.is_err());
    }

    #[test]
    fn the_staged_copy_is_recognised_wherever_it_is_renamed_to() {
        let (folder, staged) = staged();
        let marker = Marker::new("0.3.1", &staged).expect("marker");
        let elsewhere = folder.path().join("elsewhere");
        fs::rename(&staged, &elsewhere).expect("renamed");
        assert!(marker.is_new_copy(&elsewhere).unwrap());
        fs::write(&staged, "other").expect("another file at the old path");
        assert!(!marker.is_new_copy(&staged).unwrap());
    }

    #[test]
    fn a_changed_device_id_only_invalidates_same_boot_verification() {
        let (_folder, path) = staged();
        let mut marker = Marker::new("0.3.1", &path).expect("marker");
        marker.new_dev ^= 1;
        assert!(marker.is_new_copy(&path).unwrap());
        assert!(!marker.candidate_unchanged().expect("metadata"));
    }

    #[test]
    fn the_candidate_file_size_is_part_of_its_identity() {
        let (_folder, path) = staged();
        let mut marker = Marker::new("0.3.1", &path).expect("marker");
        marker.new_size += 1;
        assert!(!marker.is_new_copy(&path).unwrap());
    }

    #[test]
    fn two_markers_for_one_version_have_different_ids() {
        let (_folder, staged) = staged();
        let first = Marker::new("0.3.1", &staged).expect("marker");
        let second = Marker::new("0.3.1", &staged).expect("marker");
        assert_ne!(first.id, second.id);
        assert!(first.id.starts_with("0.3.1-"));
    }

    #[test]
    fn a_file_that_is_not_a_marker_is_invalid_data() {
        let folder = crate::test_support::private_tempdir();
        let path = folder.path().join("pending");
        fs::write(&path, "oops").expect("written");
        let error = read(&path).expect_err("invalid");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
