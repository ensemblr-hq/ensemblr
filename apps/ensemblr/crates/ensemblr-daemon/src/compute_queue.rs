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

mod runner;
mod slots;

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

use ensemblr_control::Tree;
use ensemblr_core::queue::JobId;
use ensemblr_core::terminal::Redactor;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{
    AgentFailure, AgentResponse, AgentUpdate, Failure, JobState, JobView, RequestId, Response,
    Update,
};
use tokio::sync::watch;

use self::slots::Slotted;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;
use crate::state::lock;
use crate::{terminals, workspaces};

/// How many ended jobs the queue keeps, for the panel and `wait`.
const ENDED_KEPT: usize = 50;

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
    /// The environment the Workspace's terminals get (phase 9), as it was
    /// when the job was queued.
    env: Vec<(OsString, Option<OsString>)>,
    /// What its log loses: the secrets in that environment and the live
    /// tokens (phase 14).
    redactor: Redactor,
    /// The process group it leads while it runs.
    leader: Option<u32>,
    /// Its state once it ended, for `wait`.
    ended: watch::Sender<Option<JobState>>,
    /// The delegation tree whose budget it spends; `None` for the user's.
    tree: Option<Tree>,
    /// When it started and ended, in milliseconds since the Unix epoch.
    started_at: Option<i64>,
    ended_at: Option<i64>,
}

impl fmt::Debug for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("view", &self.view)
            .field("cwd", &self.cwd)
            .field("worktree", &self.worktree)
            .field("env_entries", &self.env.len())
            .field("redactor", &self.redactor)
            .field("leader", &self.leader)
            .field("ended", &self.ended)
            .field("tree", &self.tree)
            .field("started_at", &self.started_at)
            .field("ended_at", &self.ended_at)
            .finish()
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

/// Queues `submit` → the job as it stands, started at once if a slot is
/// free.
///
/// # Errors
///
/// `no_live_workspace` and the Workspace's lookups.
pub(crate) async fn submit(shared: &Arc<Shared>, submit: Submit) -> Result<JobView, Failure> {
    // A Workspace held for a Move queues no job (ADR 0194); the queue drains
    // only jobs admitted before it, and a Move waits for those.
    shared.state.refuse_if_held(submit.workspace)?;
    let worktree = workspaces::live_worktree(shared, submit.workspace)?;
    let (_, env) = terminals::environment(shared, submit.workspace)
        .await
        .ok_or(Failure::UnknownWorkspace {
            workspace: submit.workspace,
        })?;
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
        cwd: submit.cwd.unwrap_or_else(|| worktree.clone()),
        worktree,
        env,
        redactor,
        leader: None,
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
    lock(&shared.agent.queue.inner).jobs.push(job);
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

/// `CancelJob` → `Done`. A job that ended already stays as it ended.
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
    let at = lock(&shared.agent.queue.inner)
        .jobs
        .iter()
        .position(|known| known.view.id == job)
        .ok_or(Failure::Agent(AgentFailure::UnknownJob { job }))?;
    if launch(shared, at) {
        pump(shared);
        changed(shared);
    }
    Ok(Response::Done)
}

/// `session` closed: its jobs are cancelled.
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

/// `workspace` is being archived or deleted: its jobs are cancelled, so no
/// build writes into a worktree that is going.
pub(crate) fn workspace_closed(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let mut cancelled = false;
    for job in &mut lock(&shared.agent.queue.inner).jobs {
        if job.view.workspace == workspace {
            cancelled |= stop(job);
        }
    }
    if cancelled {
        pump(shared);
        changed(shared);
    }
}

/// The daemon stops: every job's process group is signalled.
pub(crate) fn stopping(shared: &Shared) {
    for job in &mut lock(&shared.agent.queue.inner).jobs {
        stop(job);
    }
}

/// Cancels `job` if it hasn't ended: a running one's process group is
/// signalled. Whether it was.
fn stop(job: &mut Job) -> bool {
    if !matches!(
        job.view.state,
        JobState::Queued { .. } | JobState::Running { .. }
    ) {
        return false;
    }
    if let Some(leader) = job.leader.take() {
        crate::spawn::kill_group(leader);
    }
    job.ended_at = Some(chrono::Utc::now().timestamp_millis());
    job.view.state = JobState::Cancelled;
    job.ended.send_replace(Some(JobState::Cancelled));
    true
}

/// Starts queued jobs while slots are free.
fn pump(shared: &Arc<Shared>) {
    let settings = shared.state.user_config().policy.compute_queue;
    let mut started = false;
    loop {
        let next = {
            let inner = lock(&shared.agent.queue.inner);
            let free = slots::free(
                &inner.jobs,
                inner.held,
                settings.concurrency,
                settings.enabled,
            );
            (free > 0)
                .then(|| slots::next(&inner.jobs, inner.last))
                .flatten()
        };
        let Some(at) = next else { break };
        if !launch(shared, at) {
            break;
        }
        started = true;
    }
    if started {
        changed(shared);
    }
}

/// Starts the queued job at `at`. Whether it was one to start; one that
/// can't start ends at once.
fn launch(shared: &Arc<Shared>, at: usize) -> bool {
    let niceness = shared.state.user_config().policy.compute_queue.niceness;
    let mut inner = lock(&shared.agent.queue.inner);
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
            job.leader = child.id();
            job.started_at = Some(now);
            job.view.state = JobState::Running { started_at: now };
            let id = job.view.id;
            inner.last = Some(workspace);
            drop(inner);
            watch_exit(shared, id, child, copied);
        }
        Err(error) => {
            tracing::warn!(job = %job.view.id, %error, "a queued job couldn't start");
            job.ended_at = Some(chrono::Utc::now().timestamp_millis());
            job.view.state = JobState::Exited { code: None };
            job.ended.send_replace(Some(job.view.state));
        }
    }
    true
}

/// Waits for `child`, the running `job`, to exit, and for its log to be
/// written (`copied`, a moment at most): its slot frees.
fn watch_exit(
    shared: &Arc<Shared>,
    job: JobId,
    mut child: tokio::process::Child,
    copied: Option<tokio::sync::oneshot::Receiver<()>>,
) {
    let shared = Arc::downgrade(shared);
    tokio::spawn(async move {
        let code = child.wait().await.ok().and_then(|status| status.code());
        if let Some(copied) = copied {
            drop(tokio::time::timeout(runner::LOG_PATIENCE, copied).await);
        }
        let Some(shared) = shared.upgrade() else {
            return;
        };
        {
            let mut inner = lock(&shared.agent.queue.inner);
            if let Some(known) = inner.jobs.iter_mut().find(|known| known.view.id == job)
                && matches!(known.view.state, JobState::Running { .. })
            {
                known.leader = None;
                known.ended_at = Some(chrono::Utc::now().timestamp_millis());
                known.view.state = JobState::Exited { code };
                known.ended.send_replace(Some(known.view.state));
            }
            prune(&mut inner);
        }
        pump(&shared);
        changed(&shared);
    });
}

/// Whether `job` has ended: exited or cancelled.
const fn ended(job: &Job) -> bool {
    !matches!(
        job.view.state,
        JobState::Queued { .. } | JobState::Running { .. }
    )
}

/// Forgets the oldest ended jobs past [`ENDED_KEPT`].
fn prune(inner: &mut Inner) {
    let mut extra = inner
        .jobs
        .iter()
        .filter(|job| ended(job))
        .count()
        .saturating_sub(ENDED_KEPT);
    inner.jobs.retain(|job| {
        if extra > 0 && ended(job) {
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
