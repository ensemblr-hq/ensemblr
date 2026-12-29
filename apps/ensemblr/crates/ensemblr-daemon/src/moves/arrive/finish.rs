//! The local work a recorded arrival still owes (ADR 0312).

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::{Lifecycle, MoveId, WorkspaceId};
use ensemblr_protocol::MoveFailure;
use serde::{Deserialize, Serialize};

use super::created::Created;
use super::{failed, row_of};
use crate::moves::ledger::{self, InState};
use crate::shared::Shared;
use crate::workspaces;

/// The archive a Move back leaves behind, noted before its row is dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct OldCopy {
    pub(super) root: PathBuf,
    pub(super) directory: PathBuf,
    pub(super) snapshot_ref: Option<String>,
}

/// What a committed arrival still owes. Absent once it owes nothing, as in
/// the rows of earlier releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Finish {
    /// The files to copy and the old archive; setup waits for them.
    CopyAndClean { old: Option<OldCopy> },
    /// Setup still needs a durable result, however often a stop interrupts it.
    SetupPending,
}

/// Does what `mv`'s recorded arrival still owes in `shared`, under the
/// caller's arrival lock. Called by Commit and as the daemon starts.
///
/// # Errors
///
/// The journal or the Workspace's events can't be read, or the journal can't
/// be written. Copying and cleaning are best effort and never fail it.
pub(super) async fn run(shared: &Arc<Shared>, mv: MoveId) -> Result<(), MoveFailure> {
    let row = row_of(shared, mv)?;
    if row.state != InState::Committed {
        return Ok(());
    }
    let mut created = journal(&row.created)?;
    let Some(finish) = created.finish.take() else {
        return Ok(());
    };
    let workspace = row.manifest.workspace;
    if superseded(shared, workspace, mv)? {
        return save(shared, mv, &created);
    }
    if !at_hand(shared, workspace) {
        return Ok(());
    }
    if let Finish::CopyAndClean { old } = finish {
        #[cfg(test)]
        workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BeforeArrivalCopy)
            .await;
        workspaces::arrived(shared, workspace).await;
        if let Some(old) = old {
            clean(shared, &old).await;
        }
        created.finish = Some(Finish::SetupPending);
        save(shared, mv, &created)?;
    }
    workspaces::opened(shared, workspace);
    Ok(())
}

/// Reads an arrival's journal from `text`, failing on one that isn't it.
pub(super) fn journal(text: &str) -> Result<Created, MoveFailure> {
    serde_json::from_str(text).map_err(|error| {
        tracing::warn!(%error, "an arrival's journal doesn't read");
        failed("the arrival journal does not read")
    })
}

/// Whether `workspace` of `shared` has left `mv`'s arrival since: it arrived
/// again, or was archived, moved away or deleted.
fn superseded(shared: &Shared, workspace: WorkspaceId, mv: MoveId) -> Result<bool, MoveFailure> {
    let (latest, lifecycle) = shared
        .state
        .store()
        .read(|sql| ledger::latest_arrival(sql, workspace))
        .map_err(|error| ledger::store_failed(&error))?;
    Ok(latest != Some(mv) || lifecycle != Some(Lifecycle::Live))
}

/// Whether `shared` has `workspace` loaded, unarchived and with its worktree.
/// Without that the work is kept for a later start or Commit.
fn at_hand(shared: &Shared, workspace: WorkspaceId) -> bool {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.archive.is_none() && entry.place.path.join(".git").exists())
}

/// Removes what `old` names in `shared`. Best effort, as Delete is: a folder
/// outside the root in use is left, and a failure is logged.
async fn clean(shared: &Shared, old: &OldCopy) {
    if old
        .directory
        .starts_with(crate::root::places(shared).archived_contexts())
        && let Err(error) = std::fs::remove_dir_all(&old.directory)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %old.directory.display(), "couldn't remove an archived copy");
    }
    if let Some(name) = &old.snapshot_ref
        && let Err(failure) = crate::git::cli::delete_ref(&shared.config, &old.root, name).await
    {
        tracing::warn!(%failure, name, "couldn't remove an archived copy's ref");
    }
}

/// Writes `created` as `mv`'s journal in `shared`.
fn save(shared: &Shared, mv: MoveId, created: &Created) -> Result<(), MoveFailure> {
    ledger::in_created(shared, mv, &created.to_json())
}

/// The pending arrival to settle with `workspace`'s setup in `shared`.
/// No arrival or no finish permits an ordinary open; copy or failed reads defer it.
pub(crate) fn setup_arrival(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<Option<MoveId>, MoveFailure> {
    let (latest, _) = shared
        .state
        .store()
        .read(|sql| ledger::latest_arrival(sql, workspace))
        .map_err(|error| ledger::store_failed(&error))?;
    let Some(mv) = latest else {
        return Ok(None);
    };
    let Some(text) = ledger::in_committed_journal(shared, mv)? else {
        return Ok(None);
    };
    match journal(&text)?.finish {
        None => Ok(None),
        Some(Finish::SetupPending) => Ok(Some(mv)),
        Some(Finish::CopyAndClean { .. }) => Err(failed("arrival files are still being copied")),
    }
}
