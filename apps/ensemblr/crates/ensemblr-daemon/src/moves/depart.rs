//! The source's side of a Move (ADR 0194): Check, Prepare, Read, Finish,
//! Abandon and Status.
//!
//! Prepare holds the Workspace, checks that nothing runs in it and writes
//! the package; Read hands it out by offset; Finish is the commit point:
//! the source archives its copy and writes `MovedAway`, and from there the
//! Move only rolls forward. Abandon, and the hold's expiry, leave the
//! Workspace exactly as it was.

mod package;
#[cfg(test)]
mod tests;

use std::io;
use std::os::unix::fs::FileExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::WorkspaceName;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::session::HarnessId;
use ensemblr_core::{
    BranchName, EnvironmentId, Lifecycle, MoveId, ProjectId, SessionId, WorkspaceId,
};
use ensemblr_protocol::{
    BLOB_CHUNK_MAX, BlobChunk, MoveCheck, MoveFailure, MoveManifest, MovePrepared, MoveState,
    Response, WorkState,
};
use tokio::time::Instant;

use self::package::Parts;
use super::{HOLD_EXPIRES, MOVE_MOST, busy, hold, ledger, state};
use crate::shared::Shared;
use crate::state::Held;
use crate::store::StoreError;
use crate::workspace_bundle::{self, BundleError, Conversations};
use crate::{environment, projects, workspaces};

/// What a Move reads of the Workspace's record, once, so the steps after it
/// don't look again.
#[derive(Debug, Clone)]
struct Source {
    project: ProjectId,
    name: WorkspaceName,
    branch: BranchName,
    worktree: PathBuf,
    work: WorkState,
    /// Each Session's Harness and its conversation there, when it has one.
    sessions: Vec<(HarnessId, Option<ensemblr_base::SessionId>)>,
}

impl Source {
    /// The Harnesses the Sessions use, the fake left out, once each.
    fn harnesses(&self) -> Vec<HarnessId> {
        let mut harnesses: Vec<HarnessId> = self
            .sessions
            .iter()
            .map(|(harness, _)| *harness)
            .filter(|harness| *harness != HarnessId::Fake)
            .collect();
        harnesses.sort_by_key(|harness| format!("{harness:?}"));
        harnesses.dedup();
        harnesses
    }

    /// The conversations whose transcripts a Move carries.
    fn conversations(&self) -> Conversations {
        self.sessions
            .iter()
            .filter(|(harness, _)| *harness != HarnessId::Fake)
            .filter_map(|(harness, id)| Some((*harness, (*id)?)))
            .collect()
    }
}

/// The Workspace as a Move needs it.
///
/// # Errors
///
/// `Moving` when a Move holds it, `NotLive` when it is archived, missing or
/// being made.
fn source_of(shared: &Shared, workspace: WorkspaceId) -> Result<Source, MoveFailure> {
    if hold::holding(shared, workspace).is_some() {
        return Err(MoveFailure::Moving { workspace });
    }
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .filter(|entry| entry.work == WorkState::Ready)
        .ok_or(MoveFailure::NotLive)?;
    // A child's folder and branch aren't in the package (ADR 0205).
    if entry.workspace.live_children().next().is_some() {
        return Err(MoveFailure::HasChildWorktrees);
    }
    Ok(Source {
        project: entry.workspace.project,
        name: entry.workspace.name.clone(),
        branch: entry.workspace.branch.clone(),
        worktree: entry.place.path.clone(),
        work: entry.work,
        sessions: entry
            .workspace
            .sessions
            .values()
            .map(|record| {
                (
                    record.harness,
                    record
                        .harness_session
                        .map(|id| ensemblr_base::SessionId::from_uuid(id.uuid())),
                )
            })
            .collect(),
    })
}

/// The Project's normalised origin and the URL it was read from; `None`
/// when it has no remote.
fn origin_of(shared: &Shared, project: ProjectId) -> Option<(String, String)> {
    let Response::Projects { projects } = projects::list(shared) else {
        return None;
    };
    let info = projects.into_iter().find(|info| info.id == project)?;
    Some((info.origin?, info.origin_url.unwrap_or_default()))
}

/// `reason` as the failure a Move answers for what git or the disk did.
fn failed(reason: impl Into<String>) -> MoveFailure {
    MoveFailure::Failed {
        reason: reason.into(),
    }
}

/// Runs `work`, which reads files, off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, MoveFailure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| failed("the daemon is stopping"))
}

/// A bundle's failure as the Move's.
fn bundle_failure(error: BundleError) -> MoveFailure {
    match error {
        BundleError::BaseMissing(commit) => MoveFailure::BaseMissing { commit },
        BundleError::TooLarge { size, limit } => MoveFailure::TooLarge {
            size,
            limit,
            largest: vec![("bundle".to_owned(), size)],
        },
        error @ (BundleError::BranchCheckedOut(_) | BundleError::Failed(_)) => {
            failed(error.to_string())
        }
    }
}

/// A disk failure, logged, as the Move's.
fn disk(error: &io::Error) -> MoveFailure {
    tracing::warn!(%error, "a Move couldn't read what it packs");
    failed("couldn't read the Workspace's files")
}

/// Whether `workspace` can move now, and what the dialog shows. Holds
/// nothing.
///
/// # Errors
///
/// `Moving` and `NotLive`.
pub(crate) async fn check(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<MoveCheck, MoveFailure> {
    let source = source_of(shared, workspace)?;
    let busy = busy::of(shared, workspace).await;
    let (worktree, homes, conversations) = (
        source.worktree.clone(),
        shared.config.harness_homes.clone(),
        source.conversations(),
    );
    let files = blocking(move || -> io::Result<u64> {
        let context = workspace_bundle::walk(&worktree.join(".context"), "")?;
        let transcripts = workspace_bundle::transcripts_of(&homes, &conversations, &worktree)?;
        Ok(package::sum(&context.files) + package::sum(&transcripts))
    })
    .await?
    .map_err(|error| disk(&error))?;
    Ok(MoveCheck {
        busy,
        harnesses: source.harnesses(),
        estimate: files + workspace_bundle::estimate_bundle(shared, workspace).await,
        limit: MOVE_MOST,
        origin: origin_of(shared, source.project).map(|(origin, _)| origin),
    })
}

/// Holds `workspace`, checks it isn't busy and writes the package.
///
/// # Errors
///
/// `NotLive`, `Moving`, `NoRemote` and `SameEnvironment` before anything is
/// held; `Busy` when something runs, with the Workspace live and unheld;
/// `TooLarge`, `BaseMissing` and `Failed` when the package can't be written,
/// the same.
pub(crate) async fn prepare(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    to: EnvironmentId,
) -> Result<MovePrepared, MoveFailure> {
    let facts = environment::facts(shared);
    if to == facts.environment {
        return Err(MoveFailure::SameEnvironment);
    }
    let mv = MoveId::from_uuid(uuid::Uuid::now_v7());
    let (source, origin) = begin(shared, workspace, mv, to).await?;
    hold::watch(shared, workspace, mv);
    match pack_up(shared, workspace, (mv, to), &source, (&facts, origin)).await {
        Ok(prepared) => Ok(prepared),
        Err(failure) => {
            hold::lift(shared, workspace, mv, None);
            Err(failure)
        }
    }
}

/// Takes the Workspace's lock, holds it, then looks for what runs in it: the
/// hold comes first, so nothing can start between the look and the package.
/// Anything running lifts the hold and refuses.
async fn begin(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    mv: MoveId,
    to: EnvironmentId,
) -> Result<(Source, (String, String)), MoveFailure> {
    let _lock = shared
        .state
        .workspace_lock(workspace)
        .map_err(|_| failed("another operation is running on the Workspace"))?;
    let source = source_of(shared, workspace)?;
    let origin = origin_of(shared, source.project).ok_or(MoveFailure::NoRemote)?;
    let held = Held {
        mv,
        to,
        before: source.work,
        package: None,
        touched: Instant::now(),
    };
    hold::hold(shared, workspace, held)?;
    hold::set_work(shared, workspace, source.work, WorkState::Moving);
    let busy = busy::of(shared, workspace).await;
    if !busy.is_empty() {
        hold::lift(shared, workspace, mv, None);
        return Err(MoveFailure::Busy { busy });
    }
    Ok((source, origin))
}

/// At start, before any Move: deletes the packages a daemon that stopped in
/// the middle of one left. Never later, when it could take another
/// Prepare's package as one.
pub(super) fn sweep_leftovers(shared: &Shared) {
    if let Err(error) = package::tidy(shared) {
        tracing::warn!(%error, "couldn't sweep the old Move packages");
    }
}

/// Writes the package of the Workspace `mv` holds and answers its manifest.
/// `shared` is the daemon, `to` the target, `source` what is moving, and
/// `facts` with the origin what the manifest says of this side.
///
/// The record in `state.json` tells the target which Base branch to fetch
/// when its clone lacks what the bundle builds on, as when the branch was
/// never pushed. The package's path is noted before it is written, so lifting
/// the hold deletes a partial one. Writing can outlast the hold: the package
/// is then deleted and the Move is `Expired`.
async fn pack_up(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    (mv, to): (MoveId, EnvironmentId),
    source: &Source,
    (facts, (origin, origin_url)): (&environment::EnvironmentFacts, (String, String)),
) -> Result<MovePrepared, MoveFailure> {
    workspace_bundle::private_directory(&package::directory(shared))
        .map_err(|error| disk(&error))?;
    let bundle = workspace_bundle::write_for_move(shared, workspace)
        .await
        .map_err(bundle_failure)?;
    let (worktree, homes, conversations) = (
        source.worktree.clone(),
        shared.config.harness_homes.clone(),
        source.conversations(),
    );
    let (context, transcripts) = blocking(move || -> io::Result<_> {
        Ok((
            workspace_bundle::walk(&worktree.join(".context"), "")?,
            workspace_bundle::transcripts_of(&homes, &conversations, &worktree)?,
        ))
    })
    .await?
    .map_err(|error| disk(&error))?;
    let moved = state::MovedState {
        bundle: Some(bundle.record.clone()),
        ..state::export(shared, workspace)?
    };
    let state = serde_json::to_vec(&moved).map_err(|error| {
        tracing::error!(%error, %workspace, "a Move couldn't write the Workspace's state");
        failed("couldn't write the Workspace's state")
    })?;
    let parts = Parts {
        bundle,
        context: context.files,
        transcripts,
        state,
    };
    let size = parts.size();
    if size > MOVE_MOST {
        return Err(MoveFailure::TooLarge {
            size,
            limit: MOVE_MOST,
            largest: parts.largest(),
        });
    }
    let path = package::path_of(shared, mv);
    if !hold::set_package(shared, mv, path.clone()) {
        return Err(MoveFailure::Expired);
    }
    let written = path.clone();
    let digest = blocking(move || package::write(&written, &parts))
        .await?
        .map_err(|error| {
            tracing::warn!(%error, %workspace, "a Move couldn't write its package");
            failed("couldn't write the package")
        })?;
    if !hold::touch(shared, mv) {
        hold::remove_package(&path);
        return Err(MoveFailure::Expired);
    }
    ledger::out_started(shared, mv, workspace, to)?;
    Ok(MovePrepared {
        manifest: MoveManifest {
            mv,
            workspace,
            from: facts.environment,
            from_machine: facts.machine.clone(),
            name: source.name.clone(),
            branch: source.branch.clone(),
            origin,
            origin_url,
            harnesses: source.harnesses(),
            sessions: u32::try_from(source.sessions.len()).unwrap_or(u32::MAX),
            size: digest.size,
            hash: digest.hash,
            skipped: context.skipped,
        },
        chunk: BLOB_CHUNK_MAX,
    })
}

/// What a Move that no hold keeps answers: `Expired` for one the ledger says
/// ran out or that was left `Prepared` by a daemon that restarted, which
/// lost its hold; else `Unknown`. A restarted daemon's leftover is noted as
/// expired, and its package deleted.
fn gone(shared: &Shared, mv: MoveId) -> MoveFailure {
    match status(shared, mv) {
        MoveState::Expired => MoveFailure::Expired,
        _ => MoveFailure::Unknown,
    }
}

/// Up to `len` bytes of the package from `offset`; refreshes the hold. At
/// the end of the package it answers no bytes.
///
/// # Errors
///
/// `Expired` or `Unknown` for a Move with no hold; `OutOfOrder` for an
/// offset past the end, naming the size.
pub(crate) async fn read(
    shared: &Shared,
    mv: MoveId,
    offset: u64,
    len: u32,
) -> Result<BlobChunk, MoveFailure> {
    let Some((_, held)) = hold::find(shared, mv) else {
        return Err(gone(shared, mv));
    };
    hold::touch(shared, mv);
    let package = held
        .package
        .ok_or_else(|| failed("the package isn't written yet"))?;
    let wanted = u64::from(len.min(BLOB_CHUNK_MAX));
    let read = blocking(move || -> io::Result<Result<Vec<u8>, u64>> {
        let file = std::fs::File::open(&package)?;
        let size = file.metadata()?.len();
        if offset > size {
            return Ok(Err(size));
        }
        let mut bytes = vec![0; usize::try_from(wanted.min(size - offset)).unwrap_or(0)];
        file.read_exact_at(&mut bytes, offset)?;
        Ok(Ok(bytes))
    })
    .await?
    .map_err(|error| {
        tracing::warn!(%error, %mv, "a Move couldn't read its package");
        failed("couldn't read the package")
    })?;
    match read {
        Ok(bytes) => Ok(BlobChunk::new(offset, &bytes)),
        Err(size) => Err(MoveFailure::OutOfOrder { expected: size }),
    }
}

/// The commit point: archives the source's copy and writes `MovedAway`.
/// Asked again for a finished Move, it answers `Ok`.
///
/// # Errors
///
/// `Expired` when the hold ran out, `Unknown` for a Move this Environment
/// doesn't hold, `Busy` when something started since Prepare (the hold
/// stays), `Failed` when the archive failed (the Workspace is live and the
/// hold stays, for Abandon to lift) or when the copy was archived but the
/// Move couldn't be noted (the hold is lifted and the Move abandoned; the
/// work is in the archive, which restores).
pub(crate) async fn finish(shared: &Arc<Shared>, mv: MoveId) -> Result<(), MoveFailure> {
    let Some((workspace, held)) = hold::find(shared, mv) else {
        return match status(shared, mv) {
            MoveState::Finished => Ok(()),
            MoveState::Expired => Err(MoveFailure::Expired),
            _ => Err(MoveFailure::Unknown),
        };
    };
    if held.touched + HOLD_EXPIRES <= Instant::now() {
        hold::lift(shared, workspace, mv, Some(MoveState::Expired));
        return Err(MoveFailure::Expired);
    }
    hold::touch(shared, mv);
    // Whatever slipped in between the look at Prepare and now would be lost.
    let busy = busy::of(shared, workspace).await;
    if !busy.is_empty() {
        return Err(MoveFailure::Busy { busy });
    }
    if let Err(failure) = workspaces::archive_for_move(shared, workspace).await {
        tracing::warn!(?failure, %mv, %workspace, "a Move couldn't archive its source copy");
        return Err(failed(format!("couldn't archive the Workspace: {failure}")));
    }
    mark_moved(shared, workspace, &held)
}

/// Writes `MovedAway` and the ledger's `Finished` in one transaction, and
/// drops the Sessions' approvals the package carried, then lifts the hold
/// and deletes the package. The copy is archived already. The source isn't
/// told the target's Machine by name (`Prepare` names its Environment only),
/// so a row says where from the Environment.
fn mark_moved(shared: &Shared, workspace: WorkspaceId, held: &Held) -> Result<(), MoveFailure> {
    let mv = held.mv;
    let sessions: Vec<SessionId> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.sessions.keys().copied().collect())
        .unwrap_or_default();
    let event = WorkspaceEvent::MovedAway {
        to: held.to,
        machine: String::new(),
        mv,
    };
    let marked = workspaces::record(shared, workspace, &event, |sql| {
        ledger::out_set(sql, mv, MoveState::Finished)
            .map_err(|failure| StoreError::Encode(failure.to_string()))?;
        crate::plans::approval::replace(sql, &sessions, &[])
    });
    if let Err(failure) = marked {
        tracing::error!(
            ?failure, %mv, %workspace,
            "a Move archived its source copy but couldn't note it; the work is in the archive"
        );
        hold::lift(shared, workspace, mv, Some(MoveState::Abandoned));
        return Err(failed(
            "the Workspace was archived but the Move couldn't be noted",
        ));
    }
    crate::plans::moved(shared, &sessions, &[]);
    hold::lift(shared, workspace, mv, None);
    Ok(())
}

/// Lifts the hold and deletes the package; the source stays live.
/// Idempotent for a Move already abandoned or expired.
///
/// # Errors
///
/// `Unknown` for a Move this Environment doesn't hold; `Failed` for one that
/// finished, which can't be given up.
#[cfg_attr(
    not(test),
    expect(
        clippy::unused_async,
        reason = "the router awaits every Move operation alike, and this one only touches memory"
    )
)]
pub(crate) async fn abandon(shared: &Arc<Shared>, mv: MoveId) -> Result<(), MoveFailure> {
    if let Some((workspace, _)) = hold::find(shared, mv) {
        hold::lift(shared, workspace, mv, Some(MoveState::Abandoned));
        return Ok(());
    }
    match status(shared, mv) {
        MoveState::Abandoned | MoveState::Expired => Ok(()),
        MoveState::Finished | MoveState::Reclaimed => Err(failed("the Move already finished")),
        MoveState::Prepared | MoveState::Unknown => Err(MoveFailure::Unknown),
    }
}

/// What became of the Move `mv`, by `shared`'s holds and ledger. A Move with a
/// hold is `Prepared` and its hold is renewed; one the ledger has `Prepared`
/// and no hold keeps lost it to a restart, and is `Expired`.
///
/// A ledger that can't be read answers `Prepared` too, which a target leaves
/// alone and asks about again: it discards its arrival on any other guess.
pub(crate) fn status(shared: &Shared, mv: MoveId) -> MoveState {
    if hold::touch(shared, mv) {
        return MoveState::Prepared;
    }
    match ledger::out_state(shared, mv) {
        Ok(MoveState::Prepared) => {
            hold::note(shared, mv, MoveState::Expired);
            hold::remove_package(&package::path_of(shared, mv));
            MoveState::Expired
        }
        Ok(other) => other,
        Err(error) => {
            tracing::error!(
                target: "ensemblr_daemon::moves::ledger",
                %error, %mv, "couldn't read the Move ledger"
            );
            MoveState::Prepared
        }
    }
}
