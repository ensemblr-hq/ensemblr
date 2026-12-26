//! Reaps compute jobs and records their final state.

use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::queue::JobId;
use ensemblr_harness::{Registration, leftovers};
use ensemblr_protocol::{JobState, PastOutcome, PastRun};
use rustix::process::Signal;
use tokio::sync::watch;

use super::{CANCEL_GRACE, Finished, Job, Launch, Progress, changed, history, prune, pump, runner};
use crate::shared::Shared;
use crate::state::lock;

/// Spawns a watcher in `shared` for the running `job`'s `child` and optional log copy `copied`.
/// It frees the slot after exit and the log wait, recording cancellation when `cancelling`
/// turned before exit. Registering the group runs alongside the wait so a slow ledger write
/// cannot delay a cancellation signal. A `timeout` that passes first cancels the job the
/// same way and marks it timed out. The job is released before its group is first
/// signalled and, however it went, the moment its process is gone, before the group is
/// registered or the log drained. A group that is on the ledger already comes with its
/// `registration`.
pub(super) fn watch_exit(
    shared: &Arc<Shared>,
    job: JobId,
    child: tokio::process::Child,
    copied: Option<tokio::sync::oneshot::Receiver<()>>,
    cancelling: watch::Receiver<bool>,
    timeout: Option<Duration>,
    registration: Option<Registration>,
) {
    let tasks = shared.tasks.clone();
    let shared = Arc::downgrade(shared);
    tasks.spawn(async move {
        let leader = child.id();
        let ended = async {
            let (code, cancelled, timed_out) = run_out(child, cancelling, timeout, || {
                release(&shared, job);
            })
            .await;
            let ended_at = chrono::Utc::now().timestamp_millis();
            if let Some(shared) = shared.upgrade()
                && let Some(known) = lock(&shared.agent.queue.inner)
                    .jobs
                    .iter_mut()
                    .find(|known| known.view.id == job)
            {
                known.release(&shared);
                known.group = None;
            }
            (code, cancelled, timed_out, ended_at)
        };
        let registered = async {
            match registration {
                Some(registration) => Some(registration),
                None => register(&shared, leader).await,
            }
        };
        let (registration, (code, cancelled, timed_out, ended_at)) =
            tokio::join!(registered, ended);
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
        finish_running(&shared, job, outcome, ended_at, timed_out, None).await;
    });
}

/// Releases the job `job`, if `shared` still lives and nothing has yet. The
/// queue's lock is held through it, so whoever finds it released knows it is
/// done.
fn release(shared: &Weak<Shared>, job: JobId) {
    let Some(shared) = shared.upgrade() else {
        return;
    };
    if let Some(known) = lock(&shared.agent.queue.inner)
        .jobs
        .iter_mut()
        .find(|known| known.view.id == job)
    {
        known.release(&shared);
    }
}

/// Ends a queued job that could not start or was cancelled, with its final state and time.
pub(super) fn finish_unstarted(
    shared: &Shared,
    job: &mut Job,
    outcome: PastOutcome,
    ended_at: i64,
) {
    finish(shared, job, outcome, ended_at);
    job.progress
        .send_replace(Progress::Finished(Finished::of(job, false, None)));
}

/// Sets `job`'s final state from `outcome` at `ended_at`, releases it and discards its launch
/// and process sampler.
fn finish(shared: &Shared, job: &mut Job, outcome: PastOutcome, ended_at: i64) {
    job.release(shared);
    job.launch = Launch::Done;
    job.group = None;
    job.ended_at = Some(ended_at);
    job.view.state = match outcome {
        PastOutcome::Cancelled => JobState::Cancelled,
        PastOutcome::Exited { code } => JobState::Exited { code },
    };
}

/// Releases `job`'s slot in `shared` at `ended_at` and persists its `outcome` before waking waiters,
/// who also learn whether it `timed_out` and, when it never got a process, the `failure`.
/// Refreshes subscribers again after the write so other cards can see the new run.
pub(super) async fn finish_running(
    shared: &Arc<Shared>,
    job: JobId,
    outcome: PastOutcome,
    ended_at: i64,
    timed_out: bool,
    failure: Option<String>,
) {
    let run = {
        let mut inner = lock(&shared.agent.queue.inner);
        let Some(known) = inner.jobs.iter_mut().find(|known| {
            known.view.id == job && matches!(known.view.state, JobState::Running { .. })
        }) else {
            return;
        };
        finish(shared, known, outcome, ended_at);
        known
            .started_at
            .zip(history::key(known))
            .map(|(start, key)| {
                (
                    key,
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
            known
                .progress
                .send_replace(Progress::Finished(Finished::of(known, timed_out, failure)));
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

/// Waits for `child` to exit → its exit code, whether it was cancelled and
/// whether a timeout did. Once `cancelling` turns its group gets `SIGTERM`, then
/// `SIGKILL` if anything is left in it after [`CANCEL_GRACE`]. Only this
/// owns the child: before the reap its pid is the group's, and after it
/// a member outliving the leader gets the rest of the grace. While that
/// member runs the group ID cannot be reused, so the final signal follows
/// a check that found it.
/// If the cancellation sender closes, waits for the child without cancelling it.
/// A `timeout` that passes before the child exits cancels it just the same and
/// is the third answer. `on_stop` runs once the cancellation or the timeout is
/// decided, before the first signal goes.
async fn run_out(
    mut child: tokio::process::Child,
    mut cancelling: watch::Receiver<bool>,
    timeout: Option<Duration>,
    on_stop: impl FnOnce(),
) -> (Option<i32>, bool, bool) {
    let code = |status: std::io::Result<std::process::ExitStatus>| {
        status.ok().and_then(|status| status.code())
    };
    let leader = child.id();
    let expired = async {
        match timeout {
            Some(timeout) => tokio::time::sleep(timeout).await,
            None => std::future::pending().await,
        }
    };
    let timed_out = tokio::select! {
        status = child.wait() => return (code(status), false, false),
        asked = async { cancelling.wait_for(|cancel| *cancel).await.is_ok() } => {
            if !asked {
                return (code(child.wait().await), false, false);
            }
            false
        }
        () = expired => true,
    };
    on_stop();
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
    let group = leader
        .and_then(|leader| i32::try_from(leader).ok())
        .and_then(rustix::process::Pid::from_raw);
    if let (Some(leader), Some(group)) = (leader, group) {
        let rest = deadline.saturating_duration_since(tokio::time::Instant::now());
        if !leftovers::empties_within(group, rest).await {
            crate::spawn::signal_group(leader, Signal::KILL);
        }
    }
    (code(status), true, timed_out)
}

/// Whether `job` has ended: exited or cancelled.
pub(super) const fn ended(job: &Job) -> bool {
    !matches!(
        job.view.state,
        JobState::Queued { .. } | JobState::Running { .. }
    )
}
