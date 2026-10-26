//! Builder B (phase 16): moving a Workspace's state between Machines.
//! Bundle parts (a WIP commit through a temporary index, the commits origin
//! doesn't have, the checkpoint, Orphaned and archive refs; chunked to the
//! server's file limit), `.context/` as files plus events (Concierge ADR
//! 0074's path safety), Sessions' transcripts at this Machine's place for
//! each Harness, timeline ranges, Orphaned refs (never overwritten), and
//! Projects on this Machine: mapped to a clone, or cloned from their
//! remote. Every git command goes through `git::cli`, one at a time per
//! Project's clone.

#![expect(
    clippy::unused_async,
    reason = "step 0's stubs; each awaits once its Builder writes it"
)]

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::sync::BundleRecord;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// What the hand-over keeps while the daemon runs.
#[derive(Debug, Default)]
pub(crate) struct Handover {}

/// Why a part couldn't be written or applied. Each maps to a
/// `SyncFailure` where a request answers it.
#[derive(Debug, thiserror::Error)]
#[expect(dead_code, reason = "B's hand-over answers it, C's lease reads it")]
pub(crate) enum HandoverError {
    /// The Project has no clone here.
    #[error("the Project isn't on this Machine")]
    ProjectNotHere {
        /// Its remote, if it has one.
        remote: Option<String>,
    },
    /// A commit the bundle needs is missing.
    #[error("commit {0} is missing")]
    BaseMissing(String),
    /// The branch is checked out in another worktree.
    #[error("the branch is checked out at {}", .0.display())]
    BranchCheckedOut(PathBuf),
    /// The bundle doesn't fit.
    #[error("{size} bytes; at most {limit} move")]
    TooLarge {
        /// Its size.
        size: u64,
        /// The most.
        limit: u64,
    },
    /// The server couldn't take or give a blob.
    #[error(transparent)]
    Sync(#[from] crate::sync::port::SyncProblem),
    /// git, or the disk, failed; the log says why.
    #[error("{0}")]
    Failed(String),
}

/// Why a part is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(dead_code, reason = "C's lease and B's idle timer pass it")]
pub(crate) enum PartReason {
    /// The Workspace went idle and changed (`BundleStored`).
    Idle,
    /// The lease is being released (`WorkspaceReleased`).
    Release,
    /// The Workspace is being archived: the archive ref travels too.
    Archive,
}

/// What applying the newest parts did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(dead_code, reason = "B's apply answers it, C's lease reads it")]
pub(crate) struct Applied {
    /// The part now applied, if one was.
    pub(crate) bundle: Option<BundleRecord>,
    /// The Orphaned ref that kept this Machine's own changes first, if it
    /// had any.
    pub(crate) orphaned: Option<String>,
}

/// Writes a part of `workspace` and its event: `None` when nothing changed
/// since the last one.
#[expect(dead_code, reason = "C's lease and B's idle timer call it")]
pub(crate) async fn store_part(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _reason: PartReason,
) -> Result<Option<BundleRecord>, HandoverError> {
    Err(HandoverError::Failed("not built yet".to_owned()))
}

/// Brings `workspace` here from its newest parts, keeping this Machine's
/// own unsent changes as an Orphaned ref first; writes `LeaseTaken`.
#[expect(dead_code, reason = "C's lease calls it once it holds the lease")]
pub(crate) async fn apply_latest(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<Applied, HandoverError> {
    Err(HandoverError::Failed("not built yet".to_owned()))
}

/// Keeps what this Machine changed in `workspace` after its lease left as
/// an Orphaned ref, uploads it and writes `OrphanKept`: the ref, or `None`
/// when nothing changed.
#[expect(dead_code, reason = "C's lease calls it when the lease is lost")]
pub(crate) async fn keep_orphan(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
) -> Result<Option<String>, HandoverError> {
    Err(HandoverError::Failed("not built yet".to_owned()))
}

/// `Sync(ProjectHere)` once `path`, a clone of `project`'s remote, is its
/// place here.
pub(crate) async fn map_project(
    _shared: &Arc<Shared>,
    _project: ProjectId,
    _path: PathBuf,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// `Sync(ProjectHere)` once `project` is cloned from its remote into the
/// root.
pub(crate) async fn clone_project(
    _shared: &Arc<Shared>,
    _project: ProjectId,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// Starts the idle-part timer on [`crate::lease::idle_changes`].
pub(crate) fn started(_shared: &Arc<Shared>) {}
