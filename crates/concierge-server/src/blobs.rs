//! Where blobs live on disk: a `blobs` directory beside the database, one
//! directory per Account, and in it a directory for the first two hex
//! digits of each hash (ADR 0074).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axum::body::{Body, Bytes};
use concierge_core::AccountId;
use concierge_event::BlobHash;
use tokio::fs::File;
use tokio::io::AsyncReadExt as _;

/// The name of the directory beside the database.
const DIRECTORY: &str = "blobs";

/// The blobs directory.
#[derive(Debug, Clone)]
pub(crate) struct BlobFiles {
    root: PathBuf,
}

impl BlobFiles {
    /// The blobs of the server whose database is at `database`.
    pub(crate) fn beside(database: &Path) -> Self {
        let directory = database
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        Self {
            root: directory.join(DIRECTORY),
        }
    }

    /// Where the blob `hash` of `account` is kept.
    pub(crate) fn path(&self, account: AccountId, hash: &BlobHash) -> PathBuf {
        let [first, ..] = hash.as_bytes();
        self.root
            .join(account.to_string())
            .join(format!("{first:02x}"))
            .join(hash.to_string())
    }

    /// Removes the file of the blob `hash` of `account`. A file that isn't
    /// there is nothing to remove.
    pub(crate) fn remove(&self, account: AccountId, hash: &BlobHash) -> io::Result<()> {
        match fs::remove_file(self.path(account, hash)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Removes every blob of `account` from disk. A directory that isn't
    /// there is nothing to remove.
    pub(crate) fn remove_account(&self, account: AccountId) -> io::Result<()> {
        match fs::remove_dir_all(self.root.join(account.to_string())) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Removes the files of uploads that never finished, which a server
    /// stopped in the middle of one leaves in the Accounts' directories.
    pub(crate) fn remove_partials(&self) -> io::Result<()> {
        for account in directories(&self.root)? {
            for prefix in directories(&account)? {
                for entry in fs::read_dir(&prefix)? {
                    let path = entry?.path();
                    if is_partial(&path) {
                        fs::remove_file(&path)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Removes the blob files `recorded` doesn't vouch for, with the prefix
    /// directories that empties, and says how many files went. Files of
    /// uploads in progress, which are hidden, and anything not named like a
    /// blob stay. A file whose upload finished after its row was deleted,
    /// or whose removal failed, would otherwise stay for good.
    pub(crate) fn remove_unrecorded(
        &self,
        mut recorded: impl FnMut(AccountId, &BlobHash) -> bool,
    ) -> io::Result<usize> {
        let mut removed = 0;
        for directory in directories(&self.root)? {
            let Some(account) = name_of(&directory).and_then(|name| name.parse().ok()) else {
                continue;
            };
            let prefixes = directories(&directory).unwrap_or_else(|error| {
                tracing::warn!(%error, path = %directory.display(), "couldn't read a blob directory");
                Vec::new()
            });
            for prefix in prefixes {
                removed += sweep_prefix(&prefix, account, &mut recorded);
                // Not empty, or already gone: either way it stays.
                let _ = fs::remove_dir(&prefix);
            }
        }
        Ok(removed)
    }

    /// The directory itself, for the error that names it.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

/// How many bytes one read of a blob's file takes.
const CHUNK: usize = 64 * 1024;

/// The bytes of `file` as a response body, read as it is sent.
pub(crate) fn body_of(file: File) -> Body {
    let chunks = futures_util::stream::unfold(Some(file), |file| async move {
        let mut file = file?;
        let mut chunk = vec![0; CHUNK];
        match file.read(&mut chunk).await {
            Ok(0) => None,
            Ok(read) => {
                chunk.truncate(read);
                Some((Ok(Bytes::from(chunk)), Some(file)))
            }
            // The answer is cut short; the client sees a broken download.
            Err(error) => Some((Err(error), None)),
        }
    });
    Body::from_stream(chunks)
}

/// The directories directly in `parent`, or none when it isn't there.
fn directories(parent: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            found.push(path);
        }
    }
    Ok(found)
}

/// Removes the files in `prefix` that `recorded` doesn't vouch for. One that
/// can't be read or removed is logged and left, and the sweep goes on: the
/// server must start, and the next start tries again.
fn sweep_prefix(
    prefix: &Path,
    account: AccountId,
    recorded: &mut impl FnMut(AccountId, &BlobHash) -> bool,
) -> usize {
    let entries = match fs::read_dir(prefix) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(%error, path = %prefix.display(), "couldn't read a blob directory");
            return 0;
        }
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let hash = name_of(&path).and_then(|name| name.parse::<BlobHash>().ok());
        let Some(hash) = hash.filter(|hash| !recorded(account, hash)) else {
            continue;
        };
        match fs::remove_file(&path) {
            Ok(()) => {
                removed += 1;
                tracing::debug!(%account, %hash, "removed a blob file nothing records");
            }
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "couldn't remove a blob file nothing records");
            }
        }
    }
    removed
}

/// The last part of `path` as text.
fn name_of(path: &Path) -> Option<&str> {
    path.file_name().and_then(|name| name.to_str())
}

/// Whether `path` is named like the file of an upload in progress.
fn is_partial(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'));
    hidden
        && path
            .extension()
            .is_some_and(|extension| extension == "part")
}

/// A file being written, which is removed again unless it was kept, so a
/// refused or abandoned upload leaves nothing behind.
#[derive(Debug)]
pub(crate) struct Partial {
    path: PathBuf,
    kept: bool,
}

impl Partial {
    /// A file at `path` that doesn't exist yet.
    pub(crate) const fn at(path: PathBuf) -> Self {
        Self { path, kept: false }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Leaves the file alone: it was renamed into place.
    pub(crate) const fn keep(&mut self) {
        self.kept = true;
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        if !self.kept {
            // It may not have been made, or may be gone already.
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_core::AccountId;
    use concierge_event::BlobHash;
    use uuid::Uuid;

    use super::{BlobFiles, Partial};

    #[test]
    fn a_blob_is_filed_under_its_account_and_the_start_of_its_hash() {
        let files = BlobFiles::beside(Path::new("/srv/concierge/concierge.db"));
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let hash = BlobHash::of(b"abc");
        assert_eq!(
            files.path(account, &hash),
            Path::new("/srv/concierge/blobs")
                .join(account.to_string())
                .join("ba")
                .join(hash.to_string())
        );
    }

    #[test]
    fn a_database_in_the_working_directory_keeps_its_blobs_there_too() {
        let files = BlobFiles::beside(Path::new("concierge.db"));
        assert_eq!(files.root(), Path::new("./blobs"));
    }

    #[test]
    fn leftover_partial_files_are_removed_and_blobs_stay() {
        let dir = tempfile::tempdir().unwrap();
        let files = BlobFiles::beside(&dir.path().join("concierge.db"));
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let blob = files.path(account, &BlobHash::of(b"abc"));
        let prefix = blob.parent().unwrap();
        std::fs::create_dir_all(prefix).unwrap();
        std::fs::write(&blob, b"abc").unwrap();
        let partial = prefix.join(".ba7816bf.0123.part");
        std::fs::write(&partial, b"ab").unwrap();

        files.remove_partials().unwrap();

        assert!(blob.exists());
        assert!(!partial.exists());
    }

    #[test]
    fn a_blob_file_with_no_record_goes_and_one_with_a_record_and_a_partial_stay() {
        let dir = tempfile::tempdir().unwrap();
        let files = BlobFiles::beside(&dir.path().join("concierge.db"));
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let (kept, lost) = (BlobHash::of(b"kept"), BlobHash::of(b"lost"));
        for (hash, bytes) in [(kept, &b"kept"[..]), (lost, &b"lost"[..])] {
            let path = files.path(account, &hash);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
        }
        let partial = files.path(account, &lost).with_file_name(".abc.def.part");
        std::fs::write(&partial, b"in progress").unwrap();

        let removed = files.remove_unrecorded(|_, hash| *hash == kept).unwrap();

        assert_eq!(removed, 1);
        assert!(files.path(account, &kept).exists());
        assert!(!files.path(account, &lost).exists());
        assert!(partial.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_the_sweep_cannot_remove_does_not_stop_it() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let files = BlobFiles::beside(&dir.path().join("concierge.db"));
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let (stuck, loose) = (BlobHash::of(b"stuck"), BlobHash::of(b"loose"));
        assert_ne!(stuck.as_bytes()[0], loose.as_bytes()[0]);
        for (hash, bytes) in [(stuck, &b"stuck"[..]), (loose, &b"loose"[..])] {
            let path = files.path(account, &hash);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
        }
        // A directory nobody may write to keeps its file from being removed.
        let locked = files.path(account, &stuck).parent().unwrap().to_owned();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();

        let swept = files.remove_unrecorded(|_, _| false);

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(swept.is_ok());
        assert!(!files.path(account, &loose).exists());
    }

    #[test]
    fn a_prefix_directory_the_sweep_empties_goes_too() {
        let dir = tempfile::tempdir().unwrap();
        let files = BlobFiles::beside(&dir.path().join("concierge.db"));
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let path = files.path(account, &BlobHash::of(b"lost"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"lost").unwrap();

        files.remove_unrecorded(|_, _| false).unwrap();

        assert!(!path.parent().unwrap().exists());
    }

    #[test]
    fn no_blobs_directory_means_no_partial_files() {
        let dir = tempfile::tempdir().unwrap();
        BlobFiles::beside(&dir.path().join("concierge.db"))
            .remove_partials()
            .unwrap();
    }

    #[test]
    fn a_partial_file_goes_unless_it_was_kept() {
        let dir = tempfile::tempdir().unwrap();
        let dropped = dir.path().join("dropped");
        let kept = dir.path().join("kept");
        std::fs::write(&dropped, b"x").unwrap();
        std::fs::write(&kept, b"x").unwrap();
        drop(Partial::at(dropped.clone()));
        let mut partial = Partial::at(kept.clone());
        partial.keep();
        drop(partial);
        assert!(!dropped.exists());
        assert!(kept.exists());
    }
}
