//! The marker file: present from the moment a swap is armed until the new
//! daemon has started. The watchdog decides the swap's fate by what it says
//! and by what is on disk.
//!
//! The marker names the transaction (an id bound to the version being
//! installed), where the staged copy was, and the identity of that copy's
//! file or folder, so that anyone who finds the swap half done can tell
//! whether the new copy is at the install path.

use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Tells two markers made in one process at one instant apart.
static COUNTER: AtomicU64 = AtomicU64::new(0);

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
    pub incoming: PathBuf,
    /// The device of the staged copy, which a rename keeps.
    pub new_dev: u64,
    /// The inode of the staged copy, which a rename keeps.
    pub new_ino: u64,
    /// When the swap was armed, in seconds since the epoch.
    pub armed_at: u64,
}

impl Marker {
    /// A marker for installing `version` from `incoming`, identifying the
    /// staged copy by its device and inode.
    ///
    /// # Errors
    ///
    /// The file system's error when `incoming` can't be read.
    pub fn new(version: &str, incoming: &Path) -> io::Result<Self> {
        let (new_dev, new_ino) = identity(incoming)?;
        let armed_at = now_secs();
        Ok(Self {
            id: format!(
                "{version}-{}-{armed_at}-{}-{}",
                std::process::id(),
                nanos(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ),
            version: version.to_owned(),
            incoming: incoming.to_owned(),
            new_dev,
            new_ino,
            armed_at,
        })
    }

    /// Whether `path` is the staged copy, wherever the swap left it.
    #[must_use]
    pub fn is_new_copy(&self, path: &Path) -> bool {
        identity(path).is_ok_and(|identity| identity == (self.new_dev, self.new_ino))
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
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = path.with_added_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    File::open(folder)?.sync_all()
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
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Removes the marker. One that is already gone is not an error.
///
/// # Errors
///
/// The file system's error when removal fails for any reason but the file
/// not being there.
pub fn clear(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder with a staged file in it.
    fn staged() -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().expect("scratch folder");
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
    fn the_staged_copy_is_recognised_wherever_it_is_renamed_to() {
        let (folder, staged) = staged();
        let marker = Marker::new("0.3.1", &staged).expect("marker");
        let elsewhere = folder.path().join("elsewhere");
        fs::rename(&staged, &elsewhere).expect("renamed");
        assert!(marker.is_new_copy(&elsewhere));
        fs::write(&staged, "other").expect("another file at the old path");
        assert!(!marker.is_new_copy(&staged));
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
        let folder = tempfile::tempdir().expect("scratch folder");
        let path = folder.path().join("pending");
        fs::write(&path, "oops").expect("written");
        let error = read(&path).expect_err("invalid");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
