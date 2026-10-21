//! Sending files to the Sync server as blobs, and fetching them back
//! (ADR 0074).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use concierge_core::TaskId;
use concierge_event::BlobHash;
use concierge_sync::client::SyncError;
use concierge_sync::wire::{BlobList, ErrorKind};

use crate::sync::ServerSession;

/// How many hashes one question about missing blobs holds.
const MISSING_BATCH: usize = 500;

/// A file to send: its hash, its length and where it is.
#[derive(Debug, Clone)]
pub(super) struct Outgoing {
    pub(super) hash: BlobHash,
    pub(super) size: u64,
    pub(super) path: PathBuf,
}

/// What came of sending one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sent {
    /// The Account holds the blob now.
    Stored,
    /// The file is over the server's limit on one file: it stays here.
    TooLarge,
    /// The file couldn't be sent for a reason that is its own: it changed
    /// while it was read, or the Account is full. The next pass tries
    /// again, and nothing says anything about it meanwhile.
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

/// Sends the blob of `file`, if the Account lacks it, and says how it went.
pub(super) async fn send_one(
    server: &ServerSession,
    limit: Option<u64>,
    file: Outgoing,
) -> Result<Sent, SyncError> {
    let sent = send(server, limit, std::slice::from_ref(&file)).await?;
    Ok(sent.into_iter().next().unwrap_or(Sent::Left))
}

/// Sends the blobs of `files` the Account lacks, in order, and says how
/// each went. A file over `limit` isn't sent: it is too large without the
/// server being asked. A server that can't be reached, or one that signed
/// this Machine out, is an error, and nothing is known of the files after
/// it.
pub(super) async fn send(
    server: &ServerSession,
    limit: Option<u64>,
    files: &[Outgoing],
) -> Result<Vec<Sent>, SyncError> {
    let mut asked: Vec<BlobHash> = Vec::new();
    let mut results: Vec<Sent> = files
        .iter()
        .map(|file| {
            if limit.is_some_and(|limit| file.size > limit) {
                Sent::TooLarge
            } else {
                if !asked.contains(&file.hash) {
                    asked.push(file.hash);
                }
                Sent::Left
            }
        })
        .collect();
    let missing = missing(server, &asked).await?;
    let mut uploaded: HashSet<BlobHash> = HashSet::new();
    for (file, result) in files.iter().zip(&mut results) {
        if *result == Sent::TooLarge {
            continue;
        }
        if !missing.contains(&file.hash) || uploaded.contains(&file.hash) {
            *result = Sent::Stored;
            continue;
        }
        match server
            .client
            .put_blob(&server.token, &file.hash, &file.path)
            .await
        {
            Ok(()) => {
                uploaded.insert(file.hash);
                *result = Sent::Stored;
            }
            Err(error) => *result = refusal(&error, &file.path)?,
        }
    }
    Ok(results)
}

/// What a refused upload of the file at `path` means for it, or the error
/// when it means the server can't be used at all.
fn refusal(error: &SyncError, path: &Path) -> Result<Sent, SyncError> {
    match error.kind() {
        Some(ErrorKind::TooLarge) => Ok(Sent::TooLarge),
        Some(ErrorKind::AccountFull | ErrorKind::InvalidRequest) => {
            tracing::warn!(path = %path.display(), %error, "the Sync server didn't take a file");
            Ok(Sent::Left)
        }
        _ if matches!(error, SyncError::Local { .. }) => {
            tracing::warn!(path = %path.display(), %error, "couldn't read a file to send it");
            Ok(Sent::Left)
        }
        _ => Err(error.clone()),
    }
}

/// Which of `hashes` the Account lacks.
async fn missing(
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

/// Downloads the blob `hash` to `destination`, through a temporary file
/// beside it that is renamed into place once its bytes hash to `hash`.
pub(super) async fn fetch(
    server: &ServerSession,
    hash: &BlobHash,
    destination: &Path,
) -> Result<(), SyncError> {
    server
        .client
        .get_blob(&server.token, hash, destination)
        .await
}

/// Downloads the blob `hash` of a file in `task` to `destination`, as
/// [`fetch`] does. A Task another Account shares with this one has blobs
/// that Account holds, which the server hands out for the Task (ADR 0066).
pub(super) async fn fetch_for_task(
    server: &ServerSession,
    hash: &BlobHash,
    task: TaskId,
    destination: &Path,
) -> Result<(), SyncError> {
    server
        .client
        .get_task_blob(&server.token, hash, task, destination)
        .await
}
