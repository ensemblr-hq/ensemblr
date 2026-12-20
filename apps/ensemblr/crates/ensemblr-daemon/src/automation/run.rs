//! One run's life (ADR 0250): the checks made under the Project's gate, the
//! record, the job on the compute queue, and the record of how it ended.
//!
//! A run is "fired" when it is recorded, queued: the last-fired time moves in
//! the same transaction as the record, as ADR 0021 does for a schedule's
//! firing, so a run that waits for a slot isn't started a second time by the
//! next tick.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::interval::{Cause, Decision, decide};
use ensemblr_core::queue::JobId;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{AutomationRunView, JobState, RunOutcome};

use super::checkout::{self, CheckoutError};
use super::store::{self, Ended};
use super::{Cached, places, view};
use crate::compute_queue::{
    AutomationEnd, AutomationSubmit, report, submit_automation, wait_automation,
};
use crate::shared::Shared;

/// How often a waiting run looks at whether its job holds a slot yet.
const RUNNING_POLL: Duration = Duration::from_millis(100);

/// What starts a run, and what it may assume.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Mode {
    /// The interval says it is due: `since` is when it last fired or was
    /// enabled. The fetch may find the declaration changed, so the engine
    /// decides again once it has fetched.
    Interval {
        /// When it last fired, or was enabled if it never has.
        since: i64,
        /// Why it fires.
        cause: Cause,
    },
    /// The user pressed Run now.
    RunNow,
}

impl Mode {
    /// Why the run fires.
    const fn cause(self) -> Cause {
        match self {
            Self::Interval { cause, .. } => cause,
            Self::RunNow => Cause::RunNow,
        }
    }
}

/// Why no run was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// One of the Project's runs is queued or running.
    Busy {
        /// The automation whose run holds the Project.
        running: AutomationName,
    },
    /// The checkout doesn't declare it (any longer).
    Unknown,
    /// The user hasn't turned it on, or turned it off meanwhile.
    Off,
    /// The declared command is no longer the one the user approved.
    Changed,
    /// A fetch moved `every`, and it is no longer due.
    NotDue,
    /// The fetch failed. An interval firing records it as a failed run; Run
    /// now only reports it.
    Fetch(String),
    /// The store couldn't be read or written; the daemon's log says why.
    Store,
    /// The compute queue refused the job.
    Queue(String),
}

/// Starts a run of `automation` of `project` if everything allows it:
/// the Project is idle, the user has it on, the checkout is fetched, the
/// command is the one they approved and, for an interval firing, it is still
/// due after the fetch.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to run.
/// * `mode` - what starts it.
/// * `now` - the time, in milliseconds since the Unix epoch.
///
/// # Errors
///
/// [`Refused`] naming why nothing was started.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
) -> Result<AutomationRunView, Refused> {
    let gate = shared.automations.gate(project);
    let _held = gate.lock().await;
    let enabled = {
        let store = shared.state.store();
        if let Some((running, _)) = store::active(&store, project).map_err(logged)? {
            return Err(Refused::Busy { running });
        }
        store::enabled(&store, project)
            .map_err(logged)?
            .remove(&automation)
            .ok_or(Refused::Off)?
    };
    if let Err(error) = fetch(shared, project).await {
        return Err(fetch_failed(shared, project, automation, mode, now, &error));
    }
    let declared = shared
        .automations
        .cached(shared, project)
        .declared
        .and_then(|declared| declared.get(&automation).cloned())
        .ok_or(Refused::Unknown)?;
    if declared.fingerprint() != enabled.fingerprint {
        return Err(Refused::Changed);
    }
    if let Mode::Interval { since, .. } = mode
        && !matches!(
            decide(declared.every, since, now, false),
            Decision::Due { .. }
        )
    {
        return Err(Refused::NotDue);
    }
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation,
        cause: mode.cause(),
        outcome: RunOutcome::Queued,
        queued_at: now,
        started_at: None,
        ended_at: None,
        exit_code: None,
        reason: None,
    };
    record(shared, project, &run, now)?;
    let submit = AutomationSubmit {
        project,
        automation,
        run: run.id,
        command: declared.command,
        checkout: places::checkout_dir(&shared.config.places, project),
        timeout: declared.timeout,
        log: places::run_log(&shared.config.places, project, run.id),
    };
    if let Some(runs) = submit.log.parent()
        && let Err(error) = std::fs::create_dir_all(runs)
    {
        tracing::warn!(%project, %error, "couldn't make the runs folder");
    }
    match submit_automation(shared, submit).await {
        Ok(job) => {
            if let JobState::Running { started_at } = job.state
                && let Err(error) = store::mark_running(&mut shared.state.store(), run.id, started_at)
            {
                tracing::warn!(%project, %error, "couldn't mark an automation run as running");
            }
            watch(shared, project, run.id, job.id);
            view::push(shared, project);
            Ok(run)
        }
        Err(failure) => {
            let reason = format!("couldn't queue the run: {failure:?}");
            end(shared, project, run.id, &failed_to_queue(now, &reason));
            Err(Refused::Queue(reason))
        }
    }
}

/// Fetches `project`'s checkout and caches what it declares, or the error.
///
/// # Errors
///
/// The [`CheckoutError`] of the fetch.
async fn fetch(shared: &Shared, project: ProjectId) -> Result<(), CheckoutError> {
    match checkout::refresh(shared, project).await {
        Ok(_) => {
            shared.automations.put_cached(
                project,
                Cached {
                    declared: checkout::declared(shared, project).map(Arc::new),
                    fetch_error: None,
                },
            );
            Ok(())
        }
        Err(error) => {
            shared
                .automations
                .put_fetch_error(shared, project, Some(error.0.clone()));
            Err(error)
        }
    }
}

/// The outcome of a failed fetch: an interval firing records a
/// `fetch_failed` run that counts as fired and runs nothing; Run now only
/// reports the error.
fn fetch_failed(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
    error: &CheckoutError,
) -> Refused {
    if matches!(mode, Mode::RunNow) {
        view::push(shared, project);
        return Refused::Fetch(error.0.clone());
    }
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation,
        cause: mode.cause(),
        outcome: RunOutcome::FetchFailed,
        queued_at: now,
        started_at: None,
        ended_at: Some(now),
        exit_code: None,
        reason: Some(error.0.clone()),
    };
    if let Err(refused) = record(shared, project, &run, now) {
        return refused;
    }
    view::push(shared, project);
    Refused::Fetch(error.0.clone())
}

/// Records `run` and moves its automation's last-fired time to `now`, in one
/// transaction, and removes the log files the retention dropped.
pub(super) fn record(
    shared: &Shared,
    project: ProjectId,
    run: &AutomationRunView,
    now: i64,
) -> Result<(), Refused> {
    let pruned = store::record_run(&mut shared.state.store(), project, run, now).map_err(logged)?;
    for old in pruned {
        let log = places::run_log(&shared.config.places, project, old);
        if let Err(error) = std::fs::remove_file(&log)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%project, path = %log.display(), %error, "couldn't remove an old run's log");
        }
    }
    Ok(())
}

/// Logs a store error and answers [`Refused::Store`]. It takes the error by
/// value to serve as a `map_err` adapter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter receives the error by value"
)]
fn logged(error: crate::store::StoreError) -> Refused {
    tracing::warn!(%error, "the automation store failed");
    Refused::Store
}

/// How a run ended that never got a job.
fn failed_to_queue(now: i64, reason: &str) -> Ended {
    Ended {
        outcome: RunOutcome::Failed,
        started_at: None,
        finished_at: now,
        exit_code: None,
        reason: Some(reason.to_owned()),
    }
}

/// Watches `job` until it ends, then records how it ended and tells the
/// subscribers.
fn watch(shared: &Arc<Shared>, project: ProjectId, run: AutomationRunId, job: JobId) {
    shared.automations.put_job(run, job);
    let shared_for_task = Arc::clone(shared);
    let task = tokio::spawn(async move {
        let ended = await_end(&shared_for_task, project, run, job).await;
        shared_for_task.automations.take_job(run);
        let now = shared_for_task.automations.now();
        end(&shared_for_task, project, run, &ended_of(ended, now));
    });
    shared.automations.track(task);
}

/// Waits for `job` to end. Meanwhile the run is marked `running` and the
/// subscribers are told the moment the job holds a slot, which the queue
/// reports on [`RUNNING_POLL`]'s beat: it has no signal for a start.
async fn await_end(
    shared: &Arc<Shared>,
    project: ProjectId,
    run: AutomationRunId,
    job: JobId,
) -> Option<AutomationEnd> {
    let ended = wait_automation(shared, job);
    tokio::pin!(ended);
    let mut watching = true;
    loop {
        tokio::select! {
            result = &mut ended => return result,
            () = tokio::time::sleep(RUNNING_POLL), if watching => {
                watching = mark_when_running(shared, project, run, job);
            }
        }
    }
}

/// Marks `run` running when its `job` does; answers whether to keep looking
/// (the job still waits for a slot).
fn mark_when_running(
    shared: &Arc<Shared>,
    project: ProjectId,
    run: AutomationRunId,
    job: JobId,
) -> bool {
    let Some(report) = report(shared, job) else {
        return false;
    };
    match report.view.state {
        JobState::Queued { .. } => true,
        JobState::Running { started_at } => {
            if let Err(error) = store::mark_running(&mut shared.state.store(), run, started_at) {
                tracing::warn!(%project, %error, "couldn't mark an automation run as running");
            }
            view::push(shared, project);
            false
        }
        JobState::Exited { .. } | JobState::Cancelled => false,
    }
}

/// What a finished job says about its run.
///
/// # Arguments
///
/// * `end` - how the job ended, or `None` when the queue no longer knows it.
/// * `now` - the time, used when the queue gave no end time.
pub(super) fn ended_of(end: Option<AutomationEnd>, now: i64) -> Ended {
    let Some(end) = end else {
        return Ended {
            outcome: RunOutcome::Cancelled,
            started_at: None,
            finished_at: now,
            exit_code: None,
            reason: Some("the run's job was lost".to_owned()),
        };
    };
    let exit_code = match end.state {
        JobState::Exited { code } => code,
        _ => None,
    };
    let (outcome, reason) = if end.timed_out {
        (RunOutcome::TimedOut, Some("timeout".to_owned()))
    } else {
        match end.state {
            JobState::Exited { code: Some(0) } => (RunOutcome::Succeeded, None),
            JobState::Exited { .. } => (RunOutcome::Failed, None),
            JobState::Cancelled => (RunOutcome::Cancelled, None),
            JobState::Queued { .. } | JobState::Running { .. } => (
                RunOutcome::Failed,
                Some("the job ended in an unexpected state".to_owned()),
            ),
        }
    };
    Ended {
        outcome,
        started_at: end.started_at,
        finished_at: end.ended_at.unwrap_or(now),
        exit_code,
        reason,
    }
}

/// Writes how `run` ended and tells the subscribers.
fn end(shared: &Arc<Shared>, project: ProjectId, run: AutomationRunId, ended: &Ended) {
    if let Err(error) = store::finish_run(&mut shared.state.store(), run, ended) {
        tracing::warn!(%project, %run, %error, "couldn't record how an automation run ended");
    }
    view::push(shared, project);
}
