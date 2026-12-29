//! One run's life (ADR 0250): the checks made under the Project's gate, the
//! record, the job on the compute queue, and the record of how it ended.
//!
//! A run is "fired" when it is recorded, queued: the last-fired time moves in
//! the same transaction as the record, as ADR 0021 does for a schedule's
//! firing, so a run that waits for a slot isn't started a second time by the
//! next tick.

use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::interval::{Cause, Decision, Span, decide};
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::queue::JobId;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{AutomationRunView, Failure, JobState, RunOutcome};
use tokio::sync::watch::Receiver;

use super::checkout::CheckoutError;
use super::job::{self, AutomationSubmit};
use super::permit::permit;
use super::pickup::{self, Declared};
use super::store::{self, Ended};
use super::{fetch, places, view};
use crate::compute_queue::{Finished, Progress, finished};
use crate::fleet::runner;
use crate::integrations::links::{self, Links};
use crate::shared::Shared;

/// What starts a run, and what it may assume.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Mode {
    /// The interval says it is due. The tick decided on what it read before
    /// the Project's gate and the fetch, so the run decides again under the
    /// gate, with the last-fired time as it is then and the interval the
    /// fetch found; `cause` is only what a failed fetch is recorded with.
    Interval {
        /// Why it fired, as the tick saw it.
        cause: Cause,
    },
    /// A Session of another block is done, so this pickup runs before its
    /// interval (ADR 0283). `ran` is when it had last fired as the tick saw
    /// it: a run recorded since makes this one not due.
    HandOver {
        /// The last-fired time the tick decided on.
        ran: i64,
    },
    /// The user pressed Run now.
    RunNow,
    /// A stopped pickup's own block reads without starting or moving its interval.
    ArchiveCheck {
        /// The unchanged last-fired time.
        ran: i64,
    },
}

impl Mode {
    /// Why the run fires.
    const fn cause(self) -> Cause {
        match self {
            Self::Interval { cause, .. } => cause,
            Self::HandOver { .. } | Self::ArchiveCheck { .. } => Cause::Interval,
            Self::RunNow => Cause::RunNow,
        }
    }
}

/// What a run does, as the gate verified it.
enum Verified {
    /// A command automation's action.
    Command {
        /// The shell command.
        command: String,
        /// How long a run may last.
        timeout: Span,
    },
    /// A pickup block.
    Pickup(Box<Declared>),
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
    /// The declared command, or what a pickup goes by, is no longer the one the
    /// user approved.
    Changed,
    /// A fetch moved `every`, and it is no longer due.
    NotDue,
    /// The fetch failed; it is recorded as a failed run that counts as fired,
    /// whatever started it.
    Fetch(String),
    /// The store couldn't be read or written; the daemon's log says why.
    Store,
    /// The compute queue refused the job, with its own refusal.
    Queue(Failure),
    /// This Environment starts no automation now (ADR 0276).
    Held(Held),
}

/// Starts a run of `automation` of `project` if everything allows it:
/// the Project is idle, the user has it on, it is due (an interval firing),
/// the checkout is fetched, the command is the one they approved and, for an
/// interval firing, it is still due with the interval the fetch found. Every
/// check reads the store under the Project's gate, which the engine's tick
/// does not hold while it decides, so a run recorded, an automation turned
/// off or its clock moved meanwhile is seen. What comes after the fetch, the
/// record of a failed one included, is done under [`runner::turn`], so no run
/// is recorded once the Fleet's automations moved to another Machine.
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
    let held = gate.lock().await;
    admitted(shared, project, automation, mode, now)?;
    let fetched = fetch::refresh(shared, project).await;
    let _held = if runner::allowed_project(shared, project) == Err(Held::Unasked) {
        drop(held);
        runner::ask(shared).await;
        gate.lock().await
    } else {
        held
    };
    let since = admitted(shared, project, automation, mode, now)?;
    let fired_at = if matches!(mode, Mode::ArchiveCheck { .. }) {
        since
    } else {
        now
    };
    let _turn = runner::turn(shared, Some(project))
        .await
        .map_err(Refused::Held)?;
    if let Err(error) = fetched {
        return Err(fetch_failed(shared, project, automation, mode, now, &error));
    }
    let (verified, cause) = verified(shared, project, automation, mode, since, now)?;
    let mut run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation,
        cause,
        outcome: RunOutcome::Queued,
        queued_at: now,
        started_at: None,
        ended_at: None,
        exit_code: None,
        reason: None,
        pickup: None,
    };
    match verified {
        Verified::Command { command, timeout } => {
            record(shared, project, &run, fired_at)?;
            queue(shared, project, &run, (command, timeout), now)
        }
        Verified::Pickup(declared) => {
            run.outcome = RunOutcome::Running;
            run.started_at = Some(now);
            run.pickup = Some(pickup::report::empty(&declared.issues));
            record(shared, project, &run, fired_at)?;
            pickup::begin(
                shared,
                project,
                &run,
                *declared,
                matches!(mode, Mode::ArchiveCheck { .. }),
            );
            view::push(shared, project);
            Ok(run)
        }
    }
}

/// The checks that come before the fetch: the Project is still there, none of
/// its runs holds it, the user has the automation on and, for an interval
/// firing, it is due by the declaration as last verified.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to run.
/// * `mode` - what starts it.
/// * `now` - the time, in milliseconds since the Unix epoch.
///
/// # Returns
///
/// When the automation last fired, or was turned on if it never did.
///
/// # Errors
///
/// [`Refused`] naming which check failed.
fn admitted(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
) -> Result<i64, Refused> {
    let active = store::active(&shared.state.store(), project).map_err(logged)?;
    if let Some((running, _)) = active {
        return Err(Refused::Busy { running });
    }
    let approved = permit(shared, project, automation, None)?;
    let fired = store::last_fired(&shared.state.store(), project).map_err(logged)?;
    let since = approved.since(fired.get(&automation).copied());
    let known = shared.automations.cached(shared, project).declared;
    if matches!(mode, Mode::HandOver { ran } | Mode::ArchiveCheck { ran } if ran != since) {
        return Err(Refused::NotDue);
    }
    if matches!(mode, Mode::Interval { .. })
        && let Some(known) = known.as_deref().and_then(|known| known.get(&automation))
        && due(known.every, since, now).is_none()
    {
        return Err(Refused::NotDue);
    }
    Ok(since)
}

/// The checks that come after the fetch, against what it found: the
/// automation is still declared, the command, or a pickup's marker, prompt and
/// picked Issue links, is the one the user approved and, for an interval firing,
/// it is still due with the interval the fetch found.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to run.
/// * `mode` - what starts it.
/// * `since` - when it last fired, or was turned on.
/// * `now` - the time, in milliseconds since the Unix epoch.
///
/// # Returns
///
/// What to run and why the run fires.
///
/// # Errors
///
/// [`Refused`] naming which check failed.
fn verified(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    since: i64,
    now: i64,
) -> Result<(Verified, Cause), Refused> {
    let cached = shared.automations.cached(shared, project);
    let declared = cached
        .declared
        .and_then(|declared| declared.get(&automation).cloned());
    let picked = links::picked(shared, project);
    let fingerprint = declared
        .as_ref()
        .map(|declared| declared.action.fingerprint(&picked));
    let approved = permit(shared, project, automation, fingerprint)?;
    let declared = declared.ok_or(Refused::Unknown)?;
    if matches!(mode, Mode::ArchiveCheck { .. })
        && !matches!(declared.action, Action::Pickup { .. })
    {
        return Err(Refused::Changed);
    }
    let cause = match mode {
        Mode::RunNow => Cause::RunNow,
        Mode::HandOver { .. } | Mode::ArchiveCheck { .. } => Cause::Interval,
        Mode::Interval { .. } => due(declared.every, since, now).ok_or(Refused::NotDue)?,
    };
    let verified = match declared.action {
        Action::Command { command, timeout } => Verified::Command { command, timeout },
        Action::Pickup {
            issues,
            prompt,
            max_active,
            batch,
        } => {
            let settings = cached.settings.ok_or(Refused::Unknown)?;
            let basis = shared
                .state
                .store()
                .read(|sql| pickup::takes::Basis::read(sql, &picked))
                .map_err(|error| {
                    tracing::warn!(%project, %error, "couldn't read the tracker accounts");
                    Refused::Store
                })?;
            Verified::Pickup(Box::new(Declared {
                issues,
                prompt,
                max_active,
                batch,
                approved,
                fingerprint: fingerprint.ok_or(Refused::Unknown)?,
                links: Links::over(&picked, &settings, &cached.unread_links),
                settings,
                basis,
            }))
        }
    };
    Ok((verified, cause))
}

/// Hands a recorded run to the compute queue and starts watching its job. A
/// queue that refuses ends the run as failed.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `run` - the run, recorded as queued.
/// * `(command, timeout)` - the command it runs and how long it may.
/// * `now` - the time, in milliseconds since the Unix epoch.
///
/// # Returns
///
/// The run as recorded.
///
/// # Errors
///
/// [`Refused::Queue`] when the compute queue refused the job.
fn queue(
    shared: &Arc<Shared>,
    project: ProjectId,
    run: &AutomationRunView,
    (command, timeout): (String, Span),
    now: i64,
) -> Result<AutomationRunView, Refused> {
    let settings = shared
        .automations
        .cached(shared, project)
        .settings
        .unwrap_or_default();
    let submit = AutomationSubmit {
        project,
        automation: run.automation,
        run: run.id,
        command,
        settings,
        checkout: places::checkout_dir(&shared.config.places, project),
        timeout,
        log: places::run_log(&shared.config.places, project, run.id),
    };
    if let Some(runs) = submit.log.parent()
        && let Err(error) = std::fs::create_dir_all(runs)
    {
        tracing::warn!(%project, %error, "couldn't make the runs folder");
    }
    match job::submit(shared, submit) {
        Ok((job, progress)) => {
            let marked = if let JobState::Running { started_at } = job.state {
                mark_running(shared, project, run.id, started_at);
                true
            } else {
                false
            };
            watch(shared, project, run.id, job.id, progress, marked);
            view::push(shared, project);
            Ok(run.clone())
        }
        Err(failure) => {
            let reason = format!("couldn't queue the run: {failure:?}");
            end(shared, project, run.id, &failed_to_queue(now, &reason));
            Err(Refused::Queue(failure))
        }
    }
}

/// Why an interval of `every` that last fired at `since` fires at `now`, if
/// it does.
///
/// # Arguments
///
/// * `every` - the interval.
/// * `since` - when it last fired or was turned on.
/// * `now` - the time.
///
/// # Returns
///
/// The cause, or `None` when it isn't due.
fn due(every: Span, since: i64, now: i64) -> Option<Cause> {
    match decide(every, since, now, false) {
        Decision::Due { cause } => Some(cause),
        _ => None,
    }
}

/// Records a failed fetch as a `fetch_failed` run that counts as fired and
/// runs nothing, whatever started it, and answers the refusal that carries
/// the error.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation whose run was to start.
/// * `mode` - what started it.
/// * `now` - the time.
/// * `error` - the fetch's error.
///
/// # Returns
///
/// [`Refused::Fetch`] with the error, or the refusal that stopped it being recorded.
pub(super) fn fetch_failed(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
    error: &CheckoutError,
) -> Refused {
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
        pickup: None,
    };
    let fired_at = match mode {
        Mode::ArchiveCheck { ran } => ran,
        _ => now,
    };
    if let Err(refused) = record(shared, project, &run, fired_at) {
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
    let repository = runner::repository(shared, project).map_err(Refused::Held)?;
    runner::allowed_for(shared, repository.as_deref()).map_err(Refused::Held)?;
    let pruned = store::record_run(
        &mut shared.state.store(),
        project,
        run,
        now,
        repository.as_deref(),
    )
    .map_err(logged)?;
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
///
/// # Arguments
///
/// * `error` - the store's error.
///
/// # Returns
///
/// The refusal.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter receives the error by value"
)]
pub(super) fn logged(error: crate::store::StoreError) -> Refused {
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

/// Records that `run` holds a slot since `started_at`.
fn mark_running(shared: &Shared, project: ProjectId, run: AutomationRunId, started_at: i64) {
    if let Err(error) = store::mark_running(&mut shared.state.store(), run, started_at) {
        tracing::warn!(%project, %error, "couldn't mark an automation run as running");
    }
}

/// Watches `job` until it ends, then records how it ended and tells the
/// subscribers. `marked` says the run is recorded as running already.
fn watch(
    shared: &Arc<Shared>,
    project: ProjectId,
    run: AutomationRunId,
    job: JobId,
    progress: Receiver<Progress>,
    marked: bool,
) {
    shared.automations.put_job(run, job);
    let shared_for_task = Arc::clone(shared);
    let task = tokio::spawn(async move {
        let ended = await_end(&shared_for_task, project, run, progress, marked).await;
        shared_for_task.automations.take_job(run);
        let now = shared_for_task.automations.now();
        end(&shared_for_task, project, run, &ended_of(ended, now));
    });
    shared.automations.track(task);
}

/// Waits for the job whose `progress` this is to end. Unless the run is
/// `marked`, it is marked `running` and the subscribers are told the moment the
/// job holds a slot.
///
/// # Returns
///
/// How it ended, or `None` when the queue dropped the job without saying.
async fn await_end(
    shared: &Shared,
    project: ProjectId,
    run: AutomationRunId,
    mut progress: Receiver<Progress>,
    marked: bool,
) -> Option<Finished> {
    if !marked {
        let seen = progress
            .wait_for(|seen| !matches!(seen, Progress::Queued))
            .await
            .ok()?
            .clone();
        if let Progress::Running(started_at) = seen {
            mark_running(shared, project, run, started_at);
            view::push(shared, project);
        }
    }
    finished(&mut progress).await
}

/// What a finished job says about its run.
///
/// # Arguments
///
/// * `end` - how the job ended, or `None` when the queue no longer knows it.
/// * `now` - the time, used when the queue gave no end time.
pub(super) fn ended_of(end: Option<Finished>, now: i64) -> Ended {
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
        reason: reason.or(end.failure),
    }
}

/// Writes how `run` ended, tells the subscribers and lets an owed stop go on.
fn end(shared: &Arc<Shared>, project: ProjectId, run: AutomationRunId, ended: &Ended) {
    if let Err(error) = store::finish_run(&mut shared.state.store(), run, ended) {
        tracing::warn!(%project, %run, %error, "couldn't record how an automation run ended");
    }
    runner::ended(shared);
    view::push(shared, project);
}
