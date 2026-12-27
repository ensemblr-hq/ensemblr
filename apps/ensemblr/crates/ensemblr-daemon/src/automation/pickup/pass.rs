//! One pickup run: the preflight, the find, and one start at a time under the
//! Project's gate until the Project has no free place.
//!
//! The ids of a start's Workspace and Session are chosen and stored before
//! either is made, so whatever stops the daemon in between, the next one can
//! tell what exists ([`super::report::recover`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::automation::AutomationRef;
use ensemblr_core::automation::declaration::{links_fingerprint, repository_fingerprint};
use ensemblr_core::automation::pickup::{order, page};
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::message::Message;
use ensemblr_core::{
    AutomationName, AutomationRunId, ProjectId, SessionId, Source, Tracker, WorkspaceId,
};
use ensemblr_protocol::{
    Failure, LeftOutReason, PickedUp, PickedUpState, PickupIssue, PickupNotice, PickupReport,
    PickupRepository, RunOutcome, StartProblem,
};
use rusqlite::Transaction;

use super::super::permit::permit;
use super::super::run::Refused;
use super::super::store::{self, Ended};
use super::super::view;
use super::{Declared, active, limit_in_force, report, taken};
use crate::control::ops::conversation::{
    Picked, UnattendedRoot, start_unattended, unattended_model,
};
use crate::fleet::runner;
use crate::integrations::links;
use crate::integrations::trackers::ready::{self, ReadyIssue};
use crate::integrations::trackers::source::{self, Reading};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::workspaces::create::{IssueWorkspace, Unmade, create_for_issue};

/// Why a pass whose store failed it stops.
const STORE_FAILED: &str = "the automation's store couldn't be read or written";

/// Why a run failed that recorded a Workspace and then couldn't go on.
const WITHOUT_SESSION: &str = "a Workspace was left without its Session";

/// The same when the limit was lowered in between.
const LIMIT_LOWERED: &str = "the limit was lowered, and a Workspace was left without its Session";

/// Why a run stopped that this Machine may not go on with.
const HELD: &str = "this Machine starts no automation now";

/// The run a pass makes.
pub(super) struct Pass {
    /// Its Project.
    pub(super) project: ProjectId,
    /// Its automation.
    pub(super) automation: AutomationName,
    /// The run.
    pub(super) run: AutomationRunId,
    /// The block it runs.
    pub(super) declared: Declared,
}

/// Why a pass ended before it was through its issues.
enum Stop {
    /// Something broke, for this reason.
    Failed(String),
    /// The automation may start nothing any more.
    Cancelled(Option<String>),
}

/// Why a step of a start may not be taken.
enum Barred {
    /// The pass can't go on.
    Stop(Stop),
    /// The Project has no free place left.
    Full,
}

impl From<Stop> for Barred {
    /// A step that ends the pass.
    fn from(stop: Stop) -> Self {
        Self::Stop(stop)
    }
}

/// What a pass has done.
struct Done {
    /// The run's report.
    report: PickupReport,
    /// The first thing that failed without stopping the pass.
    failed: Option<String>,
}

impl Done {
    /// Notes that something failed, keeping the first reason.
    fn fail(&mut self, reason: impl FnOnce() -> String) {
        self.failed.get_or_insert_with(reason);
    }
}

/// Makes the run of `pass` and records how it ended.
pub(super) async fn run(shared: &Arc<Shared>, mut pass: Pass) {
    let mut done = Done {
        report: report::empty(&pass.declared.issues),
        failed: None,
    };
    let stopped = work(shared, &mut pass, &mut done).await;
    let (outcome, reason) = outcome(stopped, done.failed);
    let ended = Ended {
        outcome,
        started_at: None,
        finished_at: shared.automations.now(),
        exit_code: None,
        reason,
    };
    {
        let mut store = shared.state.store();
        let written = report::save(&mut store, pass.run, &done.report)
            .and_then(|()| store::finish_run(&mut store, pass.run, &ended));
        if let Err(error) = written {
            tracing::warn!(project = %pass.project, %error, "couldn't record how a pickup run ended");
        }
    }
    runner::ended(shared);
    view::push(shared, pass.project);
}

/// How a pass that `stopped` so ended, and why. What `failed` before a stop
/// that is no failure itself still fails the run, so its automation shows it.
fn outcome(stopped: Result<(), Stop>, failed: Option<String>) -> (RunOutcome, Option<String>) {
    match (stopped, failed) {
        (Err(Stop::Failed(reason)), _) | (_, Some(reason)) => (RunOutcome::Failed, Some(reason)),
        (Err(Stop::Cancelled(reason)), None) => (RunOutcome::Cancelled, reason),
        (Ok(()), None) => (RunOutcome::Succeeded, None),
    }
}

/// Finds the ready issues and starts them, filling in `done`.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn work(shared: &Arc<Shared>, pass: &mut Pass, done: &mut Done) -> Result<(), Stop> {
    let picked = unattended_model(shared).await.map_err(Stop::Failed)?;
    crate::sessions::check_agent_message(&Message::text(pass.declared.prompt.as_str())).map_err(
        |_| Stop::Failed("the prompt is a goal command, which only you may send".to_owned()),
    )?;
    let root = root_of(shared, pass)?;
    let reading = source::reading(shared, pass.project, &root, &pass.declared.settings).await;
    if let Ok(read) = &reading {
        let name = read.as_ref().map(Reading::name);
        hold_to(shared, pass, name.as_deref(), &mut done.report).await?;
    }
    let found = ready::find(
        shared,
        &root,
        reading,
        &pass.declared.links,
        &pass.declared.issues,
    )
    .await;
    let unread = found.notices.iter().find_map(|notice| match notice {
        PickupNotice::Unread { tracker, .. } => Some(format!("couldn't read {}", tracker.name())),
        PickupNotice::ForgeUnknown => Some("couldn't identify the repository's forge".to_owned()),
        _ => None,
    });
    if let Some(reason) = unread {
        done.fail(|| reason);
    }
    done.report.notices.extend(found.notices);
    let issues = free(shared, pass, found.issues, &mut done.report)?;
    start(shared, pass, &picked, issues, done).await
}

/// Holds `pass` to the repository `read`, the one it is about to search. Under
/// the Project's gate it first asks whether the approval the run started under
/// is still in force: with another one it stops and writes nothing, since what
/// it read may be older than that approval. When its automation was turned on
/// for another repository, that is turned off and the pass stops before any
/// issue is looked for (ADR 0280). The pass's fingerprint takes the repository,
/// so every later start asks for an approval of the same one.
///
/// # Errors
///
/// [`Stop::Cancelled`] for another repository, noted in `report`, or another
/// approval, and [`Stop::Failed`] when the store fails.
async fn hold_to(
    shared: &Shared,
    pass: &mut Pass,
    read: Option<&str>,
    report: &mut PickupReport,
) -> Result<(), Stop> {
    let gate = shared.automations.gate(pass.project);
    let _held = gate.lock().await;
    let approvals = store::enabled(&shared.state.store(), pass.project).map_err(store_failed)?;
    if approvals.get(&pass.automation) != Some(&pass.declared.approved) {
        return Err(Stop::Cancelled(None));
    }
    let moved = store::turn_off_if_moved(
        &mut shared.state.store(),
        pass.project,
        pass.automation,
        read,
    )
    .map_err(store_failed)?;
    let name = read.map(str::to_owned);
    shared
        .automations
        .put_repository(pass.project, PickupRepository::Read { name });
    if let Some(notice) = moved {
        report.notices.push(notice);
        return Err(cancelled("the repository its issues are read from changed"));
    }
    pass.declared.fingerprint.repository = Some(repository_fingerprint(read));
    Ok(())
}

/// The `issues` no Workspace holds, in the order they are started; the others
/// are reported as taken.
///
/// # Errors
///
/// [`Stop::Failed`] when the store can't be read.
fn free(
    shared: &Shared,
    pass: &Pass,
    issues: Vec<ReadyIssue>,
    report: &mut PickupReport,
) -> Result<Vec<ReadyIssue>, Stop> {
    let marker = &pass.declared.issues;
    let taken =
        taken::blocking(shared, pass.project, pass.automation, marker).map_err(store_failed)?;
    let mut free = Vec::new();
    for issue in issues {
        let Source::Issue { url, tracker, .. } = &issue.source else {
            continue;
        };
        match taken.holder(tracker, url) {
            Some(workspace) => {
                let named = named(&issue);
                report::leave_out(report, named, LeftOutReason::Taken { workspace });
            }
            None => free.push(issue),
        }
    }
    free.sort_by(|first, second| {
        order(
            (first.priority, &first.updated_at),
            (second.priority, &second.updated_at),
        )
    });
    Ok(free)
}

/// Starts `issues` one at a time while the Project has a free place. Every
/// attempt takes one, a failed one too, so a full disk or a broken Harness
/// can't work through the whole list.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn start(
    shared: &Arc<Shared>,
    pass: &Pass,
    picked: &Picked,
    issues: Vec<ReadyIssue>,
    done: &mut Done,
) -> Result<(), Stop> {
    let mut used = active(shared, pass.project).len();
    let gate = shared.automations.gate(pass.project);
    for issue in issues {
        let _held = gate.lock().await;
        match allowed(shared, pass, used) {
            Ok(()) => {}
            Err(Barred::Stop(stop)) => return Err(stop),
            Err(Barred::Full) => {
                report::leave_out(&mut done.report, named(&issue), LeftOutReason::OverLimit);
                continue;
            }
        }
        let Some(_admitted) = shared.updates.admit() else {
            return Err(cancelled("an update is installing"));
        };
        if start_one(shared, pass, picked, issue, used, done).await? {
            used += 1;
        }
    }
    Ok(())
}

/// Makes the Workspace of `issue` and starts its Session, under the gate and
/// an update's admission the caller holds, with `used` places taken before it.
/// Each of the two steps asks [`allowed`] right before it, so a change made while
/// git or the trackers were at work counts, and the Session is recorded only in a
/// transaction that finds this Machine still allowed to start and the approved
/// picks still in effect ([`still_picked`]).
/// No lock of the Fleet's is held: a
/// Machine confirms no stop while one of its runs is open, and this one is until
/// the Session has its first message (ADR 0276).
///
/// # Returns
///
/// Whether it used up a place: `false` for an issue a Workspace holds by now.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn start_one(
    shared: &Arc<Shared>,
    pass: &Pass,
    picked: &Picked,
    issue: ReadyIssue,
    used: usize,
    done: &mut Done,
) -> Result<bool, Stop> {
    let named = named(&issue);
    let ReadyIssue {
        source, identifier, ..
    } = issue;
    let Source::Issue { url, tracker, .. } = &source else {
        return Ok(false);
    };
    let holder = |shared: &Shared| {
        taken::blocking(shared, pass.project, pass.automation, &pass.declared.issues)
            .map(|taken| taken.holder(tracker, url))
            .map_err(|error| {
                tracing::warn!(%error, "couldn't tell whether a Workspace holds a ready issue");
                Unmade::Unsure
            })
    };
    let held = holder(shared).map_err(|_| Stop::Failed(STORE_FAILED.to_owned()))?;
    if let Some(workspace) = held {
        report::leave_out(&mut done.report, named, LeftOutReason::Taken { workspace });
        return Ok(false);
    }
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    done.report.started.push(PickedUp {
        issue: named.clone(),
        workspace,
        session,
        state: PickedUpState::Starting,
    });
    save(shared, pass, done)?;
    let message = first_message(&pass.declared.prompt, tracker, url);
    let new = IssueWorkspace {
        id: workspace,
        project: pass.project,
        source: source.clone(),
        name_from: identifier.clone(),
        committed: &pass.declared.settings,
        holder: &holder,
    };
    let mut barred = None;
    let admit = || {
        allowed(shared, pass, used).map_err(|why| {
            barred = Some(why);
            Unmade::Refused
        })
    };
    let made = Box::pin(create_for_issue(shared, new, admit)).await;
    if let Some(why) = barred {
        done.report.started.pop();
        return match why {
            Barred::Stop(stop) => Err(stop),
            Barred::Full => {
                report::leave_out(&mut done.report, named, LeftOutReason::OverLimit);
                Ok(true)
            }
        };
    }
    if let Err(unmade) = made {
        return not_made(shared, pass, done, named, workspace, unmade);
    }
    let root = UnattendedRoot {
        id: session,
        workspace,
        automation: AutomationRef {
            project: pass.project,
            automation: pass.automation,
            run: pass.run,
            pickup: true,
        },
        picked: picked.clone(),
        title: identifier,
        message,
    };
    let started = open_session(shared, pass, root, used).await;
    let (state, stopped) = match started {
        Ok(Ok(())) => (PickedUpState::Started, Ok(true)),
        Ok(Err(failure)) => {
            tracing::warn!(project = %pass.project, %workspace, ?failure, "couldn't start a pickup's Session");
            done.fail(|| "couldn't start a Session".to_owned());
            let why = StartProblem::Failed { failure };
            (PickedUpState::NotStarted { why }, Ok(true))
        }
        Err(barred) => {
            let (reason, stopped) = match barred {
                Barred::Full => (LIMIT_LOWERED, Ok(true)),
                Barred::Stop(stop) => (WITHOUT_SESSION, Err(stop)),
            };
            done.fail(|| reason.to_owned());
            let why = StartProblem::Interrupted;
            (PickedUpState::NotStarted { why }, stopped)
        }
    };
    set_state(&mut done.report, session, state);
    save(shared, pass, done)?;
    view::push(shared, pass.project);
    stopped
}

/// Starts `root`, the Session of `pass` in the Workspace just made, with `used`
/// places taken before it. The answer inside is how that start went.
///
/// # Errors
///
/// [`Barred`] when it may not start, or this Machine's permission or the picks
/// changed before it was recorded.
async fn open_session(
    shared: &Arc<Shared>,
    pass: &Pass,
    root: UnattendedRoot,
    used: usize,
) -> Result<Result<(), Failure>, Barred> {
    allowed(shared, pass, used)?;
    let checkout = root_of(shared, pass)?;
    let mut stopped = None;
    let may = |sql: &Transaction<'_>| {
        stopped = if runner::allowed(shared).is_err() {
            Some(cancelled(HELD))
        } else {
            (!still_picked(sql, pass, &checkout)?).then_some(Stop::Cancelled(None))
        };
        match stopped {
            None => Ok(()),
            Some(_) => Err(StoreError::Refused("the pickup may not start by now")),
        }
    };
    let started = Box::pin(start_unattended(shared, root, may)).await;
    match stopped {
        Some(stop) => Err(Barred::Stop(stop)),
        None => Ok(started),
    }
}

/// Reports why the Workspace of `issue` wasn't made. One that was recorded
/// before the failure stays, so its issue shows as not started, with no detail
/// that could quote the issue's title.
///
/// # Returns
///
/// Whether it used up a place.
///
/// # Errors
///
/// [`Stop::Failed`] when it couldn't be told whether a Workspace holds the
/// issue.
fn not_made(
    shared: &Shared,
    pass: &Pass,
    done: &mut Done,
    issue: PickupIssue,
    workspace: WorkspaceId,
    unmade: Unmade,
) -> Result<bool, Stop> {
    if shared.state.records().workspaces.contains_key(&workspace) {
        done.fail(|| "couldn't finish a Workspace".to_owned());
        if let Some(picked) = done.report.started.last_mut() {
            picked.state = PickedUpState::NotStarted {
                why: StartProblem::Failed {
                    failure: Failure::Internal,
                },
            };
        }
        return Ok(true);
    }
    done.report.started.pop();
    Ok(match unmade {
        Unmade::Taken(holder) => {
            let reason = LeftOutReason::Taken { workspace: holder };
            report::leave_out(&mut done.report, issue, reason);
            false
        }
        Unmade::Refused => false,
        Unmade::Unsure => return Err(Stop::Failed(STORE_FAILED.to_owned())),
        Unmade::Failed(failure) => {
            tracing::warn!(
                project = %pass.project,
                issue = %issue.identifier,
                "couldn't create a pickup's Workspace"
            );
            done.fail(|| "couldn't create a Workspace".to_owned());
            report::leave_out(
                &mut done.report,
                issue,
                LeftOutReason::NotCreated { failure },
            );
            true
        }
    })
}

/// Asks [`permit`] for the block and the Issue links this pass began with, and
/// whether the Project has a place left with `used` of them taken. It reads this
/// Machine's own data and waits for nothing.
///
/// # Errors
///
/// [`Barred::Stop`] when it was turned off, what it does or takes issues from
/// changed, its Project went, this Environment starts nothing now, or the store
/// can't say; [`Barred::Full`] when only the place is missing.
fn allowed(shared: &Shared, pass: &Pass, used: usize) -> Result<(), Barred> {
    let (project, declared) = (pass.project, &pass.declared);
    permit(shared, project, pass.automation, Some(declared.fingerprint)).map_err(|refused| {
        match refused {
            Refused::Store => Stop::Failed("the automation's store couldn't be read".to_owned()),
            Refused::Held(_) => cancelled(HELD),
            _ => Stop::Cancelled(None),
        }
    })?;
    let limit = limit_in_force(shared, declared.max_active).map_err(store_failed)?;
    if active(shared, project).len().max(used) >= usize::from(limit.get()) {
        return Err(Barred::Full);
    }
    Ok(())
}

/// Where the checkout of `pass`'s Project is.
///
/// # Errors
///
/// [`Stop::Cancelled`] when the Project went.
fn root_of(shared: &Shared, pass: &Pass) -> Result<PathBuf, Stop> {
    links::root_of(shared, pass.project).map_err(|_| Stop::Cancelled(None))
}

/// Whether the Issue links picked for `pass`'s Project, whose checkout is at
/// `root`, are still the ones its approval covers, as the transaction `sql` that
/// is about to record a Session reads them.
///
/// # Errors
///
/// A [`StoreError`] when they can't be read.
fn still_picked(sql: &Transaction<'_>, pass: &Pass, root: &Path) -> Result<bool, StoreError> {
    let now = links_fingerprint(&links::picked_in(sql, pass.project, root)?);
    Ok(pass.declared.fingerprint.links == Some(now))
}

/// How a pass stops for `reason`, which is no failure.
fn cancelled(reason: &str) -> Stop {
    Stop::Cancelled(Some(reason.to_owned()))
}

/// Stores the report as it stands.
///
/// # Errors
///
/// [`Stop::Failed`] when the store fails: nothing may be made that a later
/// daemon couldn't find.
fn save(shared: &Shared, pass: &Pass, done: &Done) -> Result<(), Stop> {
    report::save(&mut shared.state.store(), pass.run, &done.report).map_err(store_failed)
}

/// Logs `error` and stops the pass. It takes the error by value to serve as a
/// `map_err` adapter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "a map_err adapter receives the error by value"
)]
fn store_failed(error: StoreError) -> Stop {
    tracing::warn!(%error, "the automation store failed");
    Stop::Failed(STORE_FAILED.to_owned())
}

/// Sets how the start of `session` stands in `report`.
fn set_state(report: &mut PickupReport, session: SessionId, state: PickedUpState) {
    if let Some(picked) = report
        .started
        .iter_mut()
        .find(|picked| picked.session == session)
    {
        picked.state = state;
    }
}

/// `issue` as a report names it.
fn named(issue: &ReadyIssue) -> PickupIssue {
    let (source, url) = match &issue.source {
        Source::Issue { url, tracker, .. } => {
            (issue_source(tracker), page(tracker, url).to_owned())
        }
        _ => (IssueSource::Github, String::new()),
    };
    PickupIssue {
        source,
        identifier: issue.identifier.clone(),
        url,
    }
}

/// The tracker `tracker`'s issue is on.
fn issue_source(tracker: &Tracker) -> IssueSource {
    match tracker {
        Tracker::Linear(_) => IssueSource::Linear,
        Tracker::Kaneo(_) => IssueSource::Kaneo,
        Tracker::Gitlab { .. } => IssueSource::Gitlab,
        Tracker::Github { .. } | Tracker::Other => IssueSource::Github,
    }
}

/// The Session's first message: the prompt and the issue's page, with the
/// issue attached. Neither holds its title, so a Linear page is cut after the
/// identifier.
fn first_message(prompt: &str, tracker: &Tracker, url: &str) -> Message {
    let page = page(tracker, url);
    Message {
        text: format!("{} {page}", prompt.trim()),
        tray: crate::integrations::trackers::link(tracker, page)
            .into_iter()
            .collect(),
        ..Message::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_before_a_stop_still_fails_the_run() {
        let unread = || Some("couldn't read GitHub".to_owned());
        let cancelled = || Err(Stop::Cancelled(Some("an update is installing".to_owned())));
        assert_eq!(
            outcome(cancelled(), unread()),
            (RunOutcome::Failed, unread())
        );
        assert_eq!(outcome(Ok(()), unread()), (RunOutcome::Failed, unread()));
        assert_eq!(
            outcome(cancelled(), None),
            (
                RunOutcome::Cancelled,
                Some("an update is installing".to_owned())
            )
        );
        assert_eq!(outcome(Ok(()), None), (RunOutcome::Succeeded, None));
        assert_eq!(
            outcome(Err(Stop::Failed("full".to_owned())), unread()),
            (RunOutcome::Failed, Some("full".to_owned()))
        );
    }
}
