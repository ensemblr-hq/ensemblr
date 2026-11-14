//! Uploads (ADR 0193): how the app gives an Environment on another Machine a
//! file from its own disk, to attach to a Workspace. Rides
//! [`crate::Request::Upload`] (`{"type":"upload","op":"chunk",…}`); the
//! answers are [`crate::Response::UploadStarted`] and
//! [`crate::Response::Done`], a refusal is [`crate::Failure::Upload`]. The
//! finished file is attached with
//! [`crate::AttachmentSource::Uploaded`]. A file that nobody finishes is
//! removed after an hour.

use ensemblr_core::{UploadId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::blob::BlobHash;

/// A request about an upload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum UploadRequest {
    /// Begin one → `UploadStarted`. A `size` over
    /// [`ensemblr_core::attachment::STORE_MAX`] is refused up front with
    /// [`UploadFailure::TooLarge`].
    Start {
        /// The Workspace the file is for.
        workspace: WorkspaceId,
        /// The file's name, as the attachment shows it.
        name: String,
        /// Its size in bytes.
        size: u64,
    },
    /// The next bytes → `Done`: in order, each at most the `chunk` that
    /// `UploadStarted` said.
    Chunk {
        /// The upload.
        upload: UploadId,
        /// Where these bytes start: the size received so far.
        offset: u64,
        /// The bytes, in base64.
        bytes: String,
    },
    /// Check the hash → `Done`; the file is then ready for
    /// [`crate::AttachmentSource::Uploaded`].
    Finish {
        /// The upload.
        upload: UploadId,
        /// The SHA-256 of the whole file.
        hash: BlobHash,
    },
    /// Throw it away → `Done`.
    Abort {
        /// The upload.
        upload: UploadId,
    },
}

/// An upload that began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadStarted {
    /// Its id.
    pub upload: UploadId,
    /// The most bytes one `Chunk` may carry.
    pub chunk: u32,
}

/// Why an upload request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum UploadFailure {
    /// The file is over what an attachment may hold.
    #[error("the file is over {max} bytes")]
    TooLarge {
        /// The most the store takes.
        max: u64,
    },
    /// There is no such upload: it finished, was aborted, or was swept.
    #[error("no such upload")]
    Unknown,
    /// A chunk didn't start where the last one ended.
    #[error("the chunk should start at {expected}")]
    OutOfOrder {
        /// The offset the daemon expected.
        expected: u64,
    },
    /// The bytes received don't hash to what `Finish` said.
    #[error("the bytes received don't match their hash")]
    HashMismatch,
    /// The daemon couldn't write the file.
    #[error("the daemon couldn't write the file")]
    Disk,
}
