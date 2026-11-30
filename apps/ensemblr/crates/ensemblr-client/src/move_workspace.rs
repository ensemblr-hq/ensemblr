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
//! A failure that leaves it unknown whether the source archived its copy asks
//! the source's `Status`: `Finished` rolls forward, `Prepared` (the source
//! may still be archiving) and a source that can't answer leave the target's
//! staged copy for [`finish_pending`], and any other answer rolls back
//! (nothing is lost either way).
//!
//! The user cancels through a flag the driver reads between steps, so a
//! request in flight still answers: a `Prepare` that was packing gives back
//! the [`MoveId`] the rollback needs.

use std::sync::atomic::{AtomicBool, Ordering};

use ensemblr_core::{EnvironmentId, MoveId, ProjectId, WorkspaceId};
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{
    Failure, MoveCheck, MoveFailure, MoveManifest, MovePrepared, MoveState, WorkspaceSummary,
};

use crate::across::{self, AcrossError};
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
    /// The user cancelled before the commit point; the source is live as it
    /// was.
    #[error("the Move was cancelled")]
    Cancelled,
    /// The source archived its copy, or may have, and the target didn't
    /// confirm. [`finish_pending`] completes it, or discards the target's
    /// copy when the source says it didn't.
    #[error("the Move is waiting for {machine} to finish")]
    Unfinished {
        /// The Move.
        mv: MoveId,
        /// The target's Machine.
        machine: String,
    },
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
/// source's `Finish`, any failure discards on `to` and abandons on `from`,
/// and so does `cancel` once set: the driver reads it between steps.
///
/// # Errors
///
/// [`MoveError::Refused`] when a daemon refuses, and [`MoveError::Cancelled`]
/// when `cancel` was set before `Finish`, each with the source live as it
/// was; [`MoveError::Unfinished`] when the source archived its copy, or may
/// still be archiving it, and the target didn't confirm; [`MoveError::Client`] or [`MoveError::Across`]
/// when an Environment fails.
pub async fn move_workspace(
    from: &Client,
    workspace: WorkspaceId,
    to: &Client,
    to_env: EnvironmentId,
    cancel: &AtomicBool,
    mut progress: impl FnMut(MoveStep) + Send,
) -> Result<WorkspaceSummary, MoveError> {
    progress(MoveStep::Checking);
    let check = from.move_check(workspace).await.map_err(refused)?;
    let origin = early(&check)?;
    let origin_url = origin_url_of(from, workspace, &origin).await?;
    let machine = to.status().await?.machine;
    let project = across::ensure_project(to, &origin, &origin_url, |line| {
        progress(MoveStep::Cloning(line));
    })
    .await?
    .id;
    go_on(cancel)?;

    progress(MoveStep::Packing);
    let prepared = from
        .move_prepare(workspace, to_env)
        .await
        .map_err(refused)?;
    let mv = prepared.manifest.mv;
    // From here the source is held: any failure before `Finish` gives it back.
    if let Err(error) = carry(from, to, project, &prepared, cancel, &mut progress).await {
        roll_back(from, to, mv).await;
        return Err(error);
    }

    progress(MoveStep::Finishing);
    if let Err(error) = finish(from, mv, &machine).await {
        if !matches!(error, MoveError::Unfinished { .. }) {
            roll_back(from, to, mv).await;
        }
        return Err(error);
    }

    // Past the commit point: nothing rolls back, whatever happens here.
    progress(MoveStep::Committing);
    to.move_commit(mv).await.map_err(|error| {
        tracing::warn!(%error, %mv, "a Move finished on its source but didn't commit on its target");
        MoveError::Unfinished { mv, machine }
    })
}

/// Finishes or discards `to`'s pending arrivals from `from` (whose id is
/// `from_env`), by asking `from` what became of each Move: `Finished`
/// commits, `Abandoned`, `Expired`, `Reclaimed` and `Unknown` discard, and
/// `Prepared` is left alone. An arrival that fails is logged and left for
/// the next pass, and doesn't hide the others this pass settled.
///
/// # Errors
///
/// [`MoveError::Client`] when the target can't list its arrivals.
pub async fn finish_pending(
    from: &Client,
    from_env: EnvironmentId,
    to: &Client,
) -> Result<Vec<FinishedArrival>, MoveError> {
    let mut finished = Vec::new();
    for arrival in to.move_pending().await? {
        let mv = arrival.manifest.mv;
        if arrival.manifest.from != from_env {
            continue;
        }
        match settle(from, to, mv).await {
            Ok(Some(done)) => finished.push(done),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, %mv, "a pending Move couldn't settle; the next pass asks again");
            }
        }
    }
    Ok(finished)
}

/// Commits or discards one arrival by what its source says of it; `None`
/// while the source still holds the Move.
async fn settle(
    from: &Client,
    to: &Client,
    mv: MoveId,
) -> Result<Option<FinishedArrival>, MoveError> {
    Ok(match from.move_status(mv).await? {
        MoveState::Finished => {
            let summary = to.move_commit(mv).await.map_err(refused)?;
            Some(FinishedArrival::Committed(Box::new(summary)))
        }
        MoveState::Prepared => None,
        MoveState::Abandoned | MoveState::Expired | MoveState::Reclaimed | MoveState::Unknown => {
            to.move_discard(mv).await.map_err(refused)?;
            Some(FinishedArrival::Discarded(mv))
        }
    })
}

/// [`MoveError::Cancelled`] once the user has set `cancel`.
fn go_on(cancel: &AtomicBool) -> Result<(), MoveError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(MoveError::Cancelled);
    }
    Ok(())
}

/// A daemon's refusal of a Move request as [`MoveError::Refused`], any other
/// failure as [`MoveError::Client`].
fn refused(error: ClientError) -> MoveError {
    match error {
        ClientError::Daemon(Failure::Move(failure)) => MoveError::Refused(failure),
        other => MoveError::Client(other),
    }
}

/// What the check alone says can't move; otherwise the Project's `origin`.
fn early(check: &MoveCheck) -> Result<String, MoveError> {
    if !check.busy.is_empty() {
        return Err(MoveError::Refused(MoveFailure::Busy {
            busy: check.busy.clone(),
        }));
    }
    if check.estimate > check.limit {
        return Err(MoveError::Refused(MoveFailure::TooLarge {
            size: check.estimate,
            limit: check.limit,
            largest: Vec::new(),
        }));
    }
    check
        .origin
        .clone()
        .ok_or(MoveError::Refused(MoveFailure::NoRemote))
}

/// Returns the fetch URL for `workspace`'s Project with key `origin`. The
/// target uses the URL to adopt or clone the Project if it needs to.
///
/// # Errors
///
/// Returns a client error if `from` cannot list Workspaces or Projects.
async fn origin_url_of(
    from: &Client,
    workspace: WorkspaceId,
    origin: &str,
) -> Result<String, MoveError> {
    let project = from
        .list_workspaces(None, false)
        .await?
        .into_iter()
        .find(|summary| summary.id == workspace)
        .map(|summary| summary.project);
    Ok(from
        .list_projects()
        .await?
        .into_iter()
        .filter(|info| Some(info.id) == project || project.is_none())
        .find(|info| info.origin.as_deref() == Some(origin))
        .and_then(|info| info.origin_url)
        .unwrap_or_default())
}

/// Receive, the chunks, Apply: everything before `Finish`, stopping at the
/// first step after `cancel` is set.
async fn carry(
    from: &Client,
    to: &Client,
    project: ProjectId,
    prepared: &MovePrepared,
    cancel: &AtomicBool,
    progress: &mut (impl FnMut(MoveStep) + Send),
) -> Result<(), MoveError> {
    let manifest = &prepared.manifest;
    go_on(cancel)?;
    let chunk = to
        .move_receive(manifest.clone(), project)
        .await
        .map_err(refused)?;
    send(from, to, manifest, chunk, cancel, progress).await?;
    // A cancel during the last Write stops here, before Apply unpacks.
    go_on(cancel)?;
    progress(MoveStep::Unpacking);
    to.move_apply(manifest.mv).await.map_err(refused)?;
    go_on(cancel)
}

/// Reads the package from the source and writes it to the target, one chunk
/// at a time, so memory doesn't grow with the package.
async fn send(
    from: &Client,
    to: &Client,
    manifest: &MoveManifest,
    chunk: u32,
    cancel: &AtomicBool,
    progress: &mut (impl FnMut(MoveStep) + Send),
) -> Result<(), MoveError> {
    let (mv, total) = (manifest.mv, manifest.size);
    let mut sent = 0_u64;
    progress(MoveStep::Sending { sent, total });
    while sent < total {
        go_on(cancel)?;
        let len = u32::try_from(total - sent)
            .unwrap_or(u32::MAX)
            .min(chunk.max(1));
        let part = from.move_read(mv, sent, len).await.map_err(refused)?;
        let bytes = part
            .decode()
            .filter(|bytes| part.offset == sent && !bytes.is_empty())
            .ok_or(ClientError::Unexpected)?;
        let held = to.move_write(mv, sent, &bytes).await.map_err(refused)?;
        sent += u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if held != sent {
            return Err(ClientError::Unexpected.into());
        }
        progress(MoveStep::Sending { sent, total });
    }
    Ok(())
}

/// The commit point. A refusal means the source didn't archive its copy. A
/// lost connection could mean either, so the source's `Status` decides, as
/// [`after_lost_finish`] says.
async fn finish(from: &Client, mv: MoveId, machine: &str) -> Result<(), MoveError> {
    let error = match from.move_finish(mv).await {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    if !error.is_transient() {
        return Err(refused(error));
    }
    after_lost_finish(from.move_status(mv).await.ok(), error, mv, machine)
}

/// What a `Finish` whose answer was lost comes to, by the source's `Status`
/// (`None` when it can't answer): `Finished` goes on; `Prepared` may be a
/// `Finish` still archiving (the source holds the Move until it records the
/// end), and a source that can't answer may have finished, so both leave the
/// Move to [`finish_pending`]; anything else is a failure to roll back.
fn after_lost_finish(
    status: Option<MoveState>,
    lost: ClientError,
    mv: MoveId,
    machine: &str,
) -> Result<(), MoveError> {
    match status {
        Some(MoveState::Finished) => Ok(()),
        Some(MoveState::Prepared) | None => Err(MoveError::Unfinished {
            mv,
            machine: machine.to_owned(),
        }),
        Some(_) => Err(lost.into()),
    }
}

/// Gives the source back and removes what the target made, each as far as it
/// can be reached: a target that can't be reached is cleaned by
/// [`finish_pending`] once the source says the Move is over.
async fn roll_back(from: &Client, to: &Client, mv: MoveId) {
    if let Err(error) = from.move_abandon(mv).await {
        tracing::warn!(%error, %mv, "a Move couldn't give its source back; the hold expires");
    }
    if let Err(error) = to.move_discard(mv).await {
        tracing::warn!(%error, %mv, "a Move couldn't remove what its target staged");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MV: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000e1";

    fn after(status: Option<MoveState>) -> Result<(), MoveError> {
        after_lost_finish(
            status,
            ClientError::Disconnected,
            MV.parse().unwrap(),
            "box",
        )
    }

    #[test]
    fn a_lost_finish_on_a_source_still_holding_the_move_waits_instead_of_rolling_back() {
        assert!(matches!(
            after(Some(MoveState::Prepared)),
            Err(MoveError::Unfinished { .. })
        ));
        assert!(matches!(after(None), Err(MoveError::Unfinished { .. })));
    }

    #[test]
    fn a_lost_finish_goes_on_when_finished_and_rolls_back_when_given_up() {
        assert!(after(Some(MoveState::Finished)).is_ok());
        for state in [MoveState::Abandoned, MoveState::Expired, MoveState::Unknown] {
            assert!(matches!(after(Some(state)), Err(MoveError::Client(_))));
        }
    }
}
