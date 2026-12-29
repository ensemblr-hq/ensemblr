//! Bytes in place of paths (ADR 0193): what the app asks an Environment for
//! when it draws or opens something on that Environment's disk. An app on
//! another Machine can't read a path the daemon answered with, so it reads
//! the file's bytes through [`crate::Request::Blob`]
//! (`{"type":"blob","blob":"read",…}`) and keeps them on its own disk.
//! Answered with [`crate::Response::BlobStat`] and
//! [`crate::Response::BlobChunk`]; a refusal is [`crate::Failure::Blob`].
//!
//! The daemon checks reach on every read, as it does today before it hands
//! out a path. Existing answers keep their paths (`Media::File`,
//! `TextAnswer.resolved`, `GhAvatar.path`, `AssetFile.path`,
//! `OpenTarget.icon`): the app passes each back in a [`BlobPlace`].

use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_core::review::ContentHash;
use ensemblr_core::{SessionId, WorkspaceId, WorktreeId};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::review::FileRef;

/// The most one [`BlobRequest::Read`] returns: 8 MiB, which is 10.7 MiB as
/// base64, under the frame limit of 16 MiB.
pub const BLOB_CHUNK_MAX: u32 = 8 * 1024 * 1024;

/// Something on the Environment's disk the app draws or opens.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BlobPlace {
    /// A `Media::File { path }` the daemon answered for `session`: a
    /// worktree picture or video, or a fetched picture in the Session's
    /// cache.
    Media {
        /// The Session whose answer holds it.
        session: SessionId,
        /// The path the answer gave.
        path: PathBuf,
    },
    /// A file of the Workspace, under `ReadText`'s rules: picture diffs,
    /// picture previews, Markdown preview images.
    WorkspaceFile {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Its Child worktree the file is read in, as `ReadText` has it;
        /// `None` for the root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
        /// The file.
        file: FileRef,
    },
    /// A side of a picture diff, by its git blob.
    WorkspaceBlob {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The blob.
        hash: ContentHash,
    },
    /// A GitHub avatar `GhAvatar` cached.
    Avatar {
        /// The owner's login.
        owner: String,
    },
    /// A Linear upload `LinearAsset` fetched.
    LinearAsset {
        /// The account it came through.
        account: LinearAccountId,
        /// The upload's address as the description has it.
        url: String,
    },
    /// A picture of a GitHub or GitLab issue (ADR 0314). The daemon fetches
    /// it with the user's sign-in, so it takes only an upload of the issue's
    /// own repository, and only on a repository of its Projects.
    ForgeAsset {
        /// The issue's page.
        url: String,
        /// The picture's address as the description or comment has it.
        address: String,
    },
    /// An Open in target's icon.
    OpenInIcon {
        /// The target's id.
        target: String,
    },
}

/// A request for bytes. Answered with [`crate::Response::BlobStat`] or
/// [`crate::Response::BlobChunk`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "blob", rename_all = "snake_case")]
pub enum BlobRequest {
    /// Its size, type and hash, so the app can skip a read it has cached →
    /// `BlobStat`.
    Stat {
        /// What.
        place: BlobPlace,
    },
    /// Up to `len` bytes from `offset` → `BlobChunk`; refused with
    /// [`BlobFailure::Changed`] if the file's hash isn't `hash` any more.
    Read {
        /// What.
        place: BlobPlace,
        /// The hash `Stat` answered.
        hash: BlobHash,
        /// Where to start.
        offset: u64,
        /// At most this many bytes, and at most [`BLOB_CHUNK_MAX`].
        len: u32,
    },
}

/// The SHA-256 of a whole file, in lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BlobHash(pub String);

impl BlobHash {
    /// The hash of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(format!("{:x}", Sha256::digest(bytes)))
    }
}

/// What a [`BlobPlace`] is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobStat {
    /// Its hash.
    pub hash: BlobHash,
    /// Its size in bytes.
    pub size: u64,
    /// Its media type (`image/png`), when the daemon knows it.
    pub media_type: Option<String>,
}

/// Bytes of a [`BlobPlace`], from `offset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobChunk {
    /// Where they start.
    pub offset: u64,
    /// The bytes, in base64, as dictation sends audio.
    pub bytes: String,
}

impl BlobChunk {
    /// A chunk of `bytes` that start at `offset`.
    #[must_use]
    pub fn new(offset: u64, bytes: &[u8]) -> Self {
        Self {
            offset,
            bytes: STANDARD.encode(bytes),
        }
    }

    /// Its bytes; `None` when they aren't base64.
    #[must_use]
    pub fn decode(&self) -> Option<Vec<u8>> {
        STANDARD.decode(&self.bytes).ok()
    }
}

/// Why a read of a [`BlobPlace`] was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum BlobFailure {
    /// There is nothing there.
    #[error("there is nothing there")]
    NotFound,
    /// It is outside what the app may read.
    #[error("it is outside what may be read")]
    OutsideReach,
    /// The file changed since `Stat`: ask again.
    #[error("the file changed since it was measured")]
    Changed,
    /// It is larger than the daemon sends.
    #[error("the file is too large")]
    TooLarge,
}
