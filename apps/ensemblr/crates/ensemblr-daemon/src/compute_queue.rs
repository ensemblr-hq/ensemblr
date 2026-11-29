//! The compute queue (phase 11, Builder B; GLOSSARY; Ensemblr 0.2 ADR
//! 0082; phase 12's §4): app-wide slots for heavy commands, granted
//! round-robin across Workspaces; the user's own heavy scripts and Start
//! now take one at once. Jobs live in memory; ending a Session cancels its
//! jobs; logs go to `<worktree>/.context/compute-queue/<job>.log`. Its
//! settings are `config.json`'s `app.computeQueue`, read live.
//!
//! The gate refuses a heavy command outside the queue now that the control
//! layer serves `run_queued` ([`Queue::ops_served`], Q17). Phase 12's
//! `run_queued`, `wait_for_job` and `cancel_job` call this module's
//! [`submit`], [`wait`], [`report`] and [`cancel`], and the guardrails count
//! a tree's unfinished jobs with [`unfinished`]; phase 9's `Admission` seam
//! takes a slot for a heavy run script with [`hold_slot`].
//!
//! The panel follows the queue through `SubscribeQueue`: every job, then
//! all of them again at most once per frame after a change (ADR 0108).

mod detail;
pub(crate) mod history;
mod runner;
mod slots;

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use ensemblr_control::Tree;
use ensemblr_core::queue::JobId;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_harness::{Registration, leftovers};
use ensemblr_protocol::{
    AgentFailure, AgentResponse, AgentUpdate, Failure, JobState, JobView, PastOutcome, PastRun,
    RequestId, Response, Update,
};
use rustix::process::Signal;
use tokio::sync::watch;

pub(crate) use self::detail::detail;
use self::slots::Slotted;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;
use crate::{terminals, workspaces};

/// How many ended jobs the queue keeps, for the panel and `wait`.
const ENDED_KEPT: usize = 50;

/// How long a cancelled job's process group gets after `SIGTERM` before
/// it's killed.
const CANCEL_GRACE: Duration = Duration::from_secs(5);

/// How long the daemon's stop waits for its jobs past [`CANCEL_GRACE`]: the
/// kill and the reap.
const STOP_SLACK: Duration = Duration::from_secs(1);

/// How long a cancel waits for its job to end: the grace, the kill and the
/// reap.
pub(crate) const CANCEL_WAIT: Duration = CANCEL_GRACE.saturating_add(STOP_SLACK);

/// How often the daemon's stop looks whether its jobs are gone.
const STOP_POLL: Duration = Duration::from_millis(25);

/// The queue: its jobs, slots and subscribers.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Every job not yet pruned, oldest first.
    jobs: Vec<Job>,
    /// The Workspace the last slot went to.
    last: Option<WorkspaceId>,
    /// Slots the user's own heavy scripts hold.
    held: usize,
    /// The panels that follow the queue.
    followers: Vec<Follower>,
    /// A flush to the followers is planned.
    planned: bool,
}

struct Job {
    view: JobView,
    /// Where it runs.
    cwd: PathBuf,
    /// Its Workspace's worktree, where its log goes.
    worktree: PathBuf,
    /// The Child worktree's display name, captured while it is live.
    child: Option<String>,
    /// The working directory relative to the root or Child worktree.
    folder: PathBuf,
    /// The process group being sampled, if the command is still running.
    group: Option<Arc<detail::Group>>,
    /// The exclusive history row cutoff for runs with this job's end timestamp.
    history_row: Option<i64>,
    /// The environment the Workspace's terminals get (phase 9), as it was
    /// when the job was queued.
    env: Vec<(OsString, Option<OsString>)>,
    /// What its log loses: the secrets in that environment and the live
    /// tokens (phase 14).
    redactor: Redactor,
    /// Set once it is cancelled; a running one stays `Running`, its slot
    /// taken, until `watch_exit` has seen its process go.
    cancelling: watch::Sender<bool>,
    /// Its final state, published after its history write, for waiters and job details.
    ended: watch::Sender<Option<JobState>>,
    /// The delegation tree whose budget it spends; `None` for the user's.
    tree: Option<Tree>,
    /// When it started and ended, in milliseconds since the Unix epoch.
    started_at: Option<i64>,
    ended_at: Option<i64>,
}

impl fmt::Debug for Job {
    /// Writes the job's queue state to `f` without exposing its environment values.
    ///
    /// # Errors
    ///
    /// Returns a formatter error if the destination cannot be written.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("view", &self.view)
            .field("cwd", &self.cwd)
            .field("worktree", &self.worktree)
            .field("env_entries", &self.env.len())
            .field("redactor", &self.redactor)
            .field("cancelling", &*self.cancelling.borrow())
            .field("ended", &self.ended)
            .field("tree", &self.tree)
            .field("started_at", &self.started_at)
            .field("ended_at", &self.ended_at)
            .finish_non_exhaustive()
    }
}

impl Slotted for Job {
    fn workspace(&self) -> WorkspaceId {
        self.view.workspace
    }

    fn state(&self) -> JobState {
        self.view.state
    }
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    dirty: bool,
}

impl Queue {
    /// Whether the control layer serves `run_queued`, so the gate refuses
    /// a heavy command outside the queue: it does (phase 12).
    #[expect(
        clippy::unused_self,
        reason = "the gate asks the queue it reads the settings of"
    )]
    pub(crate) const fn ops_served(&self) -> bool {
        true
    }
}

/// A heavy command to queue (phase 12's `run_queued`).
#[derive(Debug, Clone)]
pub(crate) struct Submit {
    /// The Workspace it runs in.
    pub(crate) workspace: WorkspaceId,
    /// The Session that queues it; `None` for the user.
    pub(crate) session: Option<SessionId>,
    /// What the panel calls it.
    pub(crate) label: String,
    /// The command line.
    pub(crate) command: String,
    /// Where it runs; the worktree when `None`.
    pub(crate) cwd: Option<PathBuf>,
    /// The Child worktree it runs in, whose variables it gets; `None` for the root.
    pub(crate) worktree: Option<ensemblr_core::WorktreeId>,
    /// The delegation tree whose budget it spends; `None` for the user's.
    pub(crate) tree: Option<Tree>,
}

/// A job as `run_queued`'s report reads it.
#[derive(Debug, Clone)]
pub(crate) struct Report {
    /// The job, its queued place numbered.
    pub(crate) view: JobView,
    /// Its Workspace's worktree, where its log is.
    pub(crate) worktree: PathBuf,
    /// When it started and ended, in milliseconds since the Unix epoch.
    pub(crate) started_at: Option<i64>,
    pub(crate) ended_at: Option<i64>,
}

/// Queues `submit` in `shared` and returns the job as it stands, started at once if a slot is free.
/// A Workspace held for a Move admits no new jobs (ADR 0194).
///
/// # Errors
///
/// Returns `no_live_workspace` for a missing worktree or an invalid working folder,
/// or the failure from the Workspace or Child worktree lookup.
pub(crate) async fn submit(shared: &Arc<Shared>, submit: Submit) -> Result<JobView, Failure> {
    shared.state.refuse_if_held(submit.workspace)?;
    let worktree = workspaces::live_worktree(shared, submit.workspace)?;
    let (run_root, env) =
        terminals::environment_in(shared, submit.workspace, submit.worktree).await?;
    let child = submit
        .worktree
        .map(|id| {
            shared
                .state
                .records()
                .workspaces
                .get(&submit.workspace)
                .and_then(|entry| entry.workspace.children.get(&id))
                .map(|child| child.name.to_string())
                .ok_or(Failure::WorktreeNotFound)
        })
        .transpose()?;
    let cwd = submit.cwd.unwrap_or_else(|| run_root.clone());
    let folder = detail::relative_folder(&run_root, &cwd).ok_or(Failure::NoLiveWorkspace)?;
    let redactor = crate::integrations::secrets::redactor(shared, submit.workspace);
    let id = JobId::from_uuid(uuid::Uuid::now_v7());
    let view = JobView {
        id,
        workspace: submit.workspace,
        session: submit.session,
        label: submit.label,
        command: submit.command,
        state: JobState::Queued { position: 0 },
        queued_at: chrono::Utc::now().timestamp_millis(),
        log: runner::log_path(id),
    };
    let job = Job {
        view,
        cwd,
        worktree,
        child,
        folder,
        group: None,
        history_row: None,
        env,
        redactor,
        cancelling: watch::channel(false).0,
        ended: watch::channel(None).0,
        tree: submit.tree,
        started_at: None,
        ended_at: None,
    };
    enqueue(shared, job)
}

/// Adds `job` to the queue → the job as it stands, started at once if a
/// slot is free.
fn enqueue(shared: &Arc<Shared>, job: Job) -> Result<JobView, Failure> {
    let id = job.view.id;
    // The control call that queued it stops holding its reservation as the
    // job becomes visible, so admission counts it once (ADR 0111). A Move
    // that began while the job's environment resolved holds the Workspace
    // now: checked under the queue's lock, which its busy check reads
    // under (ADR 0194). So is an Archive or a Delete that began meanwhile:
    // it marks the Workspace first, then cancels its jobs under this lock,
    // so a job is either refused here or there (ADR 0154).
    crate::control::spend::queued(shared, || {
        let mut inner = lock(&shared.agent.queue.inner);
        shared.state.refuse_if_held(job.view.workspace)?;
        workspaces::live_worktree(shared, job.view.workspace)?;
        // Jobs cancelled before they started end no process, so no exit
        // prunes them: each new job does.
        prune(&mut inner);
        inner.jobs.push(job);
        Ok::<(), Failure>(())
    })?;
    pump(shared);
    // `pump` tells the panel only when a job started; one that waits for a
    // slot is news too.
    changed(shared);
    views(&lock(&shared.agent.queue.inner))
        .into_iter()
        .find(|view| view.id == id)
        .ok_or(Failure::Internal)
}

/// Waits until `job` ends → how (phase 12's `wait_for_job`).
///
/// # Errors
///
/// `agent` `unknown_job`.
pub(crate) async fn wait(shared: &Shared, job: JobId) -> Result<JobState, Failure> {
    let mut ended = lock(&shared.agent.queue.inner)
        .jobs
        .iter()
        .find(|known| known.view.id == job)
        .map(|known| known.ended.subscribe())
        .ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))?;
    let state = ended
        .wait_for(Option::is_some)
        .await
        .map_err(|_| Failure::Agent(AgentFailure::UnknownJob { job }))?;
    (*state).ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))
}

/// `job` as it stands, its queued place numbered, if the queue knows it.
pub(crate) fn report(shared: &Shared, job: JobId) -> Option<Report> {
    let inner = lock(&shared.agent.queue.inner);
    let view = views(&inner).into_iter().find(|view| view.id == job)?;
    let known = inner.jobs.iter().find(|known| known.view.id == job)?;
    Some(Report {
        view,
        worktree: known.worktree.clone(),
        started_at: known.started_at,
        ended_at: known.ended_at,
    })
}

/// The unfinished jobs `tree` queued, oldest first; only `session`'s when
/// one is named.
pub(crate) fn unfinished_of(
    shared: &Shared,
    tree: &Tree,
    session: Option<SessionId>,
) -> Vec<JobId> {
    lock(&shared.agent.queue.inner)
        .jobs
        .iter()
        .filter(|job| job.tree.as_ref() == Some(tree) && !ended(job))
        .filter(|job| session.is_none() || job.view.session == session)
        .map(|job| job.view.id)
        .collect()
}

/// How many of `tree`'s jobs haven't finished: the guardrail's count.
pub(crate) fn unfinished(shared: &Shared, tree: &Tree) -> usize {
    unfinished_of(shared, tree, None).len()
}

/// A slot one of the user's own heavy scripts holds until it is dropped.
#[derive(Debug)]
pub(crate) struct SlotHeld {
    shared: Weak<Shared>,
}

impl Drop for SlotHeld {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            let mut inner = lock(&shared.agent.queue.inner);
            inner.held = inner.held.saturating_sub(1);
            drop(inner);
            pump(&shared);
        }
    }
}

/// Takes a slot at once, whatever waits, for one of the user's own heavy
/// scripts (phase 9's `Admission`): the user's own work never queues.
pub(crate) fn hold_slot(shared: &Arc<Shared>) -> SlotHeld {
    lock(&shared.agent.queue.inner).held += 1;
    SlotHeld {
        shared: Arc::downgrade(shared),
    }
}

/// `ListJobs` → `Agent(Jobs)`.
pub(crate) fn list(shared: &Shared) -> Response {
    Response::Agent(AgentResponse::Jobs {
        jobs: views(&lock(&shared.agent.queue.inner)),
    })
}

/// `SubscribeQueue` → `Agent(Jobs)`, then `queue_changed` updates.
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let mut inner = lock(&shared.agent.queue.inner);
    inner.followers.push(Follower {
        subscriber,
        dirty: false,
    });
    Response::Agent(AgentResponse::Jobs {
        jobs: views(&inner),
    })
}

/// Ends the queue subscription `subscription` on `connection`. Whether
/// there was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = lock(&shared.agent.queue.inner);
    let mut ended = false;
    inner.followers.retain(|follower| {
        let keep = !follower.subscriber.is(connection, subscription);
        ended |= !keep;
        keep
    });
    ended
}

/// Ends every queue subscription of `connection`.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    lock(&shared.agent.queue.inner)
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Cancels `job` in `shared` and returns `Done`. A job that ended already stays as it ended.
///
/// # Errors
///
/// `agent` `unknown_job`.
pub(crate) fn cancel(shared: &Arc<Shared>, job: JobId) -> Result<Response, Failure> {
    let cancelled = {
        let mut inner = lock(&shared.agent.queue.inner);
        let known = inner
            .jobs
            .iter_mut()
            .find(|known| known.view.id == job)
            .ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))?;
        stop(known)
    };
    if cancelled {
        changed(shared);
    }
    Ok(Response::Done)
}

/// `StartJobNow` → `Done`: a queued job starts whatever the slots say.
///
/// # Errors
///
/// `agent` `unknown_job`.
pub(crate) fn start_now(shared: &Arc<Shared>, job: JobId) -> Result<Response, Failure> {
    let niceness = shared.state.user_config().policy.compute_queue.niceness;
    let started = {
        let mut inner = lock(&shared.agent.queue.inner);
        let at = inner
            .jobs
            .iter()
            .position(|known| known.view.id == job)
            .ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))?;
        launch(shared, &mut inner, at, niceness)
    };
    if started {
        pump(shared);
        changed(shared);
    }
    Ok(Response::Done)
}

/// Cancels jobs in `shared` after their `session` closed.
pub(crate) fn session_ended(shared: &Arc<Shared>, session: SessionId) {
    let mut cancelled = false;
    for job in &mut lock(&shared.agent.queue.inner).jobs {
        if job.view.session == Some(session) {
            cancelled |= stop(job);
        }
    }
    if cancelled {
        pump(shared);
        changed(shared);
    }
}

/// Cancels jobs in `shared` when `workspace` is being archived or deleted.
/// Returns once the running ones are gone and their history is published, or [`CANCEL_WAIT`] is over.
/// A job the queue forgot has ended too.
pub(crate) async fn workspace_closed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let mut cancelled = false;
    let mut running = Vec::new();
    for job in &mut lock(&shared.agent.queue.inner).jobs {
        if job.view.workspace == workspace {
            cancelled |= stop(job);
            if job.ended.borrow().is_none() {
                running.push(job.ended.subscribe());
            }
        }
    }
    if cancelled {
        pump(shared);
        changed(shared);
    }
    let gone = async {
        for mut ended in running {
            let _ended = ended.wait_for(Option::is_some).await.is_ok();
        }
    };
    if tokio::time::timeout(CANCEL_WAIT, gone).await.is_err() {
        tracing::warn!(%workspace, "a cancelled job of a closing Workspace is still running");
    }
}

/// Cancels every job in `shared` at shutdown and waits for running jobs or [`CANCEL_WAIT`].
/// On a current-thread runtime it returns after cancellation because the watchers need that thread.
pub(crate) fn stopping(shared: &Shared) {
    for job in &mut lock(&shared.agent.queue.inner).jobs {
        stop(job);
    }
    if tokio::runtime::Handle::try_current().is_ok_and(|runtime| {
        runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::CurrentThread
    }) {
        return;
    }
    let deadline = Instant::now() + CANCEL_WAIT;
    while Instant::now() < deadline
        && lock(&shared.agent.queue.inner)
            .jobs
            .iter()
            .any(|job| job.ended.borrow().is_none())
    {
        std::thread::sleep(STOP_POLL);
    }
}

/// Cancels `job` and returns whether it changed. A queued one ends at
/// once; a running one is only marked, and `watch_exit` signals its group
/// and ends it once its process is gone, so its slot stays taken till then.
fn stop(job: &mut Job) -> bool {
    match job.view.state {
        JobState::Queued { .. } => {
            finish_unstarted(
                job,
                PastOutcome::Cancelled,
                chrono::Utc::now().timestamp_millis(),
            );
            true
        }
        JobState::Running { .. } => !job.cancelling.send_replace(true),
        _ => false,
    }
}

/// Starts queued jobs in `shared` while slots are free. Each slot is assigned and started under one lock.
fn pump(shared: &Arc<Shared>) {
    let settings = shared.state.user_config().policy.compute_queue;
    let mut started = false;
    loop {
        let mut inner = lock(&shared.agent.queue.inner);
        let free = slots::free(
            &inner.jobs,
            inner.held,
            settings.concurrency,
            settings.enabled,
        );
        let next = (free > 0)
            .then(|| slots::next(&inner.jobs, inner.last))
            .flatten();
        let Some(at) = next else { break };
        if !launch(shared, &mut inner, at, settings.niceness) {
            break;
        }
        started = true;
    }
    if started {
        changed(shared);
    }
}

/// Starts job `at` of the locked queue `inner` using `shared` and `niceness`.
/// Returns whether a queued job was selected. One that can't start ends at once.
/// Its watcher takes the queue lock only after it is spawned.
fn launch(shared: &Arc<Shared>, inner: &mut Inner, at: usize, niceness: u8) -> bool {
    let Some(job) = inner.jobs.get_mut(at) else {
        return false;
    };
    if !slots::is_queued(job.view.state) {
        return false;
    }
    let run = runner::Run {
        job: job.view.id,
        command: &job.view.command,
        cwd: &job.cwd,
        worktree: &job.worktree,
        env: &job.env,
        redactor: &job.redactor,
        niceness,
    };
    let workspace = job.view.workspace;
    match runner::start(&shared.config, &run) {
        Ok(runner::Started { child, copied }) => {
            let now = chrono::Utc::now().timestamp_millis();
            job.started_at = Some(now);
            job.group = child.id().map(|pid| Arc::new(detail::Group::new(pid)));
            job.view.state = JobState::Running { started_at: now };
            let id = job.view.id;
            let cancelling = job.cancelling.subscribe();
            inner.last = Some(workspace);
            watch_exit(shared, id, child, copied, cancelling);
        }
        Err(error) => {
            tracing::warn!(job = %job.view.id, %error, "a queued job couldn't start");
            finish_unstarted(
                job,
                PastOutcome::Exited { code: None },
                chrono::Utc::now().timestamp_millis(),
            );
        }
    }
    true
}

/// Spawns a watcher in `shared` for the running `job`'s `child` and optional log copy `copied`.
/// It frees the slot after exit and the log wait, recording cancellation when `cancelling`
/// turned before exit. Registering the group runs alongside the wait so a slow ledger write
/// cannot delay a cancellation signal.
fn watch_exit(
    shared: &Arc<Shared>,
    job: JobId,
    child: tokio::process::Child,
    copied: Option<tokio::sync::oneshot::Receiver<()>>,
    cancelling: watch::Receiver<bool>,
) {
    let shared = Arc::downgrade(shared);
    tokio::spawn(async move {
        let leader = child.id();
        let ended = async {
            let (code, cancelled) = run_out(child, cancelling).await;
            let ended_at = chrono::Utc::now().timestamp_millis();
            if let Some(shared) = shared.upgrade()
                && let Some(known) = lock(&shared.agent.queue.inner)
                    .jobs
                    .iter_mut()
                    .find(|known| known.view.id == job)
            {
                known.group = None;
            }
            (code, cancelled, ended_at)
        };
        let (registration, (code, cancelled, ended_at)) =
            tokio::join!(register(&shared, leader), ended);
        drop(registration);
        if let Some(copied) = copied {
            drop(tokio::time::timeout(runner::LOG_PATIENCE, copied).await);
        }
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let outcome = if cancelled {
            PastOutcome::Cancelled
        } else {
            PastOutcome::Exited { code }
        };
        finish_running(&shared, job, outcome, ended_at).await;
    });
}

/// Ends a queued job that could not start or was cancelled, with its final state and time.
fn finish_unstarted(job: &mut Job, outcome: PastOutcome, ended_at: i64) {
    finish(job, outcome, ended_at);
    job.ended.send_replace(Some(job.view.state));
}

/// Sets `job`'s final state from `outcome` at `ended_at` and discards its process sampler.
fn finish(job: &mut Job, outcome: PastOutcome, ended_at: i64) {
    job.group = None;
    job.ended_at = Some(ended_at);
    job.view.state = match outcome {
        PastOutcome::Cancelled => JobState::Cancelled,
        PastOutcome::Exited { code } => JobState::Exited { code },
    };
}

/// Releases `job`'s slot in `shared` at `ended_at` and persists its `outcome` before waking waiters.
/// Refreshes subscribers again after the write so other cards can see the new run.
async fn finish_running(shared: &Arc<Shared>, job: JobId, outcome: PastOutcome, ended_at: i64) {
    let run = {
        let mut inner = lock(&shared.agent.queue.inner);
        let Some(known) = inner.jobs.iter_mut().find(|known| {
            known.view.id == job && matches!(known.view.state, JobState::Running { .. })
        }) else {
            return;
        };
        finish(known, outcome, ended_at);
        known.started_at.map(|start| {
            (
                history::key(known),
                PastRun {
                    outcome,
                    duration_ms: ended_at.saturating_sub(start).max(0),
                    ended_at,
                },
            )
        })
    };
    pump(shared);
    changed(shared);
    let row = match run {
        Some((key, run)) => history::persist(shared, job, key, run).await,
        None => None,
    };
    {
        let mut inner = lock(&shared.agent.queue.inner);
        if let Some(known) = inner.jobs.iter_mut().find(|known| known.view.id == job) {
            known.history_row = row;
            known.ended.send_replace(Some(known.view.state));
        }
        prune(&mut inner);
    }
    changed(shared);
}

/// Puts the group `leader` leads on the daemon's ledger, off the async
/// threads, so a daemon that dies leaves it for the next one (ADR 0203).
async fn register(shared: &Weak<Shared>, leader: Option<u32>) -> Option<Registration> {
    let ledger = crate::leftovers::ledger(&shared.upgrade()?);
    let leader = leader?;
    match tokio::task::spawn_blocking(move || ledger.started(leader)).await {
        Ok(registration) => Some(registration),
        Err(error) => {
            tracing::warn!(%error, leader, "couldn't record a job's process group");
            None
        }
    }
}

/// Waits for `child` to exit → its exit code, and whether it was
/// cancelled. Once `cancelling` turns its group gets `SIGTERM`, then
/// `SIGKILL` if anything is left in it after [`CANCEL_GRACE`]. Only this
/// owns the child: before the reap its pid is the group's, and after it
/// the group is signalled only right after a look found a member.
async fn run_out(
    mut child: tokio::process::Child,
    mut cancelling: watch::Receiver<bool>,
) -> (Option<i32>, bool) {
    let code = |status: std::io::Result<std::process::ExitStatus>| {
        status.ok().and_then(|status| status.code())
    };
    let leader = child.id();
    tokio::select! {
        status = child.wait() => return (code(status), false),
        asked = async { cancelling.wait_for(|cancel| *cancel).await.is_ok() } => if !asked {
            // The queue is gone; nobody can cancel it any more.
            return (code(child.wait().await), false);
        },
    }
    if let Some(leader) = leader {
        crate::spawn::signal_group(leader, Signal::TERM);
    }
    let deadline = tokio::time::Instant::now() + CANCEL_GRACE;
    let status = if let Ok(status) = tokio::time::timeout(CANCEL_GRACE, child.wait()).await {
        status
    } else {
        if let Some(leader) = leader {
            crate::spawn::signal_group(leader, Signal::KILL);
        }
        child.wait().await
    };
    // A member that outlives the leader gets the rest of the grace. While
    // it runs the group's id can't be reused, and the kill follows a look
    // that found it.
    let group = leader
        .and_then(|leader| i32::try_from(leader).ok())
        .and_then(rustix::process::Pid::from_raw);
    if let (Some(leader), Some(group)) = (leader, group) {
        let rest = deadline.saturating_duration_since(tokio::time::Instant::now());
        if !leftovers::empties_within(group, rest).await {
            crate::spawn::signal_group(leader, Signal::KILL);
        }
    }
    (code(status), true)
}

/// Whether `job` has ended: exited or cancelled.
const fn ended(job: &Job) -> bool {
    !matches!(
        job.view.state,
        JobState::Queued { .. } | JobState::Running { .. }
    )
}

/// Forgets the oldest jobs in `inner` past [`ENDED_KEPT`] once their completion is published.
fn prune(inner: &mut Inner) {
    let mut extra = inner
        .jobs
        .iter()
        .filter(|job| job.ended.borrow().is_some())
        .count()
        .saturating_sub(ENDED_KEPT);
    inner.jobs.retain(|job| {
        if extra > 0 && job.ended.borrow().is_some() {
            extra -= 1;
            return false;
        }
        true
    });
}

/// Every job as the panel shows it, the queued ones numbered in the order
/// they wait.
fn views(inner: &Inner) -> Vec<JobView> {
    let mut position = 0;
    inner
        .jobs
        .iter()
        .map(|job| {
            let mut view = job.view.clone();
            if slots::is_queued(view.state) {
                position += 1;
                view.state = JobState::Queued { position };
            }
            view
        })
        .collect()
}

/// The queue changed: every follower is told, at most once per frame.
fn changed(shared: &Arc<Shared>) {
    let mut inner = lock(&shared.agent.queue.inner);
    for follower in &mut inner.followers {
        follower.dirty = true;
    }
    if inner.followers.is_empty() || std::mem::replace(&mut inner.planned, true) {
        return;
    }
    drop(inner);
    plan_flush(shared);
}

/// Flushes a frame from now.
fn plan_flush(shared: &Arc<Shared>) {
    let shared = Arc::downgrade(shared);
    tokio::spawn(async move {
        tokio::time::sleep(crate::hub::FRAME).await;
        if let Some(shared) = shared.upgrade() {
            flush(&shared);
        }
    });
}

/// Sends every marked follower the jobs as they are now. A follower whose
/// client is slow keeps its mark and is tried again the next frame, so it
/// hears the last change even if no other follows.
fn flush(shared: &Arc<Shared>) {
    let mut inner = lock(&shared.agent.queue.inner);
    let jobs = views(&inner);
    inner.followers.retain_mut(|follower| {
        if !follower.dirty {
            return true;
        }
        let update = Update::Agent(AgentUpdate::QueueChanged { jobs: jobs.clone() });
        match follower.subscriber.send(update) {
            Delivery::Sent => {
                follower.dirty = false;
                true
            }
            Delivery::Full => true,
            Delivery::Closed => false,
        }
    });
    let behind = inner.followers.iter().any(|follower| follower.dirty);
    inner.planned = behind;
    drop(inner);
    if behind {
        plan_flush(shared);
    }
}

#[cfg(test)]
mod tests;
