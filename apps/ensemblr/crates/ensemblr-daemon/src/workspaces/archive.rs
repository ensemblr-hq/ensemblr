//! Archive, restore and delete (the guide's "Archiving and history";
//! Ensemblr 0.2 ADR 0027).
//!
//! Archiving keeps what git can't: `.context/` and the files to copy go
//! into a fresh `archived-contexts/<project>/<workspace>-<timestamp>/`,
//! uncommitted and untracked work into a snapshot commit at
//! `refs/ensemblr/archived/<id>` on top of the branch tip. Only once all of
//! it is kept does the worktree go; the branch stays unless the settings
//! say to delete a branch the Workspace cut, and the snapshot is taken even
//! then, so its ref still pins the branch's commits (ADR 0173). Restoring
//! puts it all back, the branch recreated from the snapshot's parent when
//! it went, the snapshot unstaged. Deleting removes everything for good.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use ensemblr_core::branch::may_delete_branch;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{Lifecycle, WorkspaceId, layers};
use ensemblr_protocol::{Capture, Failure, KeptBecause, Notice, Response, SetupState, WorkState};

use super::{base, copy_files, setup};
use crate::files;
use crate::git::cli;
use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::state::{ProjectEntry, Records, WorkspaceEntry};
use crate::store::{self, ArchiveRow};
use crate::{spawn, terminals, workspaces};

/// The file beside an archive's `.context/` that says what it is.
const METADATA: &str = "archive-metadata.json";

/// How long the archive script may run. Archiving holds the Workspace's
/// lock throughout, and a Move's Finish its hold, which lapses after
/// `moves::HOLD_EXPIRES`: a script stuck on something that never comes
/// would keep the Workspace `Archiving` until the daemon restarts.
const SCRIPT_PATIENCE: std::time::Duration = std::time::Duration::from_mins(5);

/// The ref that pins `workspace`'s snapshot and branch history.
fn snapshot_ref(workspace: WorkspaceId) -> String {
    format!("refs/ensemblr/archived/{workspace}")
}

/// The start of the refs that keep `workspace`'s snapshots a restore
/// couldn't apply, each `<id>-<timestamp>`.
pub(super) fn unapplied_prefix(workspace: WorkspaceId) -> String {
    format!("refs/ensemblr/unapplied/{workspace}-")
}

impl Records {
    /// `workspace`'s entry and its Project's.
    ///
    /// # Errors
    ///
    /// [`Failure::UnknownWorkspace`] or [`Failure::UnknownProject`].
    pub(crate) fn workspace_and_project(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(&WorkspaceEntry, &ProjectEntry), Failure> {
        let entry = self
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        let project =
            self.projects
                .get(&entry.workspace.project)
                .ok_or(Failure::UnknownProject {
                    project: entry.workspace.project,
                })?;
        Ok((entry, project))
    }
}

/// The Workspace's entry, its Project's checkout and folder slug.
pub(super) fn current(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(WorkspaceEntry, PathBuf, String), Failure> {
    let records = shared.state.records();
    let (entry, project) = records.workspace_and_project(workspace)?;
    Ok((
        entry.clone(),
        project.place.path.clone(),
        project.place.slug.clone(),
    ))
}

pub(super) fn blocking_failed(error: &tokio::task::JoinError) -> Failure {
    tracing::error!(%error, "a file operation stopped");
    Failure::Internal
}

/// `ArchiveWorkspace`: archives `workspace` of `shared` and answers it.
///
/// # Errors
///
/// An unknown, busy or already archived Workspace, or a failed capture,
/// removal or record.
pub(crate) async fn archive(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    archive_with(shared, workspace, false, || true).await
}

/// An automatic archive of `workspace` (ADR 0283): as [`archive`], but only if
/// `may_go` still says so once the Workspace's lock is held, asked before
/// anything is stopped or discarded. What `may_go` holds is dropped as it
/// returns. It answers for no live Child worktree, so nothing is awaited
/// between a yes and the Workspace being marked `Archiving`.
///
/// # Errors
///
/// What [`archive`] fails with, and [`Failure::WorkspaceBusy`] when `may_go`
/// says no.
pub(crate) async fn archive_if(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    may_go: impl FnOnce() -> bool + Send,
) -> Result<Response, Failure> {
    archive_with(shared, workspace, false, may_go).await
}

/// The archive a Move's `Finish` makes (ADR 0194): as [`archive`], but the
/// branch stays whatever the settings say about deleting a branch the
/// Workspace cut, since the target builds on it and a restore here needs it.
/// Takes the daemon's state and the Workspace, and answers it.
///
/// # Errors
///
/// What [`archive`] fails with.
pub(crate) async fn archive_for_move(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    archive_with(shared, workspace, true, || true).await
}

/// Archives `workspace` under its lock: what [`archive`], [`archive_if`] and
/// [`archive_for_move`] share. `keep_branch` leaves the branch, and `may_go`
/// is the caller's last word once the lock is held.
///
/// # Errors
///
/// An unknown, busy or already archived Workspace, a no from `may_go`, or a
/// failed capture, removal or record.
async fn archive_with(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    keep_branch: bool,
    may_go: impl FnOnce() -> bool + Send,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, root, project_slug) = current(shared, workspace)?;
    if entry.workspace.lifecycle == Lifecycle::Archived {
        return Err(Failure::AlreadyArchived);
    }
    if !may_go() {
        return Err(Failure::WorkspaceBusy { workspace });
    }
    // A child's work is kept under a ref before the Workspace goes (ADR 0205).
    workspaces::children::discard_all(shared, workspace).await?;
    workspaces::set_work(shared, workspace, WorkState::Archiving);
    quiesce(shared, workspace).await;
    let archived = archive_live(shared, &entry, (&root, &project_slug), keep_branch).await;
    if archived.is_err() {
        workspaces::set_work(shared, workspace, settled(&entry));
        if let Ok(git) = workspaces::git(shared, workspace) {
            shared.live.worktree_changed(workspace, Some(&git));
        }
    }
    archived
}

/// What `entry` is once archiving or deleting it failed. Past `git worktree
/// remove` its checkout may be gone all the same: a live one is then
/// `Missing`, which restores or archives again, never `Ready` with no git.
fn settled(entry: &WorkspaceEntry) -> WorkState {
    if entry.workspace.lifecycle == Lifecycle::Live && !workspaces::is_worktree(&entry.place.path) {
        WorkState::Missing
    } else {
        entry.work
    }
}

/// Stops everything that writes into `workspace`'s worktree before it goes
/// (ADR 0154): its setup script, its Sessions' Harnesses, its
/// compute-queue jobs, its terminals, whose scrollback lands in
/// `.context/` first, and their control token (phase 12, closes CT-06).
async fn quiesce(shared: &Arc<Shared>, workspace: WorkspaceId) {
    setup::stop(shared, workspace);
    crate::sessions::stop_workspace(shared, workspace).await;
    shared.sessions.harnesses.forget(workspace);
    crate::compute_queue::workspace_closed(shared, workspace).await;
    terminals::close_workspace(shared, workspace).await;
    crate::control::launch::workspace_closed(shared, workspace);
}

async fn archive_live(
    shared: &Arc<Shared>,
    entry: &WorkspaceEntry,
    (root, project_slug): (&Path, &str),
    keep_branch: bool,
) -> Result<Response, Failure> {
    let workspace = entry.workspace.id;
    let present = workspaces::is_worktree(&entry.place.path);
    let layers = settings::workspace_layers(shared, workspace)?;
    let mut notices = Vec::new();
    if present {
        notices.extend(archive_script(shared, entry, &layers).await);
    }
    let delete_branch = !keep_branch && branch_goes(entry, &layers, &mut notices);
    shared.live.worktree_changed(workspace, None);

    // With no checkout, an earlier attempt that lost it before its row was
    // written left the one copy of `.context/` in a folder: record that one.
    let left = if present {
        None
    } else {
        left_directory(shared, project_slug, workspace)
    };
    let fresh = left.is_none();
    let directory = match left {
        Some(directory) => directory,
        None => new_directory(shared, project_slug, &entry.place.slug)?,
    };
    let kept = if present {
        keep(shared, entry, root, &layers, &directory).await
    } else {
        let files_dir = directory.join("files");
        left_snapshot(root, workspace)
            .map(|snapshot| (snapshot, files_dir.is_dir().then_some(files_dir)))
    };
    let (snapshot, files_dir) = kept.inspect_err(|_| {
        if fresh {
            let _gone = std::fs::remove_dir_all(&directory);
        }
    })?;
    let bytes_reclaimed = if entry.place.path.is_dir() {
        let measured = entry.place.path.clone();
        tokio::task::spawn_blocking(move || files::dir_size(&measured))
            .await
            .map_err(|error| blocking_failed(&error))?
    } else {
        0
    };
    if let Err(failure) = remove(shared, entry, root, delete_branch).await {
        // Once the worktree is gone the kept folder is the only copy of
        // `.context/`: the next archive finds it again.
        if fresh && workspaces::is_worktree(&entry.place.path) {
            let _gone = std::fs::remove_dir_all(&directory);
        }
        return Err(failure);
    }
    let row = ArchiveRow {
        directory,
        snapshot_ref: snapshot,
        branch_deleted: delete_branch,
        files_dir,
        bytes_reclaimed,
        archived_at: chrono::Utc::now().to_rfc3339(),
    };
    archived(shared, entry, row, notices)
}

/// Runs the archive script, best effort: a failure is a notice.
async fn archive_script(
    shared: &Shared,
    entry: &WorkspaceEntry,
    layers: &LayerData,
) -> Option<Notice> {
    let workspace = entry.workspace.id;
    let command = layers::archive_command(&layers.layers())?;
    let (worktree, environment) = terminals::environment(shared, workspace).await?;
    let status = run_script(shared, &worktree, &command, environment).await;
    (status != Some(0)).then_some(Notice::ArchiveScriptFailed { status })
}

/// Runs `command` in `worktree` with the terminals' environment, its own
/// process group and no pane: its output goes nowhere, and a prompt in it
/// waits for nothing. Its exit status; `None` when it couldn't start or a
/// signal ended it.
async fn run_script(
    shared: &Shared,
    worktree: &Path,
    command: &str,
    environment: Vec<(OsString, Option<OsString>)>,
) -> Option<i32> {
    let mut script = spawn::script(&shared.config, command);
    script
        .current_dir(worktree)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, value) in environment {
        match value {
            Some(value) => script.env(name, value),
            None => script.env_remove(name),
        };
    }
    // With no pane nothing can answer a prompt, so it doesn't get to ask.
    script.envs(spawn::QUIET);
    let child = script
        .spawn()
        .inspect_err(|error| tracing::warn!(%error, "couldn't start the archive script"))
        .ok()?;
    wait_or_stop(child, SCRIPT_PATIENCE).await
}

/// `child`'s exit status once it ends; `None` when a signal ended it, it
/// was lost, or it ran past `patience`. Either way its whole process group
/// is then killed (`SIGKILL`: a writer that ignores `SIGTERM` mustn't
/// outlive it), so nothing it left running writes into what the archive
/// captures (ADR 0154), and the leader reaped before the archive goes on.
pub(super) async fn wait_or_stop(
    mut child: tokio::process::Child,
    patience: std::time::Duration,
) -> Option<i32> {
    let leader = child.id();
    let ended = tokio::time::timeout(patience, child.wait()).await;
    if ended.is_err() {
        tracing::warn!(
            ?SCRIPT_PATIENCE,
            "the archive script ran out of time; stopping it"
        );
    }
    if let Some(leader) = leader {
        spawn::signal_group(leader, rustix::process::Signal::KILL);
    }
    match ended {
        Ok(Ok(status)) => status.code(),
        Ok(Err(error)) => {
            tracing::warn!(%error, "lost the archive script");
            None
        }
        Err(_) => {
            let _reaped = child.wait().await;
            None
        }
    }
}

/// Whether archiving deletes the branch: when the settings say so and the
/// Workspace cut it; an adopted one is kept, with a notice.
fn branch_goes(entry: &WorkspaceEntry, layers: &LayerData, notices: &mut Vec<Notice>) -> bool {
    let asked = layers::delete_local_branch_on_archive(&layers.layers());
    let goes = asked && may_delete_branch(entry.workspace.ownership);
    if asked && !goes {
        notices.push(Notice::BranchKept {
            reason: KeptBecause::Adopted,
        });
    }
    goes
}

/// Records the archive of `entry`'s Workspace from `row` in `shared` and
/// answers with what it reclaimed and `notices`. An earlier archive's folder,
/// which this one was restored from and replaces, is removed.
fn archived(
    shared: &Arc<Shared>,
    entry: &WorkspaceEntry,
    row: ArchiveRow,
    notices: Vec<Notice>,
) -> Result<Response, Failure> {
    let workspace = entry.workspace.id;
    let event = WorkspaceEvent::Archived {
        branch_deleted: row.branch_deleted,
    };
    workspaces::record(shared, workspace, &event, |sql| {
        store::put_archive(sql, workspace, &row)
    })?;
    let (directory, bytes_reclaimed) = (row.directory.clone(), row.bytes_reclaimed);
    workspaces::change(shared, workspace, |stored| {
        stored.archive = Some(row);
        stored.work = WorkState::Ready;
        stored.setup = SetupState::NotRun;
        stored.settings = ensemblr_core::settings::Parsed::default();
    });
    if let Some(earlier) = &entry.archive
        && earlier.directory != directory
        && earlier
            .directory
            .starts_with(crate::root::places(shared).archived_contexts())
    {
        let _gone = std::fs::remove_dir_all(&earlier.directory);
    }
    let Response::Workspace { summary, .. } = workspaces::answer(shared, workspace, Vec::new())?
    else {
        return Err(Failure::Internal);
    };
    Ok(Response::Archived {
        summary,
        bytes_reclaimed,
        notices,
    })
}

/// A new, never used folder for an archive of `slug`.
fn new_directory(shared: &Shared, project_slug: &str, slug: &str) -> Result<PathBuf, Failure> {
    let parent = crate::root::places(shared)
        .archived_contexts()
        .join(project_slug);
    let failed = |error: std::io::Error| {
        tracing::warn!(%error, "couldn't make the archive's folder");
        Failure::CaptureFailed {
            what: Capture::Context,
        }
    };
    std::fs::create_dir_all(&parent).map_err(failed)?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    for attempt in 1_u32.. {
        let name = if attempt == 1 {
            format!("{slug}-{stamp}")
        } else {
            format!("{slug}-{stamp}-{attempt}")
        };
        let directory = parent.join(name);
        match std::fs::create_dir(&directory) {
            Ok(()) => return Ok(directory),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(failed(error)),
        }
    }
    Err(Failure::Internal)
}

/// What an archive of `entry` cut off between the worktree's removal and
/// its row kept (ADR 0154): its folder, newer than any recorded archive's,
/// and its snapshot. A restore of the `Missing` Workspace puts it back, so
/// the next archive can't overwrite the snapshot that holds the work.
pub(super) fn left_behind(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    project_slug: &str,
) -> Result<Option<ArchiveRow>, Failure> {
    let Some(directory) = left_directory(shared, project_slug, entry.workspace.id) else {
        return Ok(None);
    };
    if entry
        .archive
        .as_ref()
        .is_some_and(|recorded| recorded.directory == directory)
    {
        return Ok(None);
    }
    let files_dir = directory.join("files");
    Ok(Some(ArchiveRow {
        snapshot_ref: left_snapshot(root, entry.workspace.id)?,
        branch_deleted: false,
        files_dir: files_dir.is_dir().then_some(files_dir),
        bytes_reclaimed: 0,
        archived_at: String::new(),
        directory,
    }))
}

/// The newest folder of `project_slug` that an archive of `workspace` kept
/// and never recorded.
fn left_directory(shared: &Shared, project_slug: &str, workspace: WorkspaceId) -> Option<PathBuf> {
    let parent = crate::root::places(shared)
        .archived_contexts()
        .join(project_slug);
    std::fs::read_dir(parent)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|folder| {
            let text = std::fs::read_to_string(folder.path().join(METADATA)).ok()?;
            let metadata: serde_json::Value = serde_json::from_str(&text).ok()?;
            let ours = metadata.get("workspace")?.as_str()? == workspace.to_string();
            let at = metadata.get("archived_at")?.as_str()?.to_owned();
            ours.then(|| (at, folder.path()))
        })
        .max()
        .map(|(_, folder)| folder)
}

/// Keeps what removing the worktree of `entry` would lose in `directory`:
/// `.context/`, the files to copy that `layers` name under `root`, and a
/// snapshot, through `shared`. Returns the snapshot's ref and the files'
/// folder.
///
/// The snapshot is taken even when the branch goes: its ref is then all that
/// keeps the uncommitted work and the branch's commits (ADR 0173).
///
/// # Errors
///
/// Any of them failing fails the archive, and nothing is removed.
async fn keep(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    layers: &LayerData,
    directory: &Path,
) -> Result<(Option<String>, Option<PathBuf>), Failure> {
    let workspace = entry.workspace.id;
    let path = &entry.place.path;
    let (context, kept) = (path.join(".context"), directory.to_owned());
    tokio::task::spawn_blocking(move || files::copy_tree(&context, &kept, Path::new(".context")))
        .await
        .map_err(|error| blocking_failed(&error))?
        .map_err(|error| {
            tracing::warn!(%error, "couldn't keep .context/");
            Failure::CaptureFailed {
                what: Capture::Context,
            }
        })?;
    let files_failed = || Failure::CaptureFailed {
        what: Capture::Files,
    };
    let preserved = copy_files::matching(shared, path, path, root, layers)
        .await
        .map_err(|_| files_failed())?;
    let files_dir = directory.join("files");
    let (from, to, list) = (path.clone(), directory.to_owned(), preserved.clone());
    tokio::task::spawn_blocking(move || {
        let mut unsynced = files::Unsynced::default();
        list.iter().try_for_each(|relative| {
            files::copy_file(
                &from.join(relative),
                &to,
                &Path::new("files").join(relative),
                Some(&mut unsynced),
            )
        })?;
        unsynced.sync()
    })
    .await
    .map_err(|error| blocking_failed(&error))?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't keep the files to copy");
        files_failed()
    })?;
    let snapshot = Some(take_snapshot(shared, workspace, path, root).await?);
    let metadata = serde_json::json!({
        "workspace": workspace,
        "project": entry.workspace.project,
        "name": entry.workspace.name,
        "branch": entry.workspace.branch,
        "ownership": entry.workspace.ownership,
        "base": entry.workspace.base,
        "snapshot_ref": snapshot,
        "files": preserved,
        "archived_at": chrono::Utc::now().to_rfc3339(),
    });
    files::write_atomic(&directory.join(METADATA), metadata.to_string().as_bytes()).map_err(
        |error| {
            tracing::warn!(%error, "couldn't write the archive's metadata");
            Failure::CaptureFailed {
                what: Capture::Context,
            }
        },
    )?;
    Ok((snapshot, Some(files_dir)))
}

/// The archive ref an earlier attempt took before it lost the worktree,
/// for a Workspace archived with no checkout to snapshot.
fn left_snapshot(root: &Path, workspace: WorkspaceId) -> Result<Option<String>, Failure> {
    let name = snapshot_ref(workspace);
    Ok(base::exists(root, &name)?.then_some(name))
}

/// Commits the worktree's uncommitted and untracked work onto its branch
/// tip, and pins it at the Workspace's archive ref.
async fn take_snapshot(
    shared: &Shared,
    workspace: WorkspaceId,
    path: &Path,
    root: &Path,
) -> Result<String, Failure> {
    let failed = || Failure::CaptureFailed {
        what: Capture::Snapshot,
    };
    let (git_dir, _) = workspaces::git_dirs(path).ok_or_else(failed)?;
    let index = shared
        .config
        .places
        .data_dir
        .join("tmp")
        .join(format!("archive-{workspace}.index"));
    let message = format!("ensemblr archive {workspace}");
    let commit = cli::snapshot(&shared.config, path, &git_dir, &index, &message).await;
    let _gone = std::fs::remove_file(&index);
    let commit = commit.map_err(|_| failed())?;
    let name = snapshot_ref(workspace);
    cli::update_ref(&shared.config, root, &name, &commit, None)
        .await
        .map_err(|_| failed())?;
    Ok(name)
}

/// Removes the worktree, sweeps what a running build left, and deletes the
/// branch if `delete_branch`.
pub(super) async fn remove(
    shared: &Shared,
    entry: &WorkspaceEntry,
    root: &Path,
    delete_branch: bool,
) -> Result<(), Failure> {
    let config = &shared.config;
    let path = &entry.place.path;
    let git_lock = shared.state.project_lock(entry.workspace.project);
    let _held = git_lock.lock().await;
    if workspaces::is_worktree(path)
        && let Err(failure) = cli::worktree_remove(config, root, path).await
    {
        // git drops the checkout's `.git` and its admin folder even when a
        // write into the folder fails the rest: past that there is no
        // worktree to keep, only residue to sweep.
        if workspaces::is_worktree(path) {
            return Err(failure);
        }
        tracing::warn!(%failure, "git removed the worktree but not all of its folder");
    }
    workspaces::sweep(shared, path);
    if let Err(failure) = cli::worktree_prune(config, root).await {
        tracing::warn!(%failure, "couldn't prune worktrees");
    }
    let branch = &entry.workspace.branch;
    if delete_branch
        && base::exists(root, &format!("refs/heads/{branch}")).unwrap_or(false)
        && let Err(failure) = cli::branch_delete(config, root, branch).await
    {
        tracing::warn!(%failure, %branch, "couldn't delete the archived branch");
    }
    Ok(())
}

/// `DeleteWorkspace`: its worktree, its cut branch, its archive and
/// unapplied refs and folder, and its record go, for good. An adopted branch stays.
pub(crate) async fn delete(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    delete_locked(shared, workspace).await
}

/// Sets `workspace`'s lock to `locked` in `shared` and returns its updated summary.
///
/// # Errors
///
/// Refuses a live Workspace and returns lookup, operation-lock or store failures.
pub(crate) fn set_locked(
    shared: &Shared,
    workspace: WorkspaceId,
    locked: bool,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, _, _) = current(shared, workspace)?;
    if entry.workspace.lifecycle != Lifecycle::Archived {
        return Err(Failure::NotArchived);
    }
    if entry.workspace.locked != locked {
        workspaces::record(
            shared,
            workspace,
            &WorkspaceEvent::LockChanged { locked },
            |_| Ok(()),
        )?;
    }
    workspaces::answer(shared, workspace, Vec::new())
}

/// Deletes an archived, unlocked `workspace` selected in bulk from `shared`.
/// Returns `Done` after deletion.
///
/// # Errors
///
/// Refuses a live or locked Workspace and returns lookup or deletion failures.
pub(crate) async fn delete_unlocked(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, _, _) = current(shared, workspace)?;
    if entry.workspace.lifecycle != Lifecycle::Archived {
        return Err(Failure::NotArchived);
    }
    if entry.workspace.locked {
        return Err(Failure::WorkspaceLocked);
    }
    delete_locked(shared, workspace).await
}

/// The picker removes nothing unless both the current records and git are untouched.
pub(crate) async fn delete_untouched(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let (entry, _, _) = current(shared, workspace)?;
    let touched = || Failure::WorkspaceTouched { workspace };
    if entry.workspace.lifecycle != Lifecycle::Live
        || entry.work != WorkState::Ready
        || !entry.workspace.sessions.is_empty()
    {
        return Err(touched());
    }
    let git = workspaces::git(shared, workspace)?;
    let totals = tokio::task::spawn_blocking(move || {
        let repo =
            crate::git::read::open(&git.worktree).map_err(|error| workspaces::internal(&error))?;
        if git
            .base
            .as_ref()
            .and_then(|base| crate::stats::base_tip(&repo, base, &git.remote))
            .is_none()
        {
            return Err(Failure::WorkspaceTouched { workspace });
        }
        crate::stats::Stats::compute(&git, None)
            .map(|stats| stats.totals())
            .map_err(|error| workspaces::internal(&error))
    })
    .await
    .map_err(|error| blocking_failed(&error))??;
    if totals.files != 0 || totals.ahead != 0 || has_staged(shared, &entry.place.path).await {
        return Err(touched());
    }
    delete_locked(shared, workspace).await
}

/// Whether the index at `worktree` differs from `HEAD`: a staged edit whose
/// working copy went back to `HEAD` shows in no total. Unknown counts as yes.
async fn has_staged(shared: &Shared, worktree: &Path) -> bool {
    let mut command = cli::git(&shared.config, worktree, &[]);
    command.args(["diff", "--cached", "--quiet", "--no-ext-diff"]);
    !matches!(
        command.status().await.map(|status| status.code()),
        Ok(Some(0))
    )
}

/// Deletes `workspace` of `shared` for good: its Child worktrees, worktree,
/// cut branch, refs, checkpoints, archive folder and record → `Done`. The
/// caller holds its operation lock. A failed removal leaves it as it was.
///
/// # Errors
///
/// A lookup, git, filesystem or store failure.
async fn delete_locked(shared: &Arc<Shared>, workspace: WorkspaceId) -> Result<Response, Failure> {
    let (entry, root, _) = current(shared, workspace)?;
    workspaces::children::discard_all(shared, workspace).await?;
    workspaces::set_work(shared, workspace, WorkState::Deleting);
    shared.live.worktree_changed(workspace, None);
    quiesce(shared, workspace).await;
    let removed = async {
        remove(
            shared,
            &entry,
            &root,
            may_delete_branch(entry.workspace.ownership),
        )
        .await?;
        let name = snapshot_ref(workspace);
        if base::exists(&root, &name)? {
            cli::delete_ref(&shared.config, &root, &name).await?;
        }
        let pattern = format!("{}*", unapplied_prefix(workspace));
        for aside in cli::ref_names(&shared.config, &root, &pattern).await? {
            cli::delete_ref(&shared.config, &root, &aside).await?;
        }
        crate::checkpoints::forget(shared, &root, workspace).await;
        Ok::<(), Failure>(())
    }
    .await;
    if let Err(failure) = removed {
        workspaces::set_work(shared, workspace, settled(&entry));
        return Err(failure);
    }
    if let Some(archive) = &entry.archive
        && archive
            .directory
            .starts_with(crate::root::places(shared).archived_contexts())
        && let Err(error) = std::fs::remove_dir_all(&archive.directory)
    {
        tracing::warn!(%error, "couldn't remove the archive's folder");
    }
    let sessions: Vec<_> = entry.workspace.sessions.keys().copied().collect();
    let targets = &shared.control.bridge.started;
    workspaces::record(shared, workspace, &WorkspaceEvent::Deleted, |sql| {
        crate::control::bridge::Started::clear_saved(sql, &sessions)?;
        workspaces::drop_rows(workspace)(sql)
    })?;
    targets.forget(&sessions);
    crate::media::forget(shared, sessions);
    Ok(Response::Done)
}
