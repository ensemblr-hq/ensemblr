//! Files by their hash (ADR 0065).

use ensemblr_event::BlobHash;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Blobs: `PUT {BLOBS_PATH}/{hash}` stores the raw bytes as
/// `application/octet-stream`, answered `204 No Content`; `GET` answers with
/// them. The server checks that the bytes hash to `{hash}`. A `GET` may name
/// a Task, as [`task_blob_path`] builds it, to read a blob another Account
/// holds for a Task the two share.
pub const BLOBS_PATH: &str = "/v1/blobs";
/// Which blobs the Account lacks: `POST` a [`BlobList`], answered with a
/// [`BlobList`] of the ones it doesn't hold.
pub const MISSING_BLOBS_PATH: &str = "/v1/blobs/missing";

/// The largest blob a server may keep, and so the most bytes a download
/// takes before it stops: a server or network that sends more can't fill
/// the Machine's disk. A server's `limits.file` can't be set above it.
pub const MAX_BLOB_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// The path of the blob `hash`.
#[must_use]
pub fn blob_path(hash: &BlobHash) -> String {
    format!("{BLOBS_PATH}/{hash}")
}

/// The path that reads the blob `hash` for `task`. When the asking Account
/// doesn't hold the blob, the server answers with the copy of another
/// Account that shares `task`, if one of that Task's `files` events names it
/// (ADR 0086).
#[must_use]
pub fn task_blob_path(hash: &BlobHash, task: Uuid) -> String {
    format!("{}?task={task}", blob_path(hash))
}

/// Blobs by their hashes, which go on the wire as hex strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobList {
    /// The hashes.
    #[serde(with = "super::texts")]
    pub hashes: Vec<BlobHash>,
}
