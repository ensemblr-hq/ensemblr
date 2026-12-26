//! Gives a job its slot and its process (ADR 0268). A ready environment spawns
//! at once. A deferred one is prepared first, off the queue's lock, while the
//! job holds its slot; a cancel drops the preparation.

use std::ffi::OsString;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::AutomationRunId;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::terminal::Redactor;
use ensemblr_harness::Registration;
use ensemblr_protocol::{Failure, JobState, JobView, PastOutcome};
use rustix::process::Signal;
use tokio::process::Child;
use tokio::sync::{OwnedMutexGuard, watch};

use super::settlement::{finish_running, finish_unstarted, watch_exit};
use super::{Finished, Inner, Job, detail, enqueue, runner};
use crate::shared::Shared;
use crate::state::lock;

/// Work polled only once the queue grants a slot; dropping it cancels it.
pub(crate) type Preparation =
    Pin<Box<dyn Future<Output = Result<Prepared, Unstarted>> + Send + 'static>>;

/// Takes away what a job was given; the queue runs it once.
pub(super) type Release = Box<dyn FnOnce(&Shared) + Send>;

/// What a deferred job's process gets.
pub(crate) struct Prepared {
    /// Its environment over the daemon's.
    pub(crate) env: Vec<(OsString, Option<OsString>)>,
    /// What its log loses.
    pub(crate) redactor: Redactor,
    /// Held until the process has its watcher, so whoever takes one of these
    /// locks finds either no process or a watched one.
    pub(crate) held: Vec<OwnedMutexGuard<()>>,
}

/// Why a deferred job never got a process.
pub(crate) enum Unstarted {
    /// It was stopped, or no longer may run.
    Cancelled(String),
    /// It couldn't be started.
    Failed(String),
}

impl Unstarted {
    /// The end of a job cancelled before its process existed.
    pub(crate) fn before_start() -> Self {
        Self::Cancelled("cancelled before it started".to_owned())
    }
}

/// An automation's run, whose environment is prepared once it has a slot. It
/// runs in its own directory with the shell run scripts use, and its command
/// starts only once its process group is recorded for the run.
pub(crate) struct Deferred {
    /// The run its process group is recorded for.
    pub(crate) run: AutomationRunId,
    /// Who it is for.
    pub(crate) owner: JobOwner,
    /// What the panel calls it.
    pub(crate) label: String,
    /// The command line.
    pub(crate) command: String,
    /// Where it runs.
    pub(crate) directory: PathBuf,
    /// The absolute path of its log, made or truncated as it starts.
    pub(crate) log: PathBuf,
    /// How long it may run before it is cancelled as timed out.
    pub(crate) timeout: Duration,
    /// Run before its process is first signalled, or when the job ends,
    /// whichever comes first. It must not enter the queue.
    pub(crate) release: Release,
}

/// How far a job's process has come.
pub(super) enum Launch {
    /// Queued, with the environment it will get and what its log loses.
    Ready(Vec<(OsString, Option<OsString>)>, Redactor),
    /// Queued, with the work that prepares its environment.
    Deferred {
        run: AutomationRunId,
        prepare: Preparation,
        log: PathBuf,
        timeout: Duration,
    },
    /// Holds a slot and has no process yet.
    Preparing,
    /// Has had a process.
    Spawned,
    /// Ended.
    Done,
}

impl fmt::Debug for Launch {
    /// Writes the variant to `f`, counting environment entries instead of
    /// showing them.
    ///
    /// # Errors
    ///
    /// Returns a formatter error if the destination cannot be written.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ready(env, redactor) => f
                .debug_struct("Ready")
                .field("env_entries", &env.len())
                .field("redactor", redactor)
                .finish(),
            Self::Deferred { log, timeout, .. } => f
                .debug_struct("Deferred")
                .field("log", log)
                .field("timeout", timeout)
                .finish_non_exhaustive(),
            Self::Preparing => f.write_str("Preparing"),
            Self::Spawned => f.write_str("Spawned"),
            Self::Done => f.write_str("Done"),
        }
    }
}

/// Where a job stands, for whoever waits on it.
#[derive(Debug, Clone)]
pub(crate) enum Progress {
    /// Waiting for a slot.
    Queued,
    /// Holds a slot since this time, in milliseconds since the Unix epoch.
    Running(i64),
    /// Ended, its history written.
    Finished(Finished),
}

impl Progress {
    /// Whether the job's end is published.
    pub(crate) const fn is_finished(&self) -> bool {
        matches!(self, Self::Finished(_))
    }
}

/// Queues `job` on `shared`'s queue. `make` builds its preparation around the
/// receiver that turns when the job is cancelled.
///
/// # Returns
///
/// The job as it stands, started at once if a slot is free, and its progress,
/// subscribed before the queue saw it.
///
/// # Errors
///
/// `update_in_progress` while an update installs, or what the delegation's
/// spending refuses.
pub(crate) fn defer(
    shared: &Arc<Shared>,
    job: Deferred,
    make: impl FnOnce(watch::Receiver<bool>) -> Preparation,
) -> Result<(JobView, watch::Receiver<Progress>), Failure> {
    let view = JobView {
        id: JobId::from_uuid(uuid::Uuid::now_v7()),
        owner: job.owner,
        session: None,
        label: job.label,
        command: job.command,
        state: JobState::Queued { position: 0 },
        queued_at: chrono::Utc::now().timestamp_millis(),
        log: job.log.to_string_lossy().into_owned(),
    };
    let mut queued = Job::queued(view, job.directory.clone(), job.directory, Launch::Done);
    queued.launch = Launch::Deferred {
        run: job.run,
        prepare: make(queued.cancelling.subscribe()),
        log: job.log,
        timeout: job.timeout,
    };
    queued.release = Some(job.release);
    let progress = queued.progress.subscribe();
    enqueue(shared, queued).map(|view| (view, progress))
}

/// Starts job `at` under update admission, or returns `None` while installing.
pub(super) fn launch(
    shared: &Arc<Shared>,
    inner: &mut Inner,
    at: usize,
    niceness: u8,
) -> Option<bool> {
    let _admitted = shared.updates.admit()?;
    Some(launch_admitted(shared, inner, at, niceness))
}

/// Starts job `at` of the locked queue `inner` using `shared` and `niceness`.
/// Returns whether a queued job was selected. A ready one that can't start ends
/// at once; a deferred one takes its slot and prepares on a task of its own.
/// A watcher takes the queue lock only after this releases it.
fn launch_admitted(shared: &Arc<Shared>, inner: &mut Inner, at: usize, niceness: u8) -> bool {
    let Some(job) = inner.jobs.get_mut(at) else {
        return false;
    };
    let (id, lane) = (job.view.id, job.view.owner.lane());
    let now = chrono::Utc::now().timestamp_millis();
    match std::mem::replace(&mut job.launch, Launch::Done) {
        Launch::Ready(env, redactor) => {
            let run = runner::Run {
                job: id,
                command: &job.view.command,
                cwd: &job.cwd,
                worktree: &job.worktree,
                env: &env,
                redactor: &redactor,
                niceness,
                log: None,
                shell: None,
                waits: false,
            };
            match runner::start(&shared.config, &run) {
                Ok(runner::Started { child, copied }) => {
                    inner.last = Some(lane);
                    take_slot(job, now);
                    install(job, &child);
                    let cancelling = job.cancelling.subscribe();
                    watch_exit(shared, id, child, copied, cancelling, None, None);
                }
                Err(error) => {
                    tracing::warn!(job = %id, %error, "a queued job couldn't start");
                    finish_unstarted(shared, job, PastOutcome::Exited { code: None }, now);
                }
            }
        }
        Launch::Deferred {
            run,
            prepare,
            log,
            timeout,
        } => {
            job.launch = Launch::Preparing;
            inner.last = Some(lane);
            take_slot(job, now);
            let spec = Spec {
                job: id,
                run,
                command: job.view.command.clone(),
                directory: job.cwd.clone(),
                log,
                timeout,
                niceness,
            };
            let cancelling = job.cancelling.subscribe();
            let shared = Arc::clone(shared);
            shared.tasks.clone().spawn(async move {
                if let Err(unstarted) = start_prepared(&shared, &spec, prepare, cancelling).await {
                    end_unstarted(&shared, spec.job, unstarted).await;
                }
            });
        }
        other => {
            job.launch = other;
            return false;
        }
    }
    true
}

/// Marks `job` running since `now` and tells whoever waits on it.
fn take_slot(job: &mut Job, now: i64) {
    job.started_at = Some(now);
    job.view.state = JobState::Running { started_at: now };
    job.progress.send_replace(Progress::Running(now));
}

/// Records on `job` the process group `child` leads.
fn install(job: &mut Job, child: &Child) {
    job.group = child.id().map(|pid| Arc::new(detail::Group::new(pid)));
    job.launch = Launch::Spawned;
}

/// What a deferred job spawns with, copied out of the queue.
struct Spec {
    job: JobId,
    run: AutomationRunId,
    command: String,
    directory: PathBuf,
    log: PathBuf,
    timeout: Duration,
    niceness: u8,
}

/// Prepares the job `spec` of `shared`, starts its process, lets it run its
/// command once its group is recorded and hands it to the watcher, all before
/// what the preparation holds is let go.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `spec` - what to spawn.
/// * `prepare` - the work that yields the environment.
/// * `cancelling` - turns when the job is cancelled.
///
/// # Errors
///
/// How the job ends without a process: cancelled, refused by the preparation or
/// by an installing update, or failed to start or to be recorded.
async fn start_prepared(
    shared: &Arc<Shared>,
    spec: &Spec,
    prepare: Preparation,
    mut cancelling: watch::Receiver<bool>,
) -> Result<(), Unstarted> {
    let Prepared {
        env,
        redactor,
        held,
    } = tokio::select! {
        () = cancelled(&mut cancelling) => return Err(Unstarted::before_start()),
        prepared = prepare => prepared?,
    };
    let run = runner::Run {
        job: spec.job,
        command: &spec.command,
        cwd: &spec.directory,
        worktree: &spec.directory,
        env: &env,
        redactor: &redactor,
        niceness: spec.niceness,
        log: Some(&spec.log),
        shell: Some(shared.terminals.script_shell()),
        waits: true,
    };
    let runner::Started { mut child, copied } = spawn_unless_cancelled(shared, &cancelling, &run)?;
    if let Some(job) = lock(&shared.agent.queue.inner)
        .jobs
        .iter_mut()
        .find(|known| known.view.id == spec.job)
    {
        install(job, &child);
    }
    let Some(registration) = let_go(shared, spec.run, &mut child).await else {
        return Err(Unstarted::Failed(
            "its process couldn't be recorded, so its command never ran".to_owned(),
        ));
    };
    #[cfg(test)]
    shared.automations.launch_point().await;
    watch_exit(
        shared,
        spec.job,
        child,
        copied,
        cancelling,
        Some(spec.timeout),
        Some(registration),
    );
    drop(held);
    Ok(())
}

/// Records the group `child` leads for `run` and lets it run its command. One
/// that can't be recorded is ended instead, its command never started.
///
/// # Returns
///
/// The record, or `None` when the process was ended.
async fn let_go(
    shared: &Arc<Shared>,
    run: AutomationRunId,
    child: &mut Child,
) -> Option<Registration> {
    let input = child.stdin.take();
    let leader = child.id();
    let recording = Arc::clone(shared);
    let registration =
        tokio::task::spawn_blocking(move || crate::leftovers::record_run(&recording, leader?, run))
            .await
            .ok()
            .flatten();
    if let (Some(registration), Some(input)) = (registration, input) {
        match runner::let_go(input).await {
            Ok(()) => return Some(registration),
            Err(error) => {
                tracing::warn!(%run, %error, "an automation's process went before it ran");
            }
        }
    }
    if let Some(leader) = leader {
        crate::spawn::signal_group(leader, Signal::KILL);
    }
    if let Err(error) = child.wait().await {
        tracing::warn!(%run, %error, "couldn't reap an automation's process that never ran");
    }
    None
}

/// Resolves once the job is cancelled, or the queue no longer holds it.
async fn cancelled(cancelling: &mut watch::Receiver<bool>) {
    drop(cancelling.wait_for(|cancelled| *cancelled).await);
}

/// Spawns `run` unless the job was cancelled or an update is installing. The
/// read of `cancelling` is held through the spawn, so a stop lands either
/// before it, and nothing starts, or once the process exists.
///
/// # Errors
///
/// How the job ends without a process.
fn spawn_unless_cancelled(
    shared: &Shared,
    cancelling: &watch::Receiver<bool>,
    run: &runner::Run<'_>,
) -> Result<runner::Started, Unstarted> {
    let stopped = cancelling.borrow();
    if *stopped {
        return Err(Unstarted::before_start());
    }
    let _admitted = shared
        .updates
        .admit()
        .ok_or_else(|| Unstarted::Cancelled("an update is installing".to_owned()))?;
    runner::start(&shared.config, run)
        .map_err(|error| Unstarted::Failed(format!("couldn't start: {error}")))
}

/// Ends the job `job` of `shared`, which never got a process, as `unstarted`
/// says.
async fn end_unstarted(shared: &Arc<Shared>, job: JobId, unstarted: Unstarted) {
    let (outcome, reason) = match unstarted {
        Unstarted::Cancelled(reason) => (PastOutcome::Cancelled, reason),
        Unstarted::Failed(reason) => {
            tracing::warn!(%job, %reason, "a queued job couldn't start");
            (PastOutcome::Exited { code: None }, reason)
        }
    };
    finish_running(
        shared,
        job,
        outcome,
        chrono::Utc::now().timestamp_millis(),
        false,
        Some(reason),
    )
    .await;
}
