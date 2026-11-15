//! The Move across two Environments (ADR 0194, 0189). Daemons never talk to
//! each other, so the app drives both ends with two [`Client`]s: this is
//! that driver, here rather than in the app so it is tested against two real
//! daemons without GPUI.
//!
//! The source's `Finish` is the commit point. Before it, a failed Move
//! discards on the target and abandons on the source, which stays live as it
//! was. After it the Move only rolls forward: the target holds everything
//! staged on disk, and [`finish_pending`] commits it on the next connection.
//!
//! Part C0 fixes the signatures; the bodies are part C3's.

use ensemblr_core::{EnvironmentId, MoveId, WorkspaceId};
use ensemblr_protocol::MoveFailure;
use ensemblr_protocol::WorkspaceSummary;
use ensemblr_protocol::settings::CloneLine;

use crate::across::AcrossError;
use crate::client::Client;
use crate::error::ClientError;

/// Where a Move is, for the app's progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveStep {
    /// Asking the source whether the Workspace can move.
    Checking,
    /// Cloning the Project on the target; each line of the clone's log.
    Cloning(CloneLine),
    /// The source is holding the Workspace and writing the package.
    Packing,
    /// Moving the package, in chunks.
    Sending {
        /// Bytes the target has.
        sent: u64,
        /// The package's size.
        total: u64,
    },
    /// The target is unpacking and restoring the Workspace.
    Unpacking,
    /// The source is archiving its copy: the commit point.
    Finishing,
    /// The target is making the Workspace live.
    Committing,
}

/// Why a Move didn't happen, or didn't finish.
#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    /// One of the two Environments failed.
    #[error(transparent)]
    Client(#[from] ClientError),
    /// The Project couldn't be put on the target.
    #[error(transparent)]
    Across(#[from] AcrossError),
    /// A daemon refused the Move; the source is live as it was.
    #[error("the Move was refused: {0}")]
    Refused(MoveFailure),
    /// The source archived its copy but the target didn't confirm.
    /// [`finish_pending`] completes it.
    #[error("the Move is waiting for {machine} to finish")]
    Unfinished {
        /// The Move.
        mv: MoveId,
        /// The target's Machine.
        machine: String,
    },
    /// Part C0's stub.
    #[error("not built yet")]
    NotBuilt,
}

/// What [`finish_pending`] did with one arrival.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinishedArrival {
    /// The source had finished: the Workspace is live on the target.
    Committed(Box<WorkspaceSummary>),
    /// The Move was abandoned, expired, reclaimed or unknown to the source:
    /// the target's staged copy is gone.
    Discarded(MoveId),
}

/// Moves `workspace` from `from` to `to`, whose id is `to_env`. Before the
/// source's `Finish`, any failure discards on `to` and abandons on `from`.
///
/// # Errors
///
/// [`MoveError::Refused`] when a daemon refuses, with the source live as it
/// was; [`MoveError::Unfinished`] when the source archived its copy and the
/// target didn't confirm; [`MoveError::Client`] or [`MoveError::Across`]
/// when an Environment fails.
#[expect(
    clippy::unused_async,
    reason = "part C3 fills the body in; the signature is the contract"
)]
pub async fn move_workspace(
    from: &Client,
    workspace: WorkspaceId,
    to: &Client,
    to_env: EnvironmentId,
    mut progress: impl FnMut(MoveStep) + Send,
) -> Result<WorkspaceSummary, MoveError> {
    let _ = (from, workspace, to, to_env, &mut progress);
    Err(MoveError::NotBuilt)
}

/// Finishes or discards `to`'s pending arrivals from `from` (whose id is
/// `from_env`), by asking `from` what became of each Move: `Finished`
/// commits, `Abandoned`, `Expired`, `Reclaimed` and `Unknown` discard, and
/// `Prepared` is left alone.
///
/// # Errors
///
/// [`MoveError::Client`] when an Environment fails.
#[expect(
    clippy::unused_async,
    reason = "part C3 fills the body in; the signature is the contract"
)]
pub async fn finish_pending(
    from: &Client,
    from_env: EnvironmentId,
    to: &Client,
) -> Result<Vec<FinishedArrival>, MoveError> {
    let _ = (from, from_env, to);
    Err(MoveError::NotBuilt)
}
