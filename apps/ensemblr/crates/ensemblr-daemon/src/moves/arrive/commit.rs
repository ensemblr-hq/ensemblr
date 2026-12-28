//! `Commit`: the arrival becomes a Workspace here (ADR 0194, §5.4). The
//! source has archived its copy, so this only rolls forward: it is idempotent
//! and retried until it answers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::{MoveId, WorkspaceId};
use ensemblr_event::Subject;
use ensemblr_protocol::{MoveFailure, Response, SetupState, WorkState, WorkspaceSummary};

use super::created::Created;
use super::{failed, remove_staging, row_of, staging_dir};
use crate::moves::ledger::{self, InState, store_failed};
use crate::moves::state::{self, MovedState};
use crate::shared::Shared;
use crate::state::WorkspaceEntry;
use crate::store::{self, ArchiveRow, WorkspacePlace};
use crate::{sessions, settings, workspaces};

/// What this Machine kept of an earlier copy of the Workspace: a Move back
/// finds its archived leftovers here, to put the kept files back from and to
/// remove once the new copy is live.
struct OldCopy {
    root: PathBuf,
    archive: Option<ArchiveRow>,
}

/// Takes the events and rows in and makes the Workspace live. Idempotent: a
/// second `Commit` answers the summary again. Commits the arrival `mv` in
/// `shared`, refreshes the Backlog and returns the Workspace's summary.
///
/// A Move back puts the files the earlier copy kept into the Workspace before
/// the arrival is recorded, so a stop on the way loses nothing.
///
/// # Errors
///
/// `Unknown`, and `Failed` for an arrival that isn't applied, a kept file that
/// can't be put back or a store that refuses; the arrival stays applied, so
/// the app asks again.
pub(crate) async fn commit(
    shared: &Arc<Shared>,
    mv: MoveId,
) -> Result<WorkspaceSummary, MoveFailure> {
    let _held = super::lock_arrival(shared, mv)?;
    let row = row_of(shared, mv)?;
    let workspace = row.manifest.workspace;
    match row.state {
        InState::Committed => return summary(shared, workspace),
        InState::Applied => {}
        _ => return Err(failed("this arrival isn't applied")),
    }
    let created = Created::from_json(&row.created);
    let (Some(project), Some(chosen)) = (created.project, created.chosen) else {
        return Err(failed("the applied arrival lacks its place"));
    };
    let staged = staging_dir(shared, mv).join("state.json");
    let moved: MovedState = {
        let bytes = super::blocking(move || std::fs::read(&staged))
            .await?
            .map_err(|error| {
                tracing::error!(%error, "an applied arrival's state.json is gone");
                failed("the applied arrival's state.json is gone")
            })?;
        serde_json::from_slice(&bytes).map_err(|_| failed("state.json doesn't read"))?
    };
    let arrived = WorkspaceEvent::Arrived {
        project,
        from: row.manifest.from,
        mv,
    };
    let old = old_copy(shared, workspace);
    put_back(old.as_ref(), &chosen.path).await?;
    record(shared, mv, workspace, &moved, chosen, &arrived)?;
    if let Some(old) = old {
        clear_old_copy(shared, workspace, &old).await;
    }
    workspaces::arrived(shared, workspace).await;
    remove_staging(shared, mv).await;
    summary(shared, workspace)
}

/// Records the arrival in the store and the records, under the port choice
/// lock so no creation or other arrival takes its port block between the
/// choice and the record.
///
/// # Errors
///
/// `Failed` when no port is free, the store refuses, or the events don't
/// fold.
fn record(
    shared: &Arc<Shared>,
    mv: MoveId,
    workspace: WorkspaceId,
    moved: &MovedState,
    chosen: super::created::Chosen,
    arrived: &WorkspaceEvent,
) -> Result<(), MoveFailure> {
    let (_choosing, port) = workspaces::choosing_port(shared, workspace).map_err(|failure| {
        tracing::warn!(?failure, "couldn't choose a port for an arrival");
        failed("couldn't choose a port for the Workspace")
    })?;
    let place = WorkspacePlace {
        path: chosen.path,
        slug: chosen.slug,
        port,
    };
    shared
        .state
        .store()
        .write(|write| {
            ledger::in_committed(write.sql(), mv)?;
            store::drop_workspace(write.sql(), workspace)?;
            state::import(write, workspace, moved, arrived)?;
            store::put_workspace_place(write.sql(), workspace, &place)?;
            Ok(())
        })
        .map_err(|error| store_failed(&error))?;
    crate::plans::moved(shared, &moved.sessions, &moved.rows.plan_approvals);
    live(shared, workspace, place)
}

/// The Workspace's place and archive as this Machine held them before, if it
/// held it archived (a move back).
fn old_copy(shared: &Shared, workspace: WorkspaceId) -> Option<OldCopy> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace)?;
    let root = records
        .projects
        .get(&entry.workspace.project)?
        .place
        .path
        .clone();
    Some(OldCopy {
        root,
        archive: entry.archive.clone(),
    })
}

/// Folds the Workspace's events again, now the log holds the arrival, and
/// makes it the record: live, ready, its setup not run. Review events fold
/// apart from the Workspace's record (`review::records`).
fn live(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    place: WorkspacePlace,
) -> Result<(), MoveFailure> {
    let subject = Subject {
        kind: events::WORKSPACE,
        id: workspace.uuid(),
    };
    let recorded = shared
        .state
        .store()
        .subject_events(subject)
        .map_err(|error| store_failed(&error))?;
    let read: Vec<WorkspaceEvent> = recorded
        .iter()
        .filter_map(|event| {
            ensemblr_event::from_json(&event.payload)
                .inspect_err(|error| {
                    tracing::warn!(%error, "skipping an unreadable Workspace event");
                })
                .ok()
        })
        .collect();
    let folded = read.iter().fold(None, |state, event| {
        events::fold_workspace(state, workspace, event)
    });
    shared.review.records.rebuild(workspace, &read);
    let folded = folded.ok_or_else(|| failed("the arrived Workspace doesn't fold"))?;
    let settings = settings::read(&place.path);
    workspaces::insert(
        shared,
        WorkspaceEntry {
            workspace: folded,
            place,
            work: WorkState::Ready,
            setup: SetupState::NotRun,
            settings,
            mark: None,
            archive: None,
        },
    );
    workspaces::publish(shared, workspace);
    sessions::imported(shared, workspace);
    Ok(())
}

/// Puts the gitignored files `old` kept into the worktree at `path`, which
/// Apply made. Nothing to do without an earlier copy that kept any.
///
/// # Errors
///
/// `Failed` when one can't be placed; the archive is left whole.
async fn put_back(old: Option<&OldCopy>, path: &Path) -> Result<(), MoveFailure> {
    let kept = old.and_then(|old| old.archive.as_ref()?.files_dir.as_deref());
    let Some(files_dir) = kept else {
        return Ok(());
    };
    workspaces::put_back_kept(path, files_dir)
        .await
        .map_err(|_| failed("couldn't put back the files this computer had kept"))
}

/// Removes what the archived copy of a move back left: its archive folder,
/// the gitignored files it kept, its archive ref. The log's events stay.
async fn clear_old_copy(shared: &Shared, workspace: WorkspaceId, old: &OldCopy) {
    let Some(archive) = &old.archive else {
        return;
    };
    for folder in std::iter::once(&archive.directory).chain(archive.files_dir.as_ref()) {
        if let Err(error) = std::fs::remove_dir_all(folder)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, path = %folder.display(), "couldn't remove an archived copy's folder");
        }
    }
    let name = archive
        .snapshot_ref
        .clone()
        .unwrap_or_else(|| format!("refs/ensemblr/archived/{workspace}"));
    if let Err(failure) = crate::git::cli::delete_ref(&shared.config, &old.root, &name).await {
        tracing::debug!(?failure, name, "an archived copy's ref was already gone");
    }
}

/// The Workspace's summary, as every list shows it.
fn summary(shared: &Shared, workspace: WorkspaceId) -> Result<WorkspaceSummary, MoveFailure> {
    match workspaces::answer(shared, workspace, Vec::new()) {
        Ok(Response::Workspace { summary, .. }) => Ok(summary),
        _ => Err(failed("the Workspace isn't here")),
    }
}
