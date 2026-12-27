//! The hold (ADR 0194): from Prepare until Finish or Abandon, the source
//! refuses whatever would change the Workspace's files or start work in it
//! with `MoveFailure::Moving`. Checked in `ops::answer`, before routing, and
//! at the choke points a turn, a terminal or a compute-queue job goes
//! through (`State::refuse_if_held`), so what the daemon starts itself is
//! refused as well.
//!
//! An automatic archive of a pickup's Workspace takes the same hold while it
//! looks a last time and archives (ADR 0283), and lifts it itself.
//!
//! The registry is `State::holds`, in memory: a restart lifts every hold,
//! and the Move it held is `Expired` when asked about. A hold lasts
//! [`HOLD_EXPIRES`] after the last `Read`, `Status` or `Finish`; a task
//! lifts it then.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::{MoveId, WorkspaceId};
use ensemblr_protocol::{
    AgentRequest, Failure, MoveFailure, MoveState, Request, ReviewRequest, TerminalRequest,
    WorkState,
};
use tokio::time::Instant;

use super::{HOLD_EXPIRES, ledger};
use crate::shared::Shared;
use crate::state::Held;
use crate::store::StoreError;
use crate::workspaces;

#[cfg(test)]
pub(in crate::moves) mod fixture;
#[cfg(test)]
mod tests;

/// Holds `workspace` for the Move `held` describes.
///
/// # Errors
///
/// `MoveFailure::Moving` when a Move holds it already.
pub(crate) fn hold(shared: &Shared, workspace: WorkspaceId, held: Held) -> Result<(), MoveFailure> {
    let mut holds = shared.state.holds();
    if holds.contains_key(&workspace) {
        return Err(MoveFailure::Moving { workspace });
    }
    holds.insert(workspace, held);
    Ok(())
}

/// Lifts `mv`'s hold on `workspace` in `shared`, answering it; `None` when
/// the Workspace isn't held, or another Move holds it.
pub(crate) fn release(shared: &Shared, workspace: WorkspaceId, mv: MoveId) -> Option<Held> {
    let mut holds = shared.state.holds();
    if holds.get(&workspace)?.mv != mv {
        return None;
    }
    holds.remove(&workspace)
}

/// The Move that holds `workspace`, if one does.
pub(crate) fn holding(shared: &Shared, workspace: WorkspaceId) -> Option<MoveId> {
    shared.state.holds().get(&workspace).map(|held| held.mv)
}

/// The Workspace `mv` holds, and the hold.
pub(crate) fn find(shared: &Shared, mv: MoveId) -> Option<(WorkspaceId, Held)> {
    shared
        .state
        .holds()
        .iter()
        .find(|(_, held)| held.mv == mv)
        .map(|(workspace, held)| (*workspace, held.clone()))
}

/// Notes that something came for `mv`, so its hold lasts another
/// [`HOLD_EXPIRES`]. `false` when no hold is `mv`'s.
pub(crate) fn touch(shared: &Shared, mv: MoveId) -> bool {
    shared
        .state
        .holds()
        .values_mut()
        .find(|held| held.mv == mv)
        .map(|held| held.touched = Instant::now())
        .is_some()
}

/// Notes in `mv`'s hold in `shared` that its package is at `package`, so
/// lifting the hold deletes it. `false` when no hold is `mv`'s.
pub(crate) fn set_package(shared: &Shared, mv: MoveId, package: PathBuf) -> bool {
    shared
        .state
        .holds()
        .values_mut()
        .find(|held| held.mv == mv)
        .map(|held| held.package = Some(package))
        .is_some()
}

/// Sets what is happening to `workspace` to `to` and shows it, if it is
/// `from` now. A Workspace that went on to something else (archived by
/// `Finish`) is left as it is.
pub(crate) fn set_work(shared: &Shared, workspace: WorkspaceId, from: WorkState, to: WorkState) {
    workspaces::change(shared, workspace, |entry| {
        if entry.work == from {
            entry.work = to;
        }
    });
}

/// Lifts `mv`'s hold on `workspace` for good, as Abandon, a failed Prepare
/// and the expiry do, and leaves another Move's alone: puts back what the Workspace was doing, deletes the package
/// and, with a `state`, notes it in the ledger. The Workspace stays live as
/// it was. Answers the hold that was lifted.
pub(crate) fn lift(
    shared: &Shared,
    workspace: WorkspaceId,
    mv: MoveId,
    state: Option<MoveState>,
) -> Option<Held> {
    let held = release(shared, workspace, mv)?;
    set_work(shared, workspace, WorkState::Moving, held.before);
    if let Some(package) = &held.package {
        remove_package(package);
    }
    if let Some(state) = state {
        note(shared, held.mv, state);
    }
    Some(held)
}

/// Deletes the package at `package`, if it is still there.
pub(crate) fn remove_package(package: &std::path::Path) {
    if let Err(error) = std::fs::remove_file(package)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, package = %package.display(), "couldn't delete a Move's package");
    }
}

/// Writes `state` to the ledger for `mv`, alone. A ledger that can't be
/// written is logged: the Move's state is then what the hold says, and
/// `Prepared` without a hold reads as `Expired`.
pub(crate) fn note(shared: &Shared, mv: MoveId, state: MoveState) {
    let written = shared.state.store().local(|sql| {
        ledger::out_set(sql, mv, state).map_err(|failure| StoreError::Encode(failure.to_string()))
    });
    if let Err(error) = written {
        tracing::error!(%error, %mv, ?state, "couldn't write a Move to the ledger");
    }
}

/// Starts the task that lifts `workspace`'s hold for `mv` when nothing
/// comes for it for [`HOLD_EXPIRES`]. It holds the daemon weakly, and ends
/// with the hold.
pub(crate) fn watch(shared: &Arc<Shared>, workspace: WorkspaceId, mv: MoveId) {
    let weak = Arc::downgrade(shared);
    let task = tokio::spawn(async move {
        loop {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            let Some((_, held)) = find(&shared, mv) else {
                return;
            };
            drop(shared);
            tokio::time::sleep_until(held.touched + HOLD_EXPIRES).await;
            let Some(shared) = weak.upgrade() else {
                return;
            };
            match find(&shared, mv) {
                Some((_, held)) if held.touched + HOLD_EXPIRES <= Instant::now() => {
                    tracing::info!(%mv, %workspace, "a Move's hold ran out");
                    lift(&shared, workspace, mv, Some(MoveState::Expired));
                    return;
                }
                Some(_) => {}
                None => return,
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// The refusal for a `request` that would change a held Workspace, for
/// `ops::answer` to give before it routes anything.
pub(crate) fn refuses(shared: &Shared, request: &Request) -> Option<Failure> {
    let workspace = target(shared, request)?;
    shared.state.refuse_if_held(workspace).err()
}

/// The Workspace `request` would change or start work in: a message
/// through its Session's, a new Session, a terminal or script, a checkpoint
/// restore, archive, restore, continue, delete and a review's Discard. Everything else is a read
/// or a change that touches no file, and passes.
fn target(shared: &Shared, request: &Request) -> Option<WorkspaceId> {
    match request {
        Request::SendMessage { session, .. } | Request::SendQueued { session, .. } => shared
            .state
            .records()
            .session(*session)
            .map(|(entry, _)| entry.workspace.id),
        Request::StartSession(new) => Some(new.workspace),
        Request::Terminal(TerminalRequest::Start { workspace, .. })
        | Request::Agent(AgentRequest::RestoreCheckpoint { workspace, .. })
        | Request::ArchiveWorkspace { workspace }
        | Request::RestoreWorkspace { workspace }
        | Request::ContinueWorkspace { workspace }
        | Request::SetLocked { workspace, .. }
        | Request::DeleteUnlockedWorkspace { workspace }
        | Request::DeleteUntouchedWorkspace { workspace }
        | Request::DeleteWorkspace { workspace }
        | Request::Review(ReviewRequest::Discard { workspace, .. }) => Some(*workspace),
        _ => None,
    }
}
