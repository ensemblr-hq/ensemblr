//! Files by their hash (ADR 0065).

use concierge_core::TaskId;
use concierge_event::BlobHash;
use serde::{Deserialize, Serialize};

/// Blobs: `PUT {BLOBS_PATH}/{hash}` stores the raw bytes as
/// `application/octet-stream`, answered `204 No Content`; `GET` answers with
/// them. The server checks that the bytes hash to `{hash}`. A `GET` may name
/// a Task, as [`task_blob_path`] builds it, to read a blob another Account
/// holds for a Task the two share.
pub const BLOBS_PATH: &str = "/v1/blobs";
/// Which blobs the Account lacks: `POST` a [`BlobList`], answered with a
/// [`BlobList`] of the ones it doesn't hold.
pub const MISSING_BLOBS_PATH: &str = "/v1/blobs/missing";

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
pub fn task_blob_path(hash: &BlobHash, task: TaskId) -> String {
    format!("{}?task={task}", blob_path(hash))
}

/// Blobs by their hashes, which go on the wire as hex strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobList {
    /// The hashes.
    #[serde(with = "hashes")]
    pub hashes: Vec<BlobHash>,
}

/// A list of [`BlobHash`]es as their hex strings.
mod hashes {
    use concierge_event::BlobHash;
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn serialize<S: Serializer>(
        hashes: &[BlobHash],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(hashes.len()))?;
        for hash in hashes {
            seq.serialize_element(&hash.to_string())?;
        }
        seq.end()
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<BlobHash>, D::Error> {
        Vec::<String>::deserialize(deserializer)?
            .iter()
            .map(|hash| hash.parse().map_err(de::Error::custom))
            .collect()
    }
}
