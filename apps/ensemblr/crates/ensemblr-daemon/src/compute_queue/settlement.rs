//! Reaps compute jobs and records their final state.

use std::sync::{Arc, Weak};

use ensemblr_core::queue::JobId;
use ensemblr_harness::{Registration, leftovers};
use ensemblr_protocol::{JobState, PastOutcome, PastRun};
use rustix::process::Signal;
use tokio::sync::watch;

use super::{CANCEL_GRACE, Job, changed, history, prune, pump, runner};
use crate::shared::Shared;
use crate::state::lock;

/// Spawns a watcher in `shared` for the running `job`'s `child` and optional log copy `copied`.
/// It frees the slot after exit and the log wait, recording cancellation when `cancelling`
/// turned before exit. Registering the group runs alongside the wait so a slow ledger write
/// cannot delay a cancellation signal.
pub(super) fn watch_exit(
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
pub(super) fn finish_unstarted(job: &mut Job, outcome: PastOutcome, ended_at: i64) {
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
pub(super) async fn finish_running(
    shared: &Arc<Shared>,
    job: JobId,
    outcome: PastOutcome,
    ended_at: i64,
) {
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
/// If the cancellation sender closes, waits for the child without cancelling it.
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
pub(super) const fn ended(job: &Job) -> bool {
    !matches!(
        job.view.state,
        JobState::Queued { .. } | JobState::Running { .. }
    )
}
