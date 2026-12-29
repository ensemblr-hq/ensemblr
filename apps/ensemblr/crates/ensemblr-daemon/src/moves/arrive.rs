//! The target's side of a Move (ADR 0194). Part C2.
//!
//! `Receive` makes room and notes the arrival in the ledger, `Write` keeps
//! the package a chunk at a time, `Apply` restores git, the worktree,
//! `.context/` and the transcripts without writing anything to the log, and
//! `Commit` takes the events and rows in and makes the Workspace live, in one
//! transaction. The source's `Finish` is the commit point: after it only
//! `Commit` is left, and it is idempotent. `Discard` removes what `Receive`
//! and `Apply` made and nothing else; what `Apply` made is listed in the
//! ledger before it is made, so a crash leaves nothing unaccounted for.

mod branch;
mod commit;
mod created;
pub(super) mod finish;
mod place;
mod record;
#[cfg(test)]
mod tests;
mod unpack;

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::{Lifecycle, MoveId, ProjectId, Workspace, WorkspaceId};
use ensemblr_protocol::{BLOB_CHUNK_MAX, BlobChunk, MoveFailure, MoveManifest, PendingArrival};

pub(super) use commit::commit;

use self::created::{Chosen, Created, undo};
use super::MOVE_MOST;
use super::ledger::{self, InRow, InState};
use crate::shared::Shared;
use crate::workspace_bundle::{self, BundleError};

/// What a target needs free beyond twice the package: room to restore it.
const SPARE: u64 = 512 * 1024 * 1024;

/// How long an arrival may sit receiving, without a chunk, before a start
/// sweeps it: an hour.
const RECEIVING_STALE: i64 = 60 * 60;

/// `reason` as the failure a Move answers for what git or the disk did.
pub(super) fn failed(reason: impl Into<String>) -> MoveFailure {
    MoveFailure::Failed {
        reason: reason.into(),
    }
}

/// Runs `work`, which reads or writes files, off the async threads, and
/// answers what it returned, or a failure when the daemon is stopping.
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, MoveFailure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| failed("the daemon is stopping"))
}

fn disk(error: &std::io::Error, path: &Path) -> MoveFailure {
    tracing::warn!(%error, path = %path.display(), "a Move couldn't use a file");
    failed(format!("couldn't use {}", path.display()))
}

/// `<data>/moves/in/<mv>/`: where an arrival is staged.
pub(super) fn staging_dir(shared: &Shared, mv: MoveId) -> PathBuf {
    shared
        .config
        .places
        .data_dir
        .join("moves")
        .join("in")
        .join(mv.to_string())
}

pub(super) fn lock_arrival(
    shared: &Shared,
    mv: MoveId,
) -> Result<tokio::sync::OwnedMutexGuard<()>, MoveFailure> {
    let row = row_of(shared, mv)?;
    shared
        .state
        .workspace_lock(row.manifest.workspace)
        .map_err(|_| failed("another operation holds this Workspace"))
}

fn package_of(staging: &Path) -> PathBuf {
    staging.join("package")
}

/// The arrival of `mv`, or `Unknown`.
fn row_of(shared: &Shared, mv: MoveId) -> Result<InRow, MoveFailure> {
    ledger::in_get(shared, mv)?.ok_or(MoveFailure::Unknown)
}

/// The bytes free for a user on the disk `path` is on.
fn free_bytes(path: &Path) -> Option<u64> {
    let stat = rustix::fs::statvfs(path).ok()?;
    Some(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// Makes room for a package; answers the chunk size.
///
/// A second `Receive` of an arrival still receiving answers the same, so a
/// dropped connection resumes.
///
/// # Errors
///
/// `AlreadyHere` for a Workspace that is live here, `TooLarge`, `DiskFull`,
/// and `Failed` for an unknown Project, another arrival of the same
/// Workspace, or the disk.
pub(crate) async fn receive(
    shared: &Arc<Shared>,
    manifest: MoveManifest,
    project: ProjectId,
) -> Result<u32, MoveFailure> {
    let _held = shared
        .state
        .workspace_lock(manifest.workspace)
        .map_err(|_| failed("another operation holds this Workspace"))?;
    if let Some(row) = ledger::in_get(shared, manifest.mv)? {
        return match row.state {
            InState::Receiving => Ok(BLOB_CHUNK_MAX),
            _ => Err(failed("this Move has been received here already")),
        };
    }
    refuse_if_unfit(shared, &manifest, project)?;
    let staging = staging_dir(shared, manifest.mv);
    let made = staging.clone();
    blocking(move || {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&made)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(package_of(&made))
            .map(|_| ())
    })
    .await?
    .map_err(|error| disk(&error, &staging))?;
    let begun = ledger::in_started(shared, &manifest).and_then(|()| {
        let root = project_root(shared, project)?;
        let created = Created {
            project: Some(project),
            root: Some(root),
            ..Created::default()
        };
        ledger::in_created(shared, manifest.mv, &created.to_json())
    });
    if let Err(failure) = begun {
        let _gone = std::fs::remove_dir_all(&staging);
        return Err(failure);
    }
    Ok(BLOB_CHUNK_MAX)
}

fn project_root(shared: &Shared, project: ProjectId) -> Result<PathBuf, MoveFailure> {
    shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or_else(|| failed("this Environment has no such Project"))
}

/// Whether the target can take the Move at all: before anything is made.
fn refuse_if_unfit(
    shared: &Shared,
    manifest: &MoveManifest,
    project: ProjectId,
) -> Result<(), MoveFailure> {
    if manifest.size > MOVE_MOST {
        return Err(MoveFailure::TooLarge {
            size: manifest.size,
            limit: MOVE_MOST,
            largest: Vec::new(),
        });
    }
    project_root(shared, project)?;
    let live_here = shared
        .state
        .records()
        .workspaces
        .get(&manifest.workspace)
        .is_some_and(|entry| entry.workspace.lifecycle == Lifecycle::Live);
    if live_here {
        return Err(MoveFailure::AlreadyHere);
    }
    let waiting = ledger::in_open(shared)?
        .iter()
        .any(|row| row.manifest.workspace == manifest.workspace);
    if waiting {
        return Err(failed("another Move of this Workspace is waiting here"));
    }
    let needed = manifest.size.saturating_mul(2).saturating_add(SPARE);
    let data = &shared.config.places.data_dir;
    match free_bytes(data) {
        Some(free) if free < needed => Err(MoveFailure::DiskFull { needed, free }),
        _ => Ok(()),
    }
}

/// Keeps the next bytes, in order; answers the size received.
///
/// # Errors
///
/// `Unknown`, `OutOfOrder` with the size held, and `Failed` for bytes that
/// aren't base64, more than the package holds, or the disk.
pub(crate) async fn write(
    shared: &Shared,
    mv: MoveId,
    offset: u64,
    bytes: &str,
) -> Result<u64, MoveFailure> {
    let _held = lock_arrival(shared, mv)?;
    let row = row_of(shared, mv)?;
    if row.state != InState::Receiving {
        return Err(failed("the package is complete"));
    }
    let data = BlobChunk {
        offset,
        bytes: bytes.to_owned(),
    }
    .decode()
    .ok_or_else(|| failed("the bytes aren't base64"))?;
    let path = package_of(&staging_dir(shared, mv));
    let size = row.manifest.size;
    let received = blocking(move || append(&path, offset, &data, size)).await??;
    ledger::in_touch(shared, mv)?;
    Ok(received)
}

/// Appends `data` to the package at `path` when `offset` is what it holds.
fn append(path: &Path, offset: u64, data: &[u8], size: u64) -> Result<u64, MoveFailure> {
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .map_err(|error| disk(&error, path))?;
    let held = file.metadata().map_err(|error| disk(&error, path))?.len();
    if offset != held {
        return Err(MoveFailure::OutOfOrder { expected: held });
    }
    let after = held.saturating_add(data.len() as u64);
    if after > size {
        return Err(failed("more bytes than the package holds"));
    }
    file.write_all(data).map_err(|error| disk(&error, path))?;
    Ok(after)
}

/// Checks the hash and restores git, the worktree, `.context/` and the
/// transcripts; the Workspace isn't live yet. Answers the new worktree.
///
/// Asked again of an applied arrival it answers the same worktree. A
/// failure leaves the arrival `applying`, with what was made listed, for
/// `Discard` or `recover` to undo.
///
/// # Errors
///
/// `Unknown`, `HashMismatch`, `OutOfOrder` for a package that isn't all
/// here, `BranchCheckedOut`, `BranchDiverged`, `BaseMissing`, `Failed`.
pub(crate) async fn apply(shared: &Arc<Shared>, mv: MoveId) -> Result<PathBuf, MoveFailure> {
    let _held = lock_arrival(shared, mv)?;
    let row = row_of(shared, mv)?;
    match row.state {
        InState::Applied => {
            return Created::from_json(&row.created)
                .worktree()
                .map(Path::to_path_buf)
                .ok_or_else(|| failed("the applied worktree isn't listed"));
        }
        InState::Receiving => {}
        _ => return Err(failed("this arrival isn't waiting to be applied")),
    }
    // Before the ledger moves on: an unfinished upload stays resumable.
    check_package(&package_of(&staging_dir(shared, mv)), &row.manifest).await?;
    if !ledger::in_advance(shared, mv, &[InState::Receiving], InState::Applying)? {
        return Err(failed("this arrival is being applied already"));
    }
    let worktree = run_apply(shared, &row).await?;
    ledger::in_advance(shared, mv, &[InState::Applying], InState::Applied)?;
    Ok(worktree)
}

/// Everything `Apply` does for the arrival `row`, in order, each thing listed
/// before it is done, with `shared` the daemon; answers the new worktree. The
/// branch is noted before anything can fail: a discard deletes it only if this
/// Move made it.
///
/// # Errors
///
/// What refuses the package, and `Failed` for git or the disk.
async fn run_apply(shared: &Arc<Shared>, row: &InRow) -> Result<PathBuf, MoveFailure> {
    let manifest = &row.manifest;
    let mv = manifest.mv;
    let staging = staging_dir(shared, mv);
    let opened = unpack_package(&staging).await?;
    let workspace = fold(&opened.state, manifest.workspace)?;

    let mut created = Created::from_json(&row.created);
    let (project, root) = project_and_root(&created)?;
    let project_lock = shared.state.project_lock(project);
    let _held = project_lock.lock().await;
    let record = match opened.state.bundle.clone() {
        Some(record) => record,
        None => {
            branch::derive(
                shared,
                (&root, project),
                (
                    manifest.workspace,
                    &manifest.branch,
                    workspace.base.as_ref(),
                ),
                &opened.bundle,
            )
            .await?
        }
    };
    vet_package(shared, manifest, &workspace, &record, &opened.state)?;
    let allocated = choose_place(shared, project, manifest, &workspace, &mut created)?;
    created.branch = Some(manifest.branch.clone());
    created.branch_before = crate::git::cli::rev_parse(
        &shared.config,
        &root,
        &format!("refs/heads/{}", manifest.branch),
    )
    .await
    .map_err(|_| failed("couldn't read the branch"))?;
    created.branch_existed = created.branch_before.is_some();
    created.branch_applied = Some(record.head.to_string());
    ledger::in_created(shared, mv, &created.to_json())?;

    branch::check(
        shared,
        (&root, project),
        &manifest.branch,
        (&record, &opened.bundle),
    )
    .await?;
    let had = branch::ensemblr_refs(shared, &root).await?;
    created.refs_new = record
        .refs
        .iter()
        .map(|bundled| bundled.name.clone())
        .filter(|name| !had.contains(name))
        .collect();
    created.worktree_may_exist = true;
    ledger::in_created(shared, mv, &created.to_json())?;

    workspace_bundle::apply_for_move(
        shared,
        (project, &branch::remote(shared, &root, project)),
        manifest.workspace,
        &record,
        &opened.bundle,
        &allocated.path,
    )
    .await
    .map_err(bundle_failed)?;
    place_files(
        shared,
        row,
        &workspace,
        (created, allocated.path.clone()),
        &staging,
    )
    .await?;
    Ok(allocated.path)
}

/// The refusals that come before anything is made, in order.
fn vet_package(
    shared: &Shared,
    manifest: &MoveManifest,
    workspace: &Workspace,
    record: &ensemblr_core::bundle::BundleRecord,
    state: &super::state::MovedState,
) -> Result<(), MoveFailure> {
    // `check` vets the manifest's branch and the checkout takes the record's:
    // a package naming two branches could reset one `check` never saw.
    if record.branch != manifest.branch || workspace.branch != manifest.branch {
        return Err(failed("the package names more than one branch"));
    }
    // Before `refs_new` is journaled: a Discard deletes every ref it names.
    if record
        .refs
        .iter()
        .any(|bundled| !workspace_bundle::allowed(manifest.workspace, &bundled.name))
    {
        return Err(failed("the package names a ref it may not make"));
    }
    // Commit replaces the rows of every Session and comment it names.
    if super::state::names_foreign_rows(shared, manifest.workspace, workspace, state)? {
        return Err(failed(
            "the package names another Workspace's Session or comment",
        ));
    }
    Ok(())
}

/// Opens the package (`apply` has checked it) and keeps its `state.json` beside it.
async fn unpack_package(staging: &Path) -> Result<unpack::Opened, MoveFailure> {
    let package = package_of(staging);
    let opened = {
        let staging = staging.to_path_buf();
        blocking(move || unpack::first_pass(&package, &staging)).await??
    };
    let kept = staging.join("state.json");
    let json = serde_json::to_vec(&opened.state).map_err(|_| failed("couldn't keep state.json"))?;
    std::fs::write(&kept, json).map_err(|error| disk(&error, &kept))?;
    Ok(opened)
}

/// The Project and checkout the arrival's ledger row already names.
fn project_and_root(created: &Created) -> Result<(ProjectId, PathBuf), MoveFailure> {
    let project = created
        .project
        .ok_or_else(|| failed("the arrival lacks its Project"))?;
    let root = created
        .root
        .clone()
        .ok_or_else(|| failed("the arrival lacks its checkout"))?;
    Ok((project, root))
}

/// Chooses the arrival's folder and notes it in `created`.
fn choose_place(
    shared: &Arc<Shared>,
    project: ProjectId,
    manifest: &MoveManifest,
    workspace: &Workspace,
    created: &mut Created,
) -> Result<crate::workspaces::Allocated, MoveFailure> {
    let allocated =
        crate::workspaces::allocate(shared, project, manifest.workspace, &workspace.name).map_err(
            |failure| {
                tracing::warn!(?failure, "couldn't choose a place for an arrival");
                failed("couldn't choose a folder for the Workspace")
            },
        )?;
    created.chosen = Some(Chosen {
        path: allocated.path.clone(),
        slug: allocated.slug.clone(),
        port: allocated.port,
    });
    Ok(allocated)
}

/// The package must be all here, and be the one the source hashed.
async fn check_package(package: &Path, manifest: &MoveManifest) -> Result<(), MoveFailure> {
    let path = package.to_owned();
    let held = blocking(move || std::fs::metadata(&path).map(|found| found.len()))
        .await?
        .map_err(|error| disk(&error, package))?;
    if held != manifest.size {
        return Err(MoveFailure::OutOfOrder { expected: held });
    }
    let path = package.to_owned();
    if blocking(move || unpack::hash_of(&path)).await?? != manifest.hash {
        return Err(MoveFailure::HashMismatch);
    }
    Ok(())
}

/// The Workspace as `state`'s events fold, for its name and its Sessions.
fn fold(
    state: &super::state::MovedState,
    workspace: WorkspaceId,
) -> Result<Workspace, MoveFailure> {
    let mut folded = None;
    for event in &state.events {
        match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
            Ok(read) => folded = events::fold_workspace(folded, workspace, &read),
            Err(error) => tracing::warn!(%error, "an unreadable event in a Move package"),
        }
    }
    folded.ok_or_else(|| failed("the package's events don't make a Workspace"))
}

/// What the bundle code's refusal `error` means for a Move.
fn bundle_failed(error: BundleError) -> MoveFailure {
    match error {
        BundleError::BaseMissing(commit) => MoveFailure::BaseMissing { commit },
        BundleError::Failed(reason) => failed(reason),
    }
}

/// Puts `.context/` and the transcripts of the arrival `row` from its
/// package in `staging` into `worktree`, listing each transcript in
/// `created`'s ledger entry before touching it, and `.context/`'s ignore file
/// last. `shared` is the daemon and `workspace` the one arriving.
async fn place_files(
    shared: &Arc<Shared>,
    row: &InRow,
    workspace: &Workspace,
    (created, worktree): (Created, PathBuf),
    staging: &Path,
) -> Result<(), MoveFailure> {
    let mv = row.manifest.mv;
    let shared = Arc::clone(shared);
    let package = package_of(staging);
    let staging = staging.to_owned();
    let plans = unpack::plans(workspace);
    blocking(move || {
        let homes = shared.config.harness_homes.clone();
        let mut created = created;
        unpack::second_pass(
            &package,
            &unpack::Targets {
                worktree: &worktree,
                homes: &homes,
                plans: &plans,
                staging: &staging,
            },
            |placed| {
                created.transcripts.push(placed.clone());
                ledger::in_created(&shared, mv, &created.to_json())
            },
        )?;
        keep_context_out_of_git(&worktree)
    })
    .await?
}

/// A `.gitignore` inside `worktree`'s `.context/` that ignores everything, as
/// a new Workspace has, unless the package brought one.
fn keep_context_out_of_git(worktree: &Path) -> Result<(), MoveFailure> {
    let context = Path::new(".context");
    let folder = crate::context_files::dir_inside(worktree, context, 0o755)
        .map_err(|error| disk(&error, &worktree.join(context)))?;
    let ignore = folder.join(".gitignore");
    if std::fs::symlink_metadata(&ignore).is_err() {
        crate::context_files::create_nofollow(&ignore)
            .and_then(|mut file| file.write_all(b"*\n"))
            .map_err(|error| disk(&error, &ignore))?;
    }
    Ok(())
}

/// Removes what `Receive` and `Apply` made; refused once committed. Asked
/// for an arrival the ledger doesn't know, or one already discarded, it
/// answers `Ok`: there is nothing to remove, which is what the app wants.
///
/// # Errors
///
/// `Committed` for an arrival that is live here.
pub(crate) async fn discard(shared: &Arc<Shared>, mv: MoveId) -> Result<(), MoveFailure> {
    if ledger::in_get(shared, mv)?.is_none() {
        return Ok(());
    }
    let _held = lock_arrival(shared, mv)?;
    let row = row_of(shared, mv)?;
    discard_row(shared, &row).await
}

async fn discard_row(shared: &Shared, row: &InRow) -> Result<(), MoveFailure> {
    match row.state {
        InState::Committed => return Err(MoveFailure::Committed),
        InState::Discarded => return Ok(()),
        InState::Receiving | InState::Applying => {}
        // Not committable while the undo runs: a failed one leaves the
        // arrival `applying`, which `recover` and another Discard retry.
        InState::Applied => {
            ledger::in_advance(
                shared,
                row.manifest.mv,
                &[InState::Applied],
                InState::Applying,
            )?;
        }
    }
    if !undo(
        shared,
        row.manifest.workspace,
        &Created::from_json(&row.created),
    )
    .await
    {
        // The backup stays and the row stays retryable.
        return Err(failed("couldn't put a replaced transcript back"));
    }
    ledger::in_advance(
        shared,
        row.manifest.mv,
        &[InState::Receiving, InState::Applying, InState::Applied],
        InState::Discarded,
    )?;
    remove_staging(shared, row.manifest.mv).await;
    Ok(())
}

async fn remove_staging(shared: &Shared, mv: MoveId) {
    let staging = staging_dir(shared, mv);
    let removed = blocking(move || match std::fs::remove_dir_all(&staging) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err((error, staging)),
        _ => Ok(()),
    })
    .await;
    if let Ok(Err((error, staging))) = removed {
        tracing::warn!(%error, path = %staging.display(), "couldn't remove a Move's staging directory");
    }
}

/// The arrivals not committed or discarded.
/// How many open arrivals are bound for `project`: `RemoveProject` counts
/// them with its live Workspaces, so a Commit never lands in a removed one.
///
/// # Errors
///
/// `Failed` when the ledger can't be read.
pub(crate) fn arriving_in(shared: &Shared, project: ProjectId) -> Result<usize, MoveFailure> {
    Ok(ledger::in_open(shared)?
        .iter()
        .filter(|row| Created::from_json(&row.created).project == Some(project))
        .count())
}

pub(crate) fn pending(shared: &Shared) -> Vec<PendingArrival> {
    match ledger::in_open(shared) {
        Ok(rows) => rows
            .into_iter()
            .map(|row| PendingArrival {
                applied: row.state == InState::Applied,
                manifest: row.manifest,
            })
            .collect(),
        Err(failure) => {
            tracing::warn!(%failure, "couldn't list the pending arrivals");
            Vec::new()
        }
    }
}

/// At start: rolls back half-applied arrivals and sweeps old receiving
/// ones. An applied arrival waits for an app, however long it takes.
pub(crate) fn recover(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    shared
        .tasks
        .clone()
        .spawn(async move { recovered(&shared).await });
}

/// Rolls back and finishes what `shared`'s arrivals left, then sweeps staging.
pub(super) async fn recovered(shared: &Arc<Shared>) {
    let rows = ledger::in_open(shared).unwrap_or_default();
    let now = ledger::now();
    for scanned in rows {
        let Ok(_held) = lock_arrival(shared, scanned.manifest.mv) else {
            continue;
        };
        let Ok(row) = row_of(shared, scanned.manifest.mv) else {
            continue;
        };
        let stale = row.state == InState::Receiving && now.saturating_sub(row.at) > RECEIVING_STALE;
        if (row.state == InState::Applying || stale)
            && let Err(failure) = discard_row(shared, &row).await
        {
            tracing::warn!(%failure, mv = %row.manifest.mv, "couldn't roll an arrival back");
        }
    }
    finish_recorded(shared).await;
    sweep_staging(shared).await;
}

/// Does what the recorded arrivals of `shared` still owe.
async fn finish_recorded(shared: &Arc<Shared>) {
    let moves = ledger::in_unfinished(shared)
        .inspect_err(|failure| tracing::warn!(%failure, "couldn't scan committed arrivals"))
        .unwrap_or_default();
    for mv in moves {
        let Ok(_held) = lock_arrival(shared, mv) else {
            continue;
        };
        if let Err(failure) = finish::run(shared, mv).await {
            tracing::warn!(%failure, %mv, "couldn't finish a recorded arrival");
        }
    }
}

/// Removes staging directories no live arrival owns: a committed or
/// discarded one a crash left, or one with no row at all.
async fn sweep_staging(shared: &Shared) {
    let folder = shared.config.places.data_dir.join("moves").join("in");
    let names: Vec<String> = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    for name in names {
        let Ok(mv) = name.parse::<MoveId>() else {
            continue;
        };
        // A store that can't answer keeps everything: nothing is swept on a guess.
        let Ok(row) = ledger::in_get(shared, mv) else {
            continue;
        };
        if row.is_none_or(|row| row.state.is_final()) {
            remove_staging(shared, mv).await;
        }
    }
}
