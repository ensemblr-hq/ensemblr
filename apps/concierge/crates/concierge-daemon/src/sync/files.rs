//! What syncs as files rather than events: each Task's Scratch and Claude
//! Code transcript (ADR 0074), each Project's Instructions and Memory
//! (ADR 0075), and which of a Task's Folders this Machine has (ADR 0076).
//!
//! - [`turn_ended`] sends up what a turn changed, [`prepare_turn`] brings
//!   down what another Machine did before this one starts a turn, and
//!   [`ingested`] starts fetching the files an event from another Machine
//!   names.
//! - [`round`] runs after each sync round: it merges every Project's
//!   Instructions and Memory, skipping the ones with nothing new.
//! - [`unmapped_folders`] names the Folders of a Task this Machine hasn't
//!   mapped.
//!
//! Each thing's files go to the server of the Account it lives in
//! (ADR 0097); one on This Machine only, or in an Account this Machine
//! isn't signed in to, syncs no files.

mod blobs;
mod disk;
mod error;
mod locate;
mod memory_index;
mod merge;
mod outputs;
mod places;
mod project;
mod publish;
mod scratch;
#[cfg(test)]
mod tests;
mod transcript;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use concierge_core::{MachineId, Project, ProjectId, Task, TaskId};
use concierge_event::{BlobHash, Event, FilesEvent, Recorded};
use concierge_protocol::Failure;
use concierge_store::{Reader, StoreError, Thing};
use tokio::sync::OwnedMutexGuard;

use self::error::FilesError;
use crate::registry::{Shared, internal};
use crate::sync::{self, ServerSession};

pub(super) use blobs::missing;
pub(crate) use disk::is_leftover;
pub(crate) use locate::{Located, Locator};
pub(crate) use outputs::Listing;
#[cfg(test)]
pub(crate) use places::Placed;
pub(crate) use places::{FolderMap, project_places, task_places_now, with_task_places};
pub(crate) use project::conflicts;
pub(crate) use publish::stage;
pub(crate) use transcript::{codex_home, codex_sessions, pi_home};

/// What the sentence says when a turn starts without the Task's files from
/// the Sync server, because it couldn't be used (ADR 0074, 0077).
const NOT_BROUGHT_DOWN: &str = "This Machine couldn't bring some of the Task's files down from the Sync server, so the turn uses what is here.";

/// How long this Machine believes the server's limit on one file before it
/// asks again.
const LIMIT_PATIENCE: Duration = Duration::from_mins(10);

/// What serializes the work on one Task's files or one Project's, and
/// whether more work is waiting for it.
#[derive(Debug, Default)]
struct Guarded {
    /// Held while a pass reads or writes the files.
    lock: Arc<tokio::sync::Mutex<()>>,
    /// Whether a pass started by an event from another Machine is waiting
    /// for the lock, which will read everything the events say.
    queued: AtomicBool,
    /// For a Task: whether a pass started by an event from another Machine
    /// found a turn running here and left the files alone. The end of the
    /// turn brings them down.
    deferred: AtomicBool,
    /// For a Project: whether an event from another Machine named its files
    /// since a pass last looked.
    dirty: AtomicBool,
    /// For a Project: what its files looked like when a pass found nothing
    /// to do.
    quiet: tokio::sync::Mutex<project::Memo>,
}

/// What the server said of its limit on one file.
#[derive(Debug)]
struct Limit {
    /// The most bytes in a file the server takes, or `None` for no limit.
    bytes: Option<u64>,
    asked: Instant,
}

/// What the sync of files keeps while the daemon runs.
#[derive(Debug, Default)]
pub(crate) struct FileSync {
    tasks: Mutex<HashMap<TaskId, Arc<Guarded>>>,
    projects: Mutex<HashMap<ProjectId, Arc<Guarded>>>,
    /// The server's limit, one answer per session token, so Accounts don't
    /// evict each other's. Never held across the network ask.
    limits: Mutex<HashMap<String, Limit>>,
    /// Whether a sweep of every Project's files runs now.
    passing: AtomicBool,
}

/// Held by the one sweep that runs; the flag clears when it ends, however
/// it ends.
struct Sweep<'a>(&'a AtomicBool);

impl Sweep<'_> {
    /// Whether the caller got the right to sweep: false when one runs. The
    /// caller then makes a [`Sweep`] over the flag to clear it at the end.
    fn claim(flag: &AtomicBool) -> bool {
        !flag.swap(true, Ordering::AcqRel)
    }
}

impl Drop for Sweep<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl FileSync {
    fn task(&self, task: TaskId) -> Arc<Guarded> {
        let mut tasks = self.tasks.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(tasks.entry(task).or_default())
    }

    fn project(&self, project: ProjectId) -> Arc<Guarded> {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(projects.entry(project).or_default())
    }

    /// Holds `task`'s files still while it is deleted: a pass in flight
    /// finishes first, and none starts that could make the Scratch again
    /// once it is in the trash.
    pub(crate) async fn lock_task(&self, task: TaskId) -> OwnedMutexGuard<()> {
        Arc::clone(&self.task(task).lock).lock_owned().await
    }

    /// Holds `project`'s files still while it is deleted.
    pub(crate) async fn lock_project(&self, project: ProjectId) -> OwnedMutexGuard<()> {
        Arc::clone(&self.project(project).lock).lock_owned().await
    }

    /// The server's limit on one file, or `None` when it has none or can't
    /// be asked. One answer is kept for a while per session, so a pass
    /// doesn't ask on every round and a slow server stalls only its own.
    async fn file_limit(&self, server: &ServerSession) -> Option<u64> {
        let token = server.token.as_str();
        {
            let limits = self.limits.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(known) = limits.get(token)
                && known.asked.elapsed() < LIMIT_PATIENCE
            {
                return known.bytes;
            }
        }
        let answer = blobs::ask_limit(server).await?;
        let mut limits = self.limits.lock().unwrap_or_else(PoisonError::into_inner);
        limits.retain(|_, known| known.asked.elapsed() < LIMIT_PATIENCE);
        limits.insert(
            token.to_owned(),
            Limit {
                bytes: answer,
                asked: Instant::now(),
            },
        );
        answer
    }
}

/// Sends up what `task`'s turn changed: its Scratch, its transcript, and its
/// Project's Instructions and Memory. Called once a turn has ended and its
/// Outputs are settled. Never fails the turn: a problem is logged and the
/// next turn's end tries again.
///
/// A Scratch pass that events from other Machines wanted while the turn ran
/// is made now, so what they sent comes down.
pub(crate) async fn turn_ended(shared: &Arc<Shared>, task: &Task) {
    let Some(server) = sync::session_for(shared, &Thing::Task(task.id())) else {
        return;
    };
    ended(shared, &server, task).await;
}

/// [`turn_ended`] for the Account's `server`.
async fn ended(shared: &Arc<Shared>, server: &ServerSession, task: &Task) {
    let id = task.id();
    {
        let guarded = shared.files.task(id);
        let _held = guarded.lock.lock().await;
        if let Err(error) = scratch::sync(shared, server, id, false).await {
            tracing::warn!(task = %id, %error, "couldn't send the Task's Scratch to the Sync server");
        }
        // What the others sent comes down only when no turn runs here: the
        // next message may have started one already, straight from the
        // messages held behind this one. The upload above comes first so that
        // the status read here is the one the Task settled on, not the ended
        // turn's. A turn that runs keeps the files deferred, for the end of
        // the next one or for its preparation.
        if !shared.status(id).is_busy()
            && guarded.deferred.swap(false, Ordering::AcqRel)
            && let Err(error) = scratch::sync(shared, server, id, true).await
        {
            guarded.deferred.store(true, Ordering::Release);
            tracing::warn!(task = %id, %error, "couldn't fetch the Task's Scratch from the Sync server");
        }
        if let Err(error) = transcript::upload(shared, server, task).await {
            tracing::warn!(task = %id, %error, "couldn't send the Task's transcript to the Sync server");
        }
    }
    if let Some(project) = task.project() {
        merge_project(shared, project).await;
    }
}

/// Sends up `task`'s Scratch and transcript through the server of the
/// Account it lives in, as the end of a turn does, and says how it went:
/// for a Task that moved there from This Machine only, whose files no
/// server holds yet (ADR 0097). A file the server didn't take for now, the
/// Account being full or locked, fails it, so the move waits and tries
/// again: no turn's end on another Machine would send it. A file the log
/// names by a blob in `stale`, which the server lacks, goes again: one an
/// Account this Task left before held.
pub(crate) async fn send_up(
    shared: &Arc<Shared>,
    task: &Task,
    stale: &HashSet<BlobHash>,
) -> Result<(), String> {
    let Some(server) = sync::session_for(shared, &Thing::Task(task.id())) else {
        return Ok(());
    };
    let guarded = shared.files.task(task.id());
    let _held = guarded.lock.lock().await;
    let left = scratch::sync_counting(shared, &server, task.id(), false, stale)
        .await
        .map_err(|error| error.to_string())?;
    let whole = transcript::upload_resending(shared, &server, task, stale)
        .await
        .map_err(|error| error.to_string())?;
    if left > 0 || !whole {
        return Err(
            "the Account didn't take all of the Task's files yet; trying again later".to_owned(),
        );
    }
    Ok(())
}

/// Sends up `project`'s Instructions and Memory, as [`send_up`] does a
/// Task's files.
pub(crate) async fn send_up_project(shared: &Arc<Shared>, project: &Project) -> Result<(), String> {
    let Some(server) = sync::session_for(shared, &Thing::Project(project.id())) else {
        return Ok(());
    };
    let guarded = shared.files.project(project.id());
    let _held = guarded.lock.lock().await;
    let mut memo = guarded.quiet.lock().await;
    project::pass_remembering(shared, &server, project, &mut memo, true)
        .await
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Brings `task`'s Scratch and transcript down from `server`, as before a
/// turn: for a Task that moved from its Account to This Machine only, whose
/// copy there goes next (ADR 0097). Unlike a turn, a Scratch file this
/// computer couldn't write fails it, so the move waits and tries again.
pub(crate) async fn bring_down(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
) -> Result<(), String> {
    let guarded = shared.files.task(task.id());
    let _held = guarded.lock.lock().await;
    // The move removes the server's copy next, so a file this computer
    // failed to write would be lost; a turn goes on without it instead.
    let left = scratch::sync_counting(shared, server, task.id(), true, &HashSet::new())
        .await
        .map_err(|error| format!("couldn't bring the Task's files down: {error}"))?;
    if left > 0 {
        return Err(format!(
            "couldn't bring {left} of the Task's files down; trying again later"
        ));
    }
    transcript::prepare(shared, server, task)
        .await
        .map_err(|error| {
            format!(
                "couldn't bring the Task's {} session down: {error}",
                task.harness()
            )
        })
}

/// Brings `task`'s Scratch and transcript up to date before a turn starts
/// here: waits for the Scratch's files to come down, fetches what is still
/// missing, and writes the transcript where `claude` will look for it.
///
/// `Ok(Some(sentence))` lets the turn run but has the Task record the
/// sentence first: the server couldn't be used, so the turn uses the files
/// this Machine has (ADR 0074, 0077). An error is a sentence the Task shows
/// as the reason the message wasn't sent, for a failure here that makes the
/// turn unsafe: the history store, or a disk that can't be written.
pub(crate) async fn prepare_turn(
    shared: &Arc<Shared>,
    task: &Task,
) -> Result<Option<String>, String> {
    let Some(server) = sync::session_for(shared, &Thing::Task(task.id())) else {
        return Ok(None);
    };
    let id = task.id();
    let brought = {
        let guarded = shared.files.task(id);
        let _held = guarded.lock.lock().await;
        bring_down_for_turn(shared, &server, task).await
    };
    let notice = match brought {
        Ok(()) => None,
        Err((_, error)) if error.is_server_trouble() => {
            tracing::warn!(task = %id, %error, "couldn't bring the Task's files down before a turn; it runs with what is here");
            Some(NOT_BROUGHT_DOWN.to_owned())
        }
        Err((what, error)) => return Err(format!("Couldn't bring {what} down. ({error})")),
    };
    if let Some(project) = task.project() {
        merge_project(shared, project).await;
    }
    Ok(notice)
}

/// Brings the Scratch, then the transcript, of `task` down. What failed
/// comes with the error.
async fn bring_down_for_turn(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
) -> Result<(), (String, FilesError)> {
    scratch::sync(shared, server, task.id(), true)
        .await
        .map_err(|error| ("the Task's files".to_owned(), error))?;
    transcript::prepare(shared, server, task)
        .await
        .map_err(|error| (format!("the Task's {} session", task.harness()), error))
}

/// Starts fetching the files that events from another Machine name, in the
/// background. Called with every batch the store ingests.
pub(crate) fn ingested(shared: &Arc<Shared>, recorded: &[Recorded]) {
    let mut tasks = HashSet::new();
    let mut projects = HashSet::new();
    // What the store takes in is never one of this Machine's own streams.
    for recorded in recorded {
        if let Event::Files(event) = &recorded.event {
            match event {
                FilesEvent::ScratchStored { task, .. } => {
                    tasks.insert(*task);
                }
                FilesEvent::ProjectFileStored { project, .. } => {
                    projects.insert(*project);
                }
                _ => {}
            }
        }
    }
    for task in tasks {
        queue_scratch(shared, task);
    }
    for project in projects {
        queue_project(shared, project);
    }
}

/// Runs `work` in the background, unless there is no runtime to run it in.
fn spawn(work: impl Future<Output = ()> + Send + 'static) -> bool {
    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => {
            runtime.spawn(work);
            true
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't fetch files in the background");
            false
        }
    }
}

/// Fetches what the log says of `task`'s Scratch, after any pass that is
/// running now. One waiting pass reads every event that came before it
/// starts, so a burst of events queues one. While a turn runs here, the
/// files are the turn's: the pass leaves them, and the turn's end makes it.
fn queue_scratch(shared: &Arc<Shared>, task: TaskId) {
    let guarded = shared.files.task(task);
    if guarded.queued.swap(true, Ordering::AcqRel) {
        return;
    }
    let shared = Arc::clone(shared);
    let waiting = Arc::clone(&guarded);
    if !spawn(async move {
        let Some(server) = sync::session_for(&shared, &Thing::Task(task)) else {
            waiting.queued.store(false, Ordering::Release);
            return;
        };
        let _held = waiting.lock.lock().await;
        waiting.queued.store(false, Ordering::Release);
        catch_up_scratch(&shared, &server, &waiting, task).await;
    }) {
        guarded.queued.store(false, Ordering::Release);
    }
}

/// Brings the files `task`'s Scratch should have down, unless the Task is
/// gone or a turn runs here. Call it with the Task's files locked.
async fn catch_up_scratch(
    shared: &Arc<Shared>,
    server: &ServerSession,
    guarded: &Guarded,
    task: TaskId,
) {
    if shared.is_stopping() {
        return;
    }
    // A Task deleted here has no Scratch to bring files into.
    let known = shared.store.read(move |reader| reader.task(task)).await;
    if !matches!(known, Ok(Some(_))) {
        return;
    }
    if shared.status(task).is_busy() {
        tracing::debug!(%task, "a turn runs here, so the Scratch's files wait for its end");
        guarded.deferred.store(true, Ordering::Release);
        return;
    }
    if let Err(error) = scratch::sync(shared, server, task, true).await {
        tracing::warn!(%task, %error, "couldn't fetch a Task's Scratch from the Sync server");
    }
}

/// Merges `project`'s Instructions and Memory with the log, after any
/// pass that is running now. The flag that says one is waiting stays up
/// until the pass has the lock, so a burst of events queues one pass.
fn queue_project(shared: &Arc<Shared>, project: ProjectId) {
    let guarded = shared.files.project(project);
    guarded.dirty.store(true, Ordering::Release);
    if guarded.queued.swap(true, Ordering::AcqRel) {
        return;
    }
    let shared = Arc::clone(shared);
    let waiting = Arc::clone(&guarded);
    if !spawn(async move {
        let session = sync::session_for(&shared, &Thing::Project(project));
        tracing::debug!(%project, signed_in = session.is_some(), "merging a Project's files after events from another Machine");
        let Some(server) = session else {
            waiting.queued.store(false, Ordering::Release);
            return;
        };
        let _held = waiting.lock.lock().await;
        waiting.queued.store(false, Ordering::Release);
        if shared.is_stopping() {
            return;
        }
        merge_locked(&shared, &server, &waiting, project).await;
    }) {
        guarded.queued.store(false, Ordering::Release);
    }
}

/// Merges the Project `project`'s Instructions and Memory with the log,
/// through the server of the Account it lives in. Never fails: a problem is
/// logged and the next pass tries again.
async fn merge_project(shared: &Arc<Shared>, project: ProjectId) {
    let Some(server) = sync::session_for(shared, &Thing::Project(project)) else {
        return;
    };
    let guarded = shared.files.project(project);
    let _held = guarded.lock.lock().await;
    merge_locked(shared, &server, &guarded, project).await;
}

/// [`merge_project`], with the Project's files locked. The Project is read
/// now, not before the wait for the lock, so one deleted meanwhile isn't
/// given its directory back. A pass is made only when an event named the
/// Project's files, or a file here has a length or modification time that
/// the last pass that had nothing to do didn't see.
async fn merge_locked(
    shared: &Arc<Shared>,
    server: &ServerSession,
    guarded: &Guarded,
    project: ProjectId,
) {
    let read = shared
        .store
        .read(move |reader| reader.project(project))
        .await;
    let project = match read {
        Ok(Some(project)) => project,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%project, %error, "couldn't read a Project to merge its files");
            return;
        }
    };
    let dirty = guarded.dirty.swap(false, Ordering::AcqRel);
    let mut memo = guarded.quiet.lock().await;
    if let Err(error) = project::pass_remembering(shared, server, &project, &mut memo, dirty).await
    {
        guarded.dirty.store(true, Ordering::Release);
        tracing::warn!(project = %project.id(), %error, "couldn't merge a Project's Instructions and Memory");
    }
}

/// Starts, in the background, a sweep that compares every Project's
/// Instructions and Memory with the log and merges, each through its own
/// Account's server. It doesn't wait for the sweep, so a slow server holds
/// up no round; one sweep runs at a time and one due while it runs is
/// skipped.
pub(crate) fn round(shared: &Arc<Shared>) {
    if !Sweep::claim(&shared.files.passing) {
        return;
    }
    let running = Arc::clone(shared);
    if !spawn(async move {
        let _sweep = Sweep(&running.files.passing);
        sweep(&running).await;
    }) {
        shared.files.passing.store(false, Ordering::Release);
    }
}

async fn sweep(shared: &Arc<Shared>) {
    let projects = match shared.store.read(Reader::projects).await {
        Ok(projects) => projects,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Projects to merge their files");
            return;
        }
    };
    for project in &projects {
        if shared.is_stopping() {
            return;
        }
        merge_project(shared, project.id()).await;
    }
}

/// The Folders of `task`, its own and its Project's, as they were attached,
/// that this Machine hasn't mapped to a path of its own. None when the Task
/// can't reach Folders at its Access level, as an unmapped one then changes
/// nothing about the turn.
///
/// # Errors
///
/// A [`Failure`] when the store can't be read.
pub(crate) async fn unmapped_folders(
    shared: &Shared,
    task: &Task,
) -> Result<Vec<PathBuf>, Failure> {
    let machine = shared.store.machine();
    let task = task.clone();
    shared
        .store
        .read(move |reader| unmapped_in(reader, machine, &task))
        .await
        .map_err(|error| internal(&error))
}

/// [`unmapped_folders`] of `task` on `machine`, read through `reader`.
///
/// # Errors
///
/// A [`StoreError`] when the store can't be read.
pub(crate) fn unmapped_in(
    reader: &Reader,
    machine: MachineId,
    task: &Task,
) -> Result<Vec<PathBuf>, StoreError> {
    if !task.access().level().reaches_folders() {
        return Ok(Vec::new());
    }
    Ok(FolderMap::of_task(reader, machine, task)?.unmapped())
}

/// Forgets the hashes this Machine read of `task`'s Scratch, which is gone.
pub(crate) async fn forget_task(shared: &Shared, task: TaskId) {
    let scratch = shared.layout.scratch(task);
    if let Err(error) = shared.store.forget_hashes_under(scratch).await {
        tracing::warn!(%task, %error, "couldn't forget the hashes of a deleted Task's Scratch");
    }
}

/// Forgets the hashes this Machine read of `project`'s directory and its
/// Memory, which are gone.
pub(crate) async fn forget_project(shared: &Shared, project: &Project) {
    let directory = shared.layout.project_directory(project);
    let memory = shared.layout.memory_directory(project.id());
    for gone in [directory, memory] {
        if let Err(error) = shared.store.forget_hashes_under(gone).await {
            tracing::warn!(project = %project.id(), %error, "couldn't forget the hashes of a deleted Project's files");
        }
    }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;

    #[test]
    fn a_second_sweep_is_refused_while_one_runs_and_allowed_after() {
        let flag = AtomicBool::new(false);
        assert!(Sweep::claim(&flag));
        let running = Sweep(&flag);
        assert!(!Sweep::claim(&flag));
        drop(running);
        assert!(Sweep::claim(&flag));
    }
}
