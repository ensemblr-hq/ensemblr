//! Sending files to the Sync server as blobs, and fetching them back
//! (ADR 0074).
//!
//! A file goes encrypted (ADR 0098): [`send_sealed`] seals it with a key of
//! its own, made from the writing Account's key and the file's hash, and
//! names the blob by the hash of what the server stores. The event that
//! records the file carries both, and [`fetch_sealed`] opens the blob with
//! them and checks it holds the bytes the event says.

use std::collections::HashSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_core::TaskId;
use concierge_event::{BlobHash, BlobRef, BlobSeal};
use ensemblr_crypto::{AccountKey, BlobKey, blob_key};
use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::{BlobList, ErrorKind};

use super::disk;
use super::error::FilesError;
use crate::account::AccountKeys;
use crate::sync::ServerSession;

/// How many hashes one question about missing blobs holds.
const MISSING_BATCH: usize = 500;

/// A file to send: its hash, its length and where it is.
#[derive(Debug, Clone)]
pub(super) struct Outgoing {
    pub(super) hash: BlobHash,
    pub(super) size: u64,
    /// The directory the file is under, which a Task may write in.
    pub(super) root: PathBuf,
    /// Where the file is under [`Outgoing::root`].
    pub(super) relative: PathBuf,
}

impl Outgoing {
    /// Where the file is, to name it.
    fn path(&self) -> PathBuf {
        self.root.join(&self.relative)
    }
}

/// What came of sending one file, encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sealed {
    /// The Account holds the file's blob, which this seal names and opens.
    Stored(BlobSeal),
    /// The file is over the server's limit on one file: it stays here.
    TooLarge,
    /// The file couldn't be sent for a reason that is its own: it changed
    /// since it was hashed, or the Account is full, or it is locked here.
    /// The next pass tries again, and nothing says anything about it
    /// meanwhile.
    Left,
}

/// What the server says its limit on one file is, which is `None` when it
/// has none, or `None` for the whole answer when it can't be asked.
/// [`FileSync::file_limit`](super::FileSync::file_limit) keeps the answer for
/// a while.
pub(super) async fn ask_limit(server: &ServerSession) -> Option<Option<u64>> {
    match server.client.server_info().await {
        Ok(info) => Some(info.max_file),
        Err(error) => {
            tracing::debug!(%error, "couldn't ask the Sync server for its limit on one file");
            None
        }
    }
}

/// The most bytes a file may hold for its blob to fit under the server's
/// `limit` on one file, once sealing adds its tag.
pub(super) fn plain_limit(limit: Option<u64>) -> Option<u64> {
    limit.map(|limit| limit.saturating_sub(BlobKey::OVERHEAD))
}

/// Sends `file` encrypted, if the Account lacks its blob, as
/// [`send_sealed`] does.
pub(super) async fn send_sealed_one(
    server: &ServerSession,
    limit: Option<u64>,
    data: &Path,
    file: Outgoing,
) -> Result<Sealed, FilesError> {
    let sent = send_sealed(server, limit, data, std::slice::from_ref(&file)).await?;
    Ok(sent.into_iter().next().unwrap_or(Sealed::Left))
}

/// Sends `files` encrypted with the keys of the session's Account, the one
/// writing (ADR 0098), and says how each went, in order. Each is read and
/// sealed to learn its blob's name; the server is asked which names it
/// lacks; those are sealed again into a file in the staging directory under
/// `data`, uploaded and removed. A file whose bytes no longer hash to its
/// [`Outgoing::hash`] is left for the next pass. A server that can't be
/// reached, or one that signed this Machine out, is an error.
///
/// shortcut: a file is sealed in memory, as AES-256-GCM-SIV needs all of
/// it; files are bounded by the server's limit, but one with no limit
/// could be large. Stream it in chunks if that bites.
pub(super) async fn send_sealed(
    server: &ServerSession,
    limit: Option<u64>,
    data: &Path,
    files: &[Outgoing],
) -> Result<Vec<Sealed>, FilesError> {
    let Some(keys) = server.keys.clone() else {
        tracing::debug!(account = %server.account, "the Account is locked here, so its files wait");
        return Ok(vec![Sealed::Left; files.len()]);
    };
    let mut results = seal_all(&keys, plain_limit(limit), files).await?;
    let mut names: Vec<BlobHash> = Vec::new();
    for result in &results {
        if let Sealed::Stored(seal) = result
            && !names.contains(&seal.name)
        {
            names.push(seal.name);
        }
    }
    let missing = missing(server, &names).await?;
    let mut uploaded: HashSet<BlobHash> = HashSet::new();
    let mut staging: Option<PathBuf> = None;
    for (file, result) in files.iter().zip(&mut results) {
        let Sealed::Stored(seal) = *result else {
            continue;
        };
        if !missing.contains(&seal.name) || uploaded.contains(&seal.name) {
            continue;
        }
        let directory = if let Some(directory) = &staging {
            directory.clone()
        } else {
            let data = data.to_owned();
            let directory = disk::blocking(move || disk::staging(&data)).await??;
            staging = Some(directory.clone());
            directory
        };
        *result = upload(server, &keys, file, seal, &directory).await?;
        if *result == Sealed::Stored(seal) {
            uploaded.insert(seal.name);
        }
    }
    Ok(results)
}

/// What sealing each of `files` says of it: the seal its blob would have,
/// or that it is over `limit` or can't be sent now.
async fn seal_all(
    keys: &Arc<AccountKeys>,
    limit: Option<u64>,
    files: &[Outgoing],
) -> Result<Vec<Sealed>, FilesError> {
    let mut results = Vec::with_capacity(files.len());
    for file in files {
        if limit.is_some_and(|limit| file.size > limit) {
            results.push(Sealed::TooLarge);
            continue;
        }
        let (keys, read) = (Arc::clone(keys), file.clone());
        let sealed = disk::blocking(move || seal_file(keys.key(), &read)).await?;
        results.push(sealed.map_or(Sealed::Left, |(seal, _)| Sealed::Stored(seal)));
    }
    Ok(results)
}

/// Seals `file` again into a file in `directory`, uploads it as the blob
/// `seal` names, and removes it, however the upload went. Returns what came
/// of it.
///
/// # Errors
///
/// A [`FilesError`] when the server can't be used.
async fn upload(
    server: &ServerSession,
    keys: &Arc<AccountKeys>,
    file: &Outgoing,
    seal: BlobSeal,
    directory: &Path,
) -> Result<Sealed, FilesError> {
    let temporary = disk::temporary_in(directory);
    let (keys, read, written) = (Arc::clone(keys), file.clone(), temporary.clone());
    let staged = disk::blocking(move || stage_sealed(keys.key(), &read, seal, &written)).await?;
    let put = match staged {
        Ok(()) => {
            server
                .client
                .put_blob(&server.token, &seal.name, &temporary)
                .await
        }
        Err(reason) => {
            tracing::debug!(path = %file.path().display(), reason, "left a file for the next pass");
            let _ = tokio::fs::remove_file(&temporary).await;
            return Ok(Sealed::Left);
        }
    };
    let _ = tokio::fs::remove_file(&temporary).await;
    match put {
        Ok(()) => Ok(Sealed::Stored(seal)),
        Err(error) => Ok(refusal(&error, &file.path())?),
    }
}

/// The bytes of `file`, read from its root without following a link.
///
/// # Errors
///
/// What opening or reading it failed with.
fn read_below(file: &Outgoing) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    disk::open_below(&file.root, &file.relative)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The seal of `file` under `account`, and its encrypted bytes, or `None`
/// when it can't be read or no longer holds what [`Outgoing::hash`] says.
fn seal_file(account: &AccountKey, file: &Outgoing) -> Option<(BlobSeal, Vec<u8>)> {
    let bytes = match read_below(file) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(path = %file.path().display(), %error, "couldn't read a file to send it");
            return None;
        }
    };
    if BlobHash::of(&bytes) != file.hash {
        tracing::debug!(path = %file.path().display(), "a file changed since it was read; the next pass sends it");
        return None;
    }
    let key = blob_key(account, file.hash.as_bytes());
    let sealed = match key.seal(&bytes) {
        Ok(sealed) => sealed,
        Err(error) => {
            tracing::warn!(path = %file.path().display(), %error, "couldn't encrypt a file to send it");
            return None;
        }
    };
    let seal = BlobSeal {
        name: BlobHash::of(&sealed),
        key: key.to_bytes(),
    };
    Some((seal, sealed))
}

/// Writes the encrypted bytes of `file` to a new private file at `path`,
/// if they are still the ones `expected` names.
fn stage_sealed(
    account: &AccountKey,
    file: &Outgoing,
    expected: BlobSeal,
    path: &Path,
) -> Result<(), &'static str> {
    let (seal, sealed) = seal_file(account, file).ok_or("it can't be read or changed")?;
    if seal != expected {
        return Err("it changed since it was read");
    }
    disk::create_private(path)
        .and_then(|mut staged| staged.write_all(&sealed))
        .map_err(|_| "its encrypted copy couldn't be written")
}

/// Downloads the blob `blob` names to `destination`, decrypted (ADR 0098):
/// the encrypted bytes go to a temporary file beside it, which is opened
/// with the event's key, checked against the event's hash, and written into
/// place. For a file in `task`, a Task another Account shares with this
/// one has blobs that Account holds, which the server hands out for the
/// Task (ADR 0086). A blob the event gives no key to, as one written before
/// blobs were encrypted, or one that doesn't open to the bytes the event
/// says, is an error about that file alone. `server` is the session the blob
/// is asked from.
///
/// # Errors
///
/// A [`FilesError`] when the blob can't be fetched, opened or written.
///
/// The encrypted copy is removed either way, and may not exist.
pub(super) async fn fetch_sealed(
    server: &ServerSession,
    blob: &BlobRef,
    task: Option<TaskId>,
    destination: &Path,
) -> Result<(), FilesError> {
    let Some(seal) = blob.seal else {
        return Err(FilesError::Unreadable(format!(
            "the log names the file {} without the key to its blob, as an event from before blobs were encrypted does",
            blob.hash
        )));
    };
    let directory = destination
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_owned);
    let sealed = disk::temporary_in(&directory);
    let fetched = match task {
        Some(task) => {
            server
                .client
                .get_task_blob(&server.token, &seal.name, task.uuid(), &sealed)
                .await
        }
        None => {
            server
                .client
                .get_blob(&server.token, &seal.name, &sealed)
                .await
        }
    };
    let opened = match fetched {
        Ok(()) => {
            let (source, target, hash) = (sealed.clone(), destination.to_owned(), blob.hash);
            disk::blocking(move || open_into(&source, &seal, hash, &target)).await?
        }
        Err(error) => Err(error.into()),
    };
    let _ = tokio::fs::remove_file(&sealed).await;
    opened
}

/// Opens the encrypted bytes at `sealed` with `seal`'s key and writes them
/// to `destination`, if they hash to `hash`.
fn open_into(
    sealed: &Path,
    seal: &BlobSeal,
    hash: BlobHash,
    destination: &Path,
) -> Result<(), FilesError> {
    let bytes = fs::read(sealed).map_err(|error| FilesError::disk("read", sealed, error))?;
    let plain = BlobKey::from_bytes(seal.key).open(&bytes).map_err(|_| {
        FilesError::Unreadable(format!(
            "the blob of the file {hash} doesn't open with the key its event carries"
        ))
    })?;
    if BlobHash::of(&plain) != hash {
        return Err(FilesError::Unreadable(format!(
            "the blob of the file {hash} opens to other bytes than its event says"
        )));
    }
    disk::write_whole(destination, &plain)
        .map_err(|error| FilesError::disk("write", destination, error))
}

/// What a refused upload of the file at `path` means for it, or the error
/// when it means the server can't be used at all.
fn refusal(error: &SyncError, path: &Path) -> Result<Sealed, SyncError> {
    match error.kind() {
        Some(ErrorKind::TooLarge) => Ok(Sealed::TooLarge),
        Some(ErrorKind::AccountFull | ErrorKind::InvalidRequest) => {
            tracing::warn!(path = %path.display(), %error, "the Sync server didn't take a file");
            Ok(Sealed::Left)
        }
        _ if matches!(error, SyncError::Local { .. }) => {
            tracing::warn!(path = %path.display(), %error, "couldn't read a file to send it");
            Ok(Sealed::Left)
        }
        _ => Err(error.clone()),
    }
}

/// Which of `hashes` the Account of `server` lacks, asked [`MISSING_BATCH`]
/// at a time. Returns them.
///
/// # Errors
///
/// A [`SyncError`] when the server can't be asked.
pub(in crate::sync) async fn missing(
    server: &ServerSession,
    hashes: &[BlobHash],
) -> Result<HashSet<BlobHash>, SyncError> {
    let mut missing = HashSet::new();
    for batch in hashes.chunks(MISSING_BATCH) {
        let asked = BlobList {
            hashes: batch.to_vec(),
        };
        missing.extend(
            server
                .client
                .missing_blobs(&server.token, &asked)
                .await?
                .hashes,
        );
    }
    Ok(missing)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use concierge_event::BlobHash;
    use ensemblr_crypto::AccountKey;

    use super::{Outgoing, seal_file};

    #[test]
    fn a_file_is_not_sealed_through_a_directory_swapped_for_a_link() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "mine").unwrap();
        symlink(outside.path(), root.path().join("sub")).unwrap();
        let outgoing = Outgoing {
            hash: BlobHash::of(b"mine"),
            size: 4,
            root: root.path().to_owned(),
            relative: "sub/secret".into(),
        };

        assert!(seal_file(&AccountKey::from_bytes([1; 32]), &outgoing).is_none());
    }
}
