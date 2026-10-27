//! Builder B (phase 16): moving a Workspace's state between Machines.
//! Bundle parts (a WIP commit through a temporary index, the commits origin
//! doesn't have, the checkpoint, Orphaned and archive refs; chunked to the
//! server's file limit), `.context/` as files plus events (Concierge ADR
//! 0074's path safety), Sessions' transcripts at this Machine's place for
//! each Harness, timeline ranges, Orphaned refs (never overwritten), and
//! Projects on this Machine: mapped to a clone, or cloned from their
//! remote. Every git command goes through `git::cli`, one at a time per
//! Project's clone (its git lock), off the async threads.
//!
//! - `bundle`: the git of a part, written and applied; `git` its plumbing.
//! - `chunks`: a bundle's bytes as blobs, through the [`SyncPort`].
//! - `context`, `history`: `.context/`, transcripts and timelines.
//! - `place`: a Project's clone and a Workspace's worktree here.
//! - `rows`: the Workspace's Subject folded from the log, and the local
//!   rows (`workspace_sync`).
//! - `idle`: the idle-part timer.
//!
//! The seams the lease (Builder C) calls take the engine as their port;
//! each has a `_with` twin that takes any [`SyncPort`], which the tests
//! give a fake.

mod bundle;
mod chunks;
mod context;
mod git;
mod history;
mod idle;
mod place;
mod rows;
#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use ensemblr_core::sync::{BundleRecord, SyncEvent, WorkspaceSync};
use ensemblr_core::{BranchName, MachineId, ProjectId, Workspace, WorkspaceId};
use ensemblr_protocol::{Failure, Response};
use ensemblr_sync::files::disk;
use ensemblr_sync::files::parts::Staged;

use self::bundle::Now;
use self::git::Git;
use self::history::{Homes, Moving};
use crate::git::{WorkspaceGit, cli};
use crate::shared::Shared;
use crate::sync::port::{SyncPort, SyncProblem};
use crate::workspaces;

/// What the name of every temporary file the hand-over makes starts with.
const PREFIX: &str = ".ensemblr-sync.";

/// The directory in the data directory where bundles, chunks and parts
/// wait while a part is written or applied.
const STAGING: &str = "sync-tmp";

/// What the hand-over keeps while the daemon runs.
#[derive(Debug, Default)]
pub(crate) struct Handover {}

/// Why a part couldn't be written or applied. Each maps to a
/// `SyncFailure` where a request answers it.
#[derive(Debug, thiserror::Error)]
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
    Sync(#[from] SyncProblem),
    /// git, or the disk, failed; the log says why.
    #[error("{0}")]
    Failed(String),
}

/// Why a part is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
pub(crate) struct Applied {
    /// The part now applied, if one was.
    pub(crate) bundle: Option<BundleRecord>,
    /// The Orphaned ref that kept this Machine's own changes first, if it
    /// had any.
    pub(crate) orphaned: Option<String>,
}

/// The Sync server, through the engine.
fn port(shared: &Shared) -> &impl SyncPort {
    &shared.sync.engine
}

/// Runs `work`, which reads or writes files, off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, HandoverError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| HandoverError::Failed("the daemon is stopping".to_owned()))
}

/// Logs `error` on `path` and answers [`HandoverError::Failed`].
fn disk_failed(error: &io::Error, path: &Path) -> HandoverError {
    tracing::warn!(%error, path = %path.display(), "a Bundle part couldn't use a file");
    HandoverError::Failed(format!("couldn't use {}", path.display()))
}

/// Logs a failure that leaves one file or one Session behind, so the part
/// goes on without it; a failure of the server stops it.
fn tolerate(done: Result<(), HandoverError>, what: &str) -> Result<(), HandoverError> {
    match done {
        Err(HandoverError::Sync(problem)) => Err(HandoverError::Sync(problem)),
        Err(error) => {
            tracing::warn!(%error, what, "a part goes without something");
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// The staging directory, made private, its stale leftovers swept.
fn staging(shared: &Shared) -> Result<PathBuf, HandoverError> {
    let directory = shared.config.places.data_dir.join(STAGING);
    disk::private_directory(&directory).map_err(|error| disk_failed(&error, &directory))?;
    let leftovers: Vec<PathBuf> = std::fs::read_dir(&directory)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    disk::sweep(&leftovers);
    Ok(directory)
}

/// This Machine's id on the server, or why there is none.
fn this_machine(port: &impl SyncPort) -> Result<MachineId, HandoverError> {
    port.this_machine()
        .ok_or(HandoverError::Sync(SyncProblem::NotSignedIn))
}

/// `workspace`'s worktree here, its Project and its branch.
fn here(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(WorkspaceGit, Workspace), HandoverError> {
    let place = workspaces::git(shared, workspace)
        .map_err(|failure| HandoverError::Failed(failure.to_string()))?;
    let record = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.clone())
        .ok_or_else(|| HandoverError::Failed("the Workspace isn't here".to_owned()))?;
    Ok((place, record))
}

/// The Sessions of `workspace` with a Harness id, as the hand-over moves
/// them.
fn moving<'a>(record: &Workspace, staging: &'a Path) -> Vec<Moving<'a>> {
    record
        .sessions
        .iter()
        .filter_map(|(session, opened)| {
            Some(Moving {
                workspace: record.id,
                session: *session,
                harness: opened.harness,
                id: opened.harness_session?.to_base(),
                staging,
            })
        })
        .collect()
}

/// Writes a part of `workspace` and its event: `None` when nothing changed
/// since the last one and it is an idle part. A release always writes
/// `WorkspaceReleased`, with the last part when nothing changed.
pub(crate) async fn store_part(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    reason: PartReason,
) -> Result<Option<BundleRecord>, HandoverError> {
    store_part_with(shared, port(shared), &Homes::here(), workspace, reason).await
}

/// [`store_part`] through `port`, with the Harnesses' homes `homes`.
async fn store_part_with(
    shared: &Shared,
    port: &impl SyncPort,
    homes: &Homes,
    workspace: WorkspaceId,
    reason: PartReason,
) -> Result<Option<BundleRecord>, HandoverError> {
    this_machine(port)?;
    let (place, record) = here(shared, workspace)?;
    let lock = shared.state.project_lock(record.project);
    let _held = lock.lock().await;
    let folded = rows::workspace(shared, workspace)?;
    let row = rows::row(shared, workspace)?;
    let staging = staging(shared)?;
    let git = Git {
        config: &shared.config,
        dir: &place.worktree,
    };
    tolerate(
        fetch_orphans(
            port,
            (git, &place.remote, workspace),
            &folded.sync,
            &staging,
        )
        .await,
        "another Machine's Orphaned ref",
    )?;
    send_files(
        shared,
        port,
        homes,
        (&place, &record),
        &folded.sync,
        &staging,
    )
    .await?;
    let archived = reason == PartReason::Archive;
    let now = bundle::now(git, &place, workspace, &record.branch, (archived, &staging)).await?;
    let unchanged = row.digest.as_deref() == Some(now.digest.as_slice());
    let reused = match (unchanged, reason, &folded.sync.latest) {
        (true, PartReason::Idle, _) => return Ok(None),
        (true, _, Some(latest)) => Some(latest.record.clone()),
        _ => None,
    };
    let stored = if let Some(reused) = reused {
        reused
    } else {
        let mut staged = Staged::default();
        let written = bundle::write(
            git,
            (&place, workspace, &record.branch),
            &now,
            &folded.sync.chain,
            (&staging, &mut staged),
        )
        .await?;
        let chunks = chunks::upload(
            port,
            (&written.file, written.record.size),
            (&staging, &mut staged),
        )
        .await?;
        BundleRecord {
            chunks,
            ..written.record
        }
    };
    let event = match reason {
        PartReason::Idle => SyncEvent::BundleStored {
            bundle: stored.clone(),
        },
        PartReason::Release | PartReason::Archive => SyncEvent::WorkspaceReleased {
            to: folded.sync.wanted_by.as_ref().map(|wanted| wanted.machine),
            bundle: stored.clone(),
        },
    };
    rows::record(shared, workspace, event, |sql| {
        rows::put_row(sql, workspace, &now.digest, None, Some(stored.part))
    })?;
    Ok(Some(stored))
}

/// Sends what changed of `record`'s files besides git: `.context/`, each
/// Session's transcript and timeline.
async fn send_files(
    shared: &Shared,
    port: &impl SyncPort,
    homes: &Homes,
    (place, record): (&WorkspaceGit, &Workspace),
    sync: &WorkspaceSync,
    staging: &Path,
) -> Result<(), HandoverError> {
    tolerate(
        context::send(shared, port, (record.id, &place.worktree), &sync.context).await,
        ".context/",
    )?;
    for moving in moving(record, staging) {
        let (homes, worktree) = (homes.clone(), place.worktree.clone());
        let at =
            blocking(move || history::place(&homes, moving.harness, moving.id, &worktree)).await?;
        if let Some(at) = at {
            let logged = sync
                .transcripts
                .get(&moving.session)
                .map_or(&[][..], Vec::as_slice);
            tolerate(
                history::send_transcript(shared, port, (moving, &at), logged).await,
                "a transcript",
            )?;
        }
        tolerate(
            history::send_timeline(shared, port, moving).await,
            "a timeline",
        )?;
    }
    Ok(())
}

/// Brings down what `record`'s files besides git are on the server.
async fn bring_down_files(
    shared: &Shared,
    port: &impl SyncPort,
    homes: &Homes,
    (worktree, record): (&Path, &Workspace),
    sync: &WorkspaceSync,
    staging: &Path,
) -> Result<(), HandoverError> {
    tolerate(
        context::bring_down(shared, port, (record.id, worktree), &sync.context).await,
        ".context/",
    )?;
    for moving in moving(record, staging) {
        let (homes, at) = (homes.clone(), worktree.to_owned());
        let place =
            blocking(move || history::place(&homes, moving.harness, moving.id, &at)).await?;
        if let (Some(place), Some(logged)) = (place, sync.transcripts.get(&moving.session)) {
            tolerate(
                history::bring_down_transcript(shared, port, (moving, &place), logged).await,
                "a transcript",
            )?;
        }
        if let Some(logged) = sync.timelines.get(&moving.session) {
            tolerate(
                history::bring_down_timeline(shared, port, moving, logged).await,
                "a timeline",
            )?;
        }
    }
    Ok(())
}

/// Takes in every Orphaned ref of `workspace` another Machine kept that
/// this clone lacks, so every later part carries it too.
async fn fetch_orphans(
    port: &impl SyncPort,
    (git, remote, workspace): (Git<'_>, &str, WorkspaceId),
    sync: &WorkspaceSync,
    staging: &Path,
) -> Result<(), HandoverError> {
    for orphan in &sync.orphans {
        if !bundle::allowed(workspace, &orphan.name) || git.resolve(&orphan.name).await.is_some() {
            continue;
        }
        bundle::fetch_missing(git, remote, &orphan.bundle).await?;
        let mut staged = Staged::default();
        let file = chunks::download(
            port,
            (&orphan.bundle.chunks, orphan.bundle.size),
            (staging, &mut staged),
        )
        .await?;
        bundle::apply(git, workspace, &orphan.bundle, &file).await?;
    }
    Ok(())
}

/// Brings `workspace` here from its newest parts, keeping this Machine's
/// own unsent changes as an Orphaned ref first; writes `LeaseTaken`.
pub(crate) async fn apply_latest(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Applied, HandoverError> {
    apply_latest_with(shared, port(shared), &Homes::here(), workspace).await
}

/// [`apply_latest`] through `port`, with the Harnesses' homes `homes`.
async fn apply_latest_with(
    shared: &Shared,
    port: &impl SyncPort,
    homes: &Homes,
    workspace: WorkspaceId,
) -> Result<Applied, HandoverError> {
    let this = this_machine(port)?;
    let folded = rows::workspace(shared, workspace)?;
    let (record, (root, project_slug)) = arriving(shared, &folded)?;
    let lock = shared.state.project_lock(record.project);
    let _held = lock.lock().await;
    let staging = staging(shared)?;
    let existing = workspaces::git(shared, workspace).ok();
    let cut_off = folded.sync.holder.filter(|holder| *holder != this);
    let mut orphaned = None;
    if let Some(place) = &existing {
        match before_applying(shared, port, (this, place, &record), &folded.sync, &staging).await? {
            Before::Current(digest) => {
                taken(shared, (workspace, this, cut_off), &digest)?;
                return Ok(Applied {
                    bundle: folded.sync.latest.map(|latest| latest.record),
                    orphaned: None,
                });
            }
            Before::Apply(kept) => orphaned = kept,
        }
    }
    let Some(newest) = folded.sync.chain.last().cloned() else {
        return Err(HandoverError::Failed(
            "no part of the Workspace went up yet".to_owned(),
        ));
    };
    let remote = existing.as_ref().map_or_else(
        || ensemblr_core::layers::DEFAULT_REMOTE.to_owned(),
        |place| place.remote.clone(),
    );
    let root_git = Git {
        config: &shared.config,
        dir: &root,
    };
    take_in(port, (root_git, &remote, workspace), &folded.sync, &staging).await?;
    let worktree = check_out(
        shared,
        (workspace, &record, &project_slug),
        (&root, existing.as_ref()),
        &newest,
    )
    .await?;
    let place = workspaces::git(shared, workspace)
        .map_err(|failure| HandoverError::Failed(failure.to_string()))?;
    bring_down_files(
        shared,
        port,
        homes,
        (&worktree, &record),
        &folded.sync,
        &staging,
    )
    .await?;
    let git = Git {
        config: &shared.config,
        dir: &worktree,
    };
    let now = bundle::now(git, &place, workspace, &newest.branch, (false, &staging)).await?;
    taken(shared, (workspace, this, cut_off), &now.digest)?;
    // Its Sessions, with their timelines brought down, continue here.
    crate::sessions::imported(shared, workspace);
    shared.live.worktree_changed(workspace, Some(&place));
    workspaces::publish(shared, workspace);
    Ok(Applied {
        bundle: Some(newest),
        orphaned,
    })
}

/// The record of the Workspace `folded` holds, and its Project's clone and
/// folder name here.
///
/// # Errors
///
/// [`HandoverError::ProjectNotHere`], with its remote, when the Project
/// has no clone here.
fn arriving(
    shared: &Shared,
    folded: &rows::Folded,
) -> Result<(Workspace, (PathBuf, String)), HandoverError> {
    let no_such = || HandoverError::Failed("no such Workspace".to_owned());
    let id = folded.workspace.as_ref().ok_or_else(no_such)?.id;
    let subject = ensemblr_event::Subject {
        kind: ensemblr_core::events::WORKSPACE,
        id: id.uuid(),
    };
    let events = shared
        .state
        .store()
        .subject_events(subject)
        .map_err(|error| rows::store_failed(&error))?;
    // A Collaborator's Workspace arrives in Approval required.
    let record = crate::collaborators::seen_here(shared, folded.workspace.clone(), &events)
        .ok_or_else(no_such)?;
    let project = shared
        .state
        .records()
        .projects
        .get(&record.project)
        .map(|entry| (entry.place.path.clone(), entry.place.slug.clone()));
    if let Some(project) = project {
        return Ok((record, project));
    }
    let remote = rows::project(shared, record.project)?.and_then(|project| project.remote);
    Err(HandoverError::ProjectNotHere { remote })
}

/// Takes in the other Machines' Orphaned refs and every part of the chain
/// in `sync` the clone lacks, in order.
async fn take_in(
    port: &impl SyncPort,
    (git, remote, workspace): (Git<'_>, &str, WorkspaceId),
    sync: &WorkspaceSync,
    staging: &Path,
) -> Result<(), HandoverError> {
    tolerate(
        fetch_orphans(port, (git, remote, workspace), sync, staging).await,
        "another Machine's Orphaned ref",
    )?;
    for part in &sync.chain {
        if bundle::holds(git, part).await {
            continue;
        }
        bundle::fetch_missing(git, remote, part).await?;
        let mut staged = Staged::default();
        let file =
            chunks::download(port, (&part.chunks, part.size), (staging, &mut staged)).await?;
        bundle::apply(git, workspace, part, &file).await?;
    }
    Ok(())
}

/// What this Machine's own worktree needs before parts are applied over
/// it.
enum Before {
    /// It holds what the newest part holds, or no part went up: nothing to
    /// apply. Its digest.
    Current(Vec<u8>),
    /// Apply them, its own changes, if it had any, kept first as this
    /// Orphaned ref.
    Apply(Option<String>),
}

/// Looks at the worktree at `place` before parts are applied: unchanged
/// since this Machine's own newest part, it is current; changed since what
/// this Machine last wrote or applied, its changes are kept as an Orphaned
/// ref first.
async fn before_applying(
    shared: &Shared,
    port: &impl SyncPort,
    (this, place, record): (MachineId, &WorkspaceGit, &Workspace),
    sync: &WorkspaceSync,
    staging: &Path,
) -> Result<Before, HandoverError> {
    let git = Git {
        config: &shared.config,
        dir: &place.worktree,
    };
    let now = bundle::now(git, place, record.id, &record.branch, (false, staging)).await?;
    let unchanged = rows::row(shared, record.id)?.digest.as_deref() == Some(now.digest.as_slice());
    let own = sync
        .latest
        .as_ref()
        .is_none_or(|latest| latest.event.machine == this);
    if (unchanged && own) || sync.chain.is_empty() {
        return Ok(Before::Current(now.digest));
    }
    if unchanged {
        return Ok(Before::Apply(None));
    }
    let keeping = Keeping {
        workspace: record.id,
        git,
        place,
        branch: &record.branch,
        this,
        staging,
    };
    let latest = sync.latest.as_ref().map(|latest| &latest.record);
    keep(shared, port, keeping, now, latest)
        .await
        .map(|name| Before::Apply(Some(name)))
}

/// Puts `part`'s branch and files into `workspace`'s worktree, made first
/// when this Machine has none: its path.
async fn check_out(
    shared: &Shared,
    (workspace, record, project_slug): (WorkspaceId, &Workspace, &str),
    (root, existing): (&Path, Option<&WorkspaceGit>),
    part: &BundleRecord,
) -> Result<PathBuf, HandoverError> {
    let failed = |failure: Failure| HandoverError::Failed(failure.to_string());
    let (path, new) = if let Some(place) = existing {
        (place.worktree.clone(), None)
    } else {
        let place = place::new_place(shared, (workspace, record), project_slug).map_err(failed)?;
        (place.path.clone(), Some(place))
    };
    let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let worktrees = cli::worktree_list(&shared.config, root)
        .await
        .map_err(failed)?;
    if let Some(holder) = worktrees.iter().find(|entry| {
        entry.branch.as_deref() == Some(part.branch.as_str()) && entry.path != canonical
    }) {
        return Err(HandoverError::BranchCheckedOut(holder.path.clone()));
    }
    let root_git = Git {
        config: &shared.config,
        dir: root,
    };
    if new.is_some() {
        root_git
            .run([
                OsStr::new("worktree"),
                OsStr::new("add"),
                OsStr::new("--quiet"),
                OsStr::new("--detach"),
                path.as_os_str(),
                OsStr::new(part.head.as_str()),
            ])
            .await?;
    } else {
        shared.live.worktree_changed(workspace, None);
    }
    context::ignore(&path).map_err(|error| disk_failed(&error, &path))?;
    let worktree = Git {
        config: &shared.config,
        dir: &path,
    };
    bundle::check_out(worktree, &part.branch, &part.head, &part.wip).await?;
    if let Some(place) = new {
        let record = Workspace {
            branch: part.branch.clone(),
            ..record.clone()
        };
        place::settle(shared, (workspace, record), place).map_err(failed)?;
    }
    Ok(path)
}

/// Records that this Machine took `workspace`'s lease, holding `digest`.
fn taken(
    shared: &Shared,
    (workspace, this, cut_off): (WorkspaceId, MachineId, Option<MachineId>),
    digest: &[u8],
) -> Result<(), HandoverError> {
    let event = SyncEvent::LeaseTaken {
        machine: this,
        cut_off,
    };
    rows::record(shared, workspace, event, |sql| {
        rows::put_row(sql, workspace, digest, None, None)
    })?;
    crate::sync::feed::workspaces_changed(shared);
    Ok(())
}

/// What keeping an Orphaned ref works on.
#[derive(Clone, Copy)]
struct Keeping<'a> {
    workspace: WorkspaceId,
    git: Git<'a>,
    place: &'a WorkspaceGit,
    branch: &'a BranchName,
    this: MachineId,
    staging: &'a Path,
}

/// Keeps what `now` holds as an Orphaned ref, uploads a part that carries
/// it, and writes `OrphanKept`: the ref.
async fn keep(
    shared: &Shared,
    port: &impl SyncPort,
    keeping: Keeping<'_>,
    now: Now,
    latest: Option<&BundleRecord>,
) -> Result<String, HandoverError> {
    let workspace = keeping.workspace;
    let name = bundle::orphan_name(workspace, keeping.this, Utc::now());
    let name = bundle::create_orphan(keeping.git, &name, &now.wip).await?;
    let now = bundle::refreshed(keeping.git, (workspace, keeping.branch), now).await?;
    let mut staged = Staged::default();
    let written = bundle::write_orphan(
        keeping.git,
        (keeping.place, keeping.branch),
        (&name, &now.wip, &now.head),
        latest,
        (keeping.staging, &mut staged),
    )
    .await?;
    let chunks = chunks::upload(
        port,
        (&written.file, written.record.size),
        (keeping.staging, &mut staged),
    )
    .await?;
    let event = SyncEvent::OrphanKept {
        machine: keeping.this,
        name: name.clone(),
        bundle: BundleRecord {
            chunks,
            ..written.record
        },
    };
    rows::record(shared, workspace, event, |sql| {
        rows::put_row(sql, workspace, &now.digest, None, None)
    })?;
    crate::sync::feed::workspaces_changed(shared);
    Ok(name)
}

/// Keeps what this Machine changed in `workspace` after its lease left as
/// an Orphaned ref, uploads it and writes `OrphanKept`: the ref, or `None`
/// when nothing changed.
pub(crate) async fn keep_orphan(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Option<String>, HandoverError> {
    keep_orphan_with(shared, port(shared), workspace).await
}

/// [`keep_orphan`] through `port`.
async fn keep_orphan_with(
    shared: &Shared,
    port: &impl SyncPort,
    workspace: WorkspaceId,
) -> Result<Option<String>, HandoverError> {
    let this = this_machine(port)?;
    let Ok((place, record)) = here(shared, workspace) else {
        return Ok(None);
    };
    let lock = shared.state.project_lock(record.project);
    let _held = lock.lock().await;
    let folded = rows::workspace(shared, workspace)?;
    let row = rows::row(shared, workspace)?;
    let staging = staging(shared)?;
    let git = Git {
        config: &shared.config,
        dir: &place.worktree,
    };
    let now = bundle::now(git, &place, workspace, &record.branch, (false, &staging)).await?;
    if row.digest.as_deref() == Some(now.digest.as_slice()) {
        return Ok(None);
    }
    let keeping = Keeping {
        workspace,
        git,
        place: &place,
        branch: &record.branch,
        this,
        staging: &staging,
    };
    let latest = folded.sync.latest.as_ref().map(|latest| &latest.record);
    keep(shared, port, keeping, now, latest).await.map(Some)
}

/// `Sync(ProjectHere)` once `path`, a clone of `project`'s remote, is its
/// place here.
pub(crate) async fn map_project(
    shared: &Arc<Shared>,
    project: ProjectId,
    path: PathBuf,
) -> Result<Response, Failure> {
    place::map(shared, project, path).await
}

/// `Sync(ProjectHere)` once `project` is cloned from its remote into the
/// root.
pub(crate) async fn clone_project(
    shared: &Arc<Shared>,
    project: ProjectId,
) -> Result<Response, Failure> {
    place::clone(shared, project).await
}

/// Forgets what the hand-over keeps of `workspace`, which the server
/// removed for good: its rows, its WIP ref and its Orphaned refs. Its
/// worktree is the lifecycle's to remove.
pub(crate) async fn forget(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let folded = match rows::workspace(shared, workspace) {
        Ok(folded) => folded,
        Err(error) => {
            tracing::warn!(%error, %workspace, "couldn't read a removed Workspace");
            return;
        }
    };
    let sessions: Vec<String> = folded
        .workspace
        .iter()
        .flat_map(|record| record.sessions.keys().map(ToString::to_string))
        .collect();
    if let Err(error) = shared
        .state
        .store()
        .local(|sql| rows::forget(sql, workspace, &sessions))
    {
        tracing::warn!(%error, %workspace, "couldn't forget a removed Workspace's rows");
    }
    let root = folded.workspace.as_ref().and_then(|record| {
        shared
            .state
            .records()
            .projects
            .get(&record.project)
            .map(|entry| entry.place.path.clone())
    });
    let Some(root) = root else {
        return;
    };
    let git = Git {
        config: &shared.config,
        dir: &root,
    };
    let orphaned = git
        .refs(&[format!(
            "{}orphaned/{workspace}/",
            ensemblr_core::sync::REF_ROOT
        )])
        .await
        .unwrap_or_default();
    let names = orphaned
        .into_iter()
        .map(|bundled| bundled.name)
        .chain([bundle::wip_ref(workspace)]);
    for name in names {
        if let Err(failure) = cli::delete_ref(&shared.config, &root, &name).await {
            tracing::debug!(%failure, %name, "couldn't delete a removed Workspace's ref");
        }
    }
}

/// Starts the idle-part timer on [`crate::lease::idle_changes`].
pub(crate) fn started(shared: &Arc<Shared>) {
    idle::start(shared);
}
