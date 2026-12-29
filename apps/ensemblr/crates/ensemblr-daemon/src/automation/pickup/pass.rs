//! One pickup run: the preflight, the find, and one start at a time under the
//! Project's gate until the Project has no free place. A batch block's run has
//! one start, of all its issues (ADR 0281).
//!
//! The ids of a start's Workspace and Session are chosen and stored before
//! either is made, so whatever stops the daemon in between, the next one can
//! tell what exists ([`super::report::recover`]).

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::automation::AutomationRef;
use ensemblr_core::automation::declaration::repository_fingerprint;
use ensemblr_core::automation::pickup::{BATCH_MAX, order, page};
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::message::{Message, Token};
use ensemblr_core::review::merge::{LinkedIssue, linked_issue};
use ensemblr_core::{
    AutomationName, AutomationRunId, ProjectId, SessionId, Source, Tracker, WorkspaceId,
};
use ensemblr_protocol::{
    ARCHIVE_CHECK_REASON, Failure, LeftOutReason, PickedUp, PickedUpState, PickupIssue,
    PickupNotice, PickupReport, PickupRepository, RunOutcome, StartProblem,
};
use tokio::sync::OwnedMutexGuard;

use super::super::permit::permit;
use super::super::run::Refused;
use super::super::store::{self, Ended};
use super::super::view;
use super::{
    Declared, PickedSession, active, at_work, limit_in_force, picked_sessions, report, taken, takes,
};
use crate::control::ops::conversation::{Picked, UnattendedRoot, unattended_model};
use crate::fleet::runner;
use crate::integrations::links;
use crate::integrations::trackers::ready::{self, ReadyIssue};
use crate::integrations::trackers::source::{self, Reading};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::workspaces::create::{PickupWorkspace, Unmade, create_for_pickup};

mod open;

use open::{asked_gate, open_session};

/// Why a pass whose store failed it stops.
const STORE_FAILED: &str = "the automation's store couldn't be read or written";

/// Why a run failed that recorded a Workspace and then couldn't go on.
const WITHOUT_SESSION: &str = "a Workspace was left without its Session";

/// The same when the limit was lowered in between.
const LIMIT_LOWERED: &str = "the limit was lowered, and a Workspace was left without its Session";

/// Why a run stopped that this Machine may not go on with.
const HELD: &str = "this Machine starts no automation now";

/// How many times a Workspace, and then its Session, is tried while a publication
/// clears this Machine's ask or another change holds the Fleet's lock. Then the
/// run ends and the next one tries the issue again.
const OPEN_ATTEMPTS: usize = 5;

/// What is logged when such an attempt is lost.
const TRYING_AGAIN: &str = "lost the Fleet's change lock or the ask; trying again";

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
    /// Whether this pass may only read for an archive.
    pub(super) check_only: bool,
    /// The published repository: absent before publication, empty for no remote.
    pub(super) repository: Option<String>,
    /// Exact resolved domains retained with each Session this pass opens.
    pub(super) sources: std::collections::BTreeSet<ensemblr_core::fleet::automations::TakesFrom>,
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
    /// This Machine has to ask its Fleet again, or its list is changing just now:
    /// a wait, not a hold.
    Unasked,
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
        reason: reason.or_else(|| {
            (pass.check_only && outcome == RunOutcome::Succeeded)
                .then(|| ARCHIVE_CHECK_REASON.to_owned())
        }),
    };
    {
        let mut store = shared.state.store();
        let written = report::save(&shared.state, &mut store, pass.run, &done.report)
            .and_then(|()| store::finish_run(&mut store, pass.run, &ended));
        if let Err(error) = written {
            tracing::warn!(project = %pass.project, %error, "couldn't record how a pickup run ended");
        }
    }
    report::publish_interrupted(shared, &done.report);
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

/// Finds the ready issues, filling in `done`, and starts them unless `pass`
/// only checks for archive. A check asks for no model, and reports only the
/// issues a Workspace holds: the others say nothing about one that is done.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn work(shared: &Arc<Shared>, pass: &mut Pass, done: &mut Done) -> Result<(), Stop> {
    let picked = if pass.check_only {
        None
    } else {
        Some(startable(shared, pass).await?)
    };
    let root = root_of(shared, pass)?;
    let repository = runner::repository(shared, pass.project).map_err(|_| cancelled(HELD))?;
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
    if !pass.check_only {
        publish(shared, pass, repository, &found).await?;
    }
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
    let Some(picked) = picked else {
        return Ok(());
    };
    start(shared, pass, &picked, issues, done).await
}

/// Publishes the domains `found` under `repository` while the approval `pass`
/// started under and what it read by are still in force, and keeps both in it
/// for its starts. The domains of a tracker that couldn't be read are asked for
/// again, and so are those of a reading that is discarded.
///
/// # Errors
///
/// [`Stop::Cancelled`] with another approval, other picks or other accounts,
/// and [`Stop::Failed`] when they can't be published.
async fn publish(
    shared: &Arc<Shared>,
    pass: &mut Pass,
    repository: Option<String>,
    found: &ready::Ready,
) -> Result<(), Stop> {
    let current = || {
        let approvals = store::enabled(&shared.state.store(), pass.project)?;
        let picked = links::picked(shared, pass.project);
        let store = shared.state.store();
        let basis = store.read(|sql| takes::Basis::read(sql, &picked))?;
        Ok(
            approvals.get(&pass.automation) == Some(&pass.declared.approved)
                && basis == pass.declared.basis,
        )
    };
    let published = takes::publish(shared, pass.project, repository.clone(), found, current)
        .await
        .map_err(store_failed)?;
    let Some(sources) = published else {
        takes::schedule(shared, pass.project);
        return Err(Stop::Cancelled(None));
    };
    if takes::unresolved(&found.notices) {
        takes::schedule(shared, pass.project);
    }
    pass.repository = Some(repository.unwrap_or_default());
    pass.sources = sources;
    Ok(())
}

/// The model `pass` starts its Sessions on, once its prompt may be sent for an
/// agent.
///
/// # Errors
///
/// [`Stop::Failed`] when no model can start, or the prompt is a goal command.
async fn startable(shared: &Shared, pass: &Pass) -> Result<Picked, Stop> {
    let picked = unattended_model(shared).await.map_err(Stop::Failed)?;
    crate::sessions::check_agent_message(&Message::text(pass.declared.prompt.as_str())).map_err(
        |_| Stop::Failed("the prompt is a goal command, which only you may send".to_owned()),
    )?;
    Ok(picked)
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

/// Starts `issues` while the Project has a free place: one at a time, or for a
/// batch the first [`BATCH_MAX`] together, which leaves the others for a later
/// run. Every attempt takes a place, a failed one too, so a full disk or a broken
/// Harness can't work through the whole list.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn start(
    shared: &Arc<Shared>,
    pass: &Pass,
    picked: &Picked,
    mut issues: Vec<ReadyIssue>,
    done: &mut Done,
) -> Result<(), Stop> {
    if issues.is_empty() {
        return Ok(());
    }
    let mut later = Vec::new();
    let starts = if pass.declared.batch {
        later = issues.split_off(issues.len().min(BATCH_MAX));
        vec![issues]
    } else {
        issues.into_iter().map(|issue| vec![issue]).collect()
    };
    let mut used = active(shared, pass.project).len();
    for issues in starts {
        if start_when_asked(shared, pass, picked, issues, used, done).await? {
            used += 1;
        }
    }
    over_limit(&mut done.report, later.iter().map(named));
    Ok(())
}

/// [`start_one`], tried again while only a lost ask is in its way.
///
/// # Returns
///
/// Whether it used up a place.
///
/// # Errors
///
/// [`Stop`] when the pass can't go on.
async fn start_when_asked(
    shared: &Arc<Shared>,
    pass: &Pass,
    picked: &Picked,
    mut issues: Vec<ReadyIssue>,
    used: usize,
    done: &mut Done,
) -> Result<bool, Stop> {
    for _ in 0..OPEN_ATTEMPTS {
        let gate = asked_gate(shared, pass).await;
        match start_one(shared, pass, picked, &mut issues, used, done, gate).await {
            Ok(took) => return Ok(took),
            Err(Barred::Stop(stop)) => return Err(stop),
            Err(Barred::Full) => {
                over_limit(&mut done.report, issues.iter().map(named));
                return Ok(false);
            }
            Err(Barred::Unasked) => {
                tracing::debug!(project = %pass.project, "{TRYING_AGAIN}");
            }
        }
    }
    Err(cancelled(HELD))
}

/// Makes the Workspace of `issues`, one issue or a batch, and starts its
/// Session, under the Project's `gate` and an update's admission, with `used`
/// places taken before it. An issue a Workspace holds by now is left out of
/// `issues` first. The Workspace is recorded only where [`may_create`] and the Session
/// where [`allowed`] still say yes, so a change made while git or the trackers
/// were at work counts, and the Session is recorded only in a
/// transaction that finds this Machine still allowed to start and the approved
/// picks still in effect ([`still_picked`]).
/// Final Session admission tries the Fleet change lock without waiting while
/// SQL is held, and retains it until the Session record and feed are installed.
/// This serializes publication with the source snapshot, without holding the
/// Fleet's lock over Harness startup.
///
/// # Returns
///
/// Whether it used up a place: `false` when Workspaces hold the issues by now.
///
/// # Errors
///
/// [`Barred`] when it may not start; nothing is left of it then, unless its
/// Workspace is in the report.
async fn start_one(
    shared: &Arc<Shared>,
    pass: &Pass,
    picked: &Picked,
    issues: &mut Vec<ReadyIssue>,
    used: usize,
    done: &mut Done,
    gate: OwnedMutexGuard<()>,
) -> Result<bool, Barred> {
    may_create(shared, pass, used)?;
    let Some(_admitted) = shared.updates.admit() else {
        return Err(Barred::Stop(cancelled("an update is installing")));
    };
    *issues = free(shared, pass, std::mem::take(issues), &mut done.report)?;
    let Some(first) = issues.first() else {
        return Ok(false);
    };
    let batch = pass.declared.batch;
    let linked: Vec<LinkedIssue> = issues
        .iter()
        .filter_map(|issue| linked_issue(&issue.source))
        .collect();
    let named: Vec<PickupIssue> = issues.iter().map(named).collect();
    let title = if batch {
        pass.automation.to_string()
    } else {
        first.identifier.clone()
    };
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let starting = named.iter().map(|issue| PickedUp {
        issue: issue.clone(),
        workspace,
        session,
        state: PickedUpState::Starting,
    });
    done.report.started.extend(starting);
    save(shared, pass, done)?;
    let unheld = |shared: &Shared| unheld(shared, pass, &linked);
    let new = PickupWorkspace {
        automation: pass.automation,
        id: workspace,
        project: pass.project,
        source: if batch {
            Source::DefaultBranch
        } else {
            first.source.clone()
        },
        issues: if batch { linked.clone() } else { Vec::new() },
        name_from: title.clone(),
        committed: &pass.declared.settings,
        unheld: &unheld,
    };
    let mut barred = None;
    let admit = || {
        may_create(shared, pass, used).map_err(|why| {
            barred = Some(why);
            Unmade::Refused
        })
    };
    let made = Box::pin(create_for_pickup(shared, new, admit)).await;
    if let Some(why) = barred {
        forget(&mut done.report, session);
        if matches!(why, Barred::Full) {
            over_limit(&mut done.report, named);
            return Ok(true);
        }
        return Err(why);
    }
    if let Err(unmade) = made {
        return Ok(not_made(
            shared,
            pass,
            done,
            named,
            (workspace, session),
            unmade,
        )?);
    }
    let root = || UnattendedRoot {
        id: session,
        workspace,
        automation: AutomationRef {
            project: pass.project,
            automation: pass.automation,
            run: pass.run,
            pickup: true,
        },
        picked: picked.clone(),
        title: title.clone(),
        message: first_message(&pass.declared.prompt, &linked),
    };
    let started = open_session(shared, pass, root, used, gate).await;
    let (state, stopped) = opened(pass, workspace, started, done);
    set_state(&mut done.report, session, &state);
    save(shared, pass, done)?;
    view::push(shared, pass.project);
    Ok(stopped?)
}

/// How the start of the Session in `workspace` stands after [`open_session`]
/// answered `started`, and whether the pass goes on, its place used up. What
/// failed is noted in `done`.
fn opened(
    pass: &Pass,
    workspace: WorkspaceId,
    started: Result<Result<(), Failure>, Barred>,
    done: &mut Done,
) -> (PickedUpState, Result<bool, Stop>) {
    match started {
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
                Barred::Unasked => (WITHOUT_SESSION, Err(cancelled(HELD))),
            };
            done.fail(|| reason.to_owned());
            let why = StartProblem::Interrupted;
            (PickedUpState::NotStarted { why }, stopped)
        }
    }
}

/// Whether no Workspace holds one of `issues` for `pass`'s block.
///
/// # Errors
///
/// [`Unmade::Taken`] with the Workspace that holds each, in their order, and
/// [`Unmade::Unsure`] when that can't be told.
fn unheld(shared: &Shared, pass: &Pass, issues: &[LinkedIssue]) -> Result<(), Unmade> {
    let taken = taken::blocking(shared, pass.project, pass.automation, &pass.declared.issues)
        .map_err(|error| {
            tracing::warn!(%error, "couldn't tell whether a Workspace holds a ready issue");
            Unmade::Unsure
        })?;
    let holders: Vec<_> = issues
        .iter()
        .map(|issue| taken.holder(&issue.tracker, &issue.url))
        .collect();
    if holders.iter().any(Option::is_some) {
        return Err(Unmade::Taken(holders));
    }
    Ok(())
}

/// Reports why the Workspace of `issues`, one issue or a batch, wasn't made. One
/// that was recorded before the failure stays, so its issues show as not
/// started, with no detail that could quote an issue's title. When a Workspace
/// holds one of a batch by now, the others wait for the next run.
///
/// # Returns
///
/// Whether it used up a place.
///
/// # Errors
///
/// [`Stop::Failed`] when it couldn't be told whether a Workspace holds one of
/// the issues.
fn not_made(
    shared: &Shared,
    pass: &Pass,
    done: &mut Done,
    issues: Vec<PickupIssue>,
    (workspace, session): (WorkspaceId, SessionId),
    unmade: Unmade,
) -> Result<bool, Stop> {
    if shared.state.records().workspaces.contains_key(&workspace) {
        done.fail(|| "couldn't finish a Workspace".to_owned());
        let failure = Failure::Internal;
        let why = StartProblem::Failed { failure };
        set_state(
            &mut done.report,
            session,
            &PickedUpState::NotStarted { why },
        );
        return Ok(true);
    }
    forget(&mut done.report, session);
    Ok(match unmade {
        Unmade::Taken(holders) => {
            for (issue, holder) in issues.into_iter().zip(holders) {
                let reason = holder.map_or(LeftOutReason::OverLimit, |workspace| {
                    LeftOutReason::Taken { workspace }
                });
                report::leave_out(&mut done.report, issue, reason);
            }
            false
        }
        Unmade::Refused => false,
        Unmade::Unsure => return Err(Stop::Failed(STORE_FAILED.to_owned())),
        Unmade::Failed(failure) => {
            let identifiers: Vec<_> = issues.iter().map(|issue| &issue.identifier).collect();
            tracing::warn!(
                project = %pass.project,
                issues = ?identifiers,
                "couldn't create a pickup's Workspace"
            );
            done.fail(|| "couldn't create a Workspace".to_owned());
            for issue in issues {
                let failure = failure.clone();
                let reason = LeftOutReason::NotCreated { failure };
                report::leave_out(&mut done.report, issue, reason);
            }
            true
        }
    })
}

/// [`allowed`], for a Workspace about to be made: a batch block also makes none
/// while a Session it started is at work, under an earlier name too, so issues
/// that come in meanwhile wait to be taken together (ADR 0281).
///
/// # Errors
///
/// What [`allowed`] fails with, [`Barred::Stop`] when the reports can't be read,
/// and [`Barred::Full`] for such a Session.
fn may_create(shared: &Shared, pass: &Pass, used: usize) -> Result<(), Barred> {
    allowed(shared, pass, used)?;
    if !pass.declared.batch {
        return Ok(());
    }
    let block = (pass.automation, pass.declared.issues.as_str());
    let kept = report::kept(&shared.state.store(), Some(pass.project)).map_err(store_failed)?;
    let own = |picked: &PickedSession| {
        picked.project == pass.project
            && at_work(shared, picked.session)
            && !taken::of_another_block(shared, picked, block, &kept)
    };
    if picked_sessions(shared).iter().any(own) {
        return Err(Barred::Full);
    }
    Ok(())
}

/// Asks [`permit`] for the block and the Issue links this pass began with, and
/// whether the Project has a place left with `used` of them taken. It reads this
/// Machine's own data and waits for nothing.
///
/// # Errors
///
/// [`Barred::Stop`] when it was turned off, what it does or takes issues from
/// changed, its Project went, this Environment starts nothing now, or the store
/// can't say; [`Barred::Unasked`] when it only has to ask its Fleet again, and
/// [`Barred::Full`] when only the place is missing.
fn allowed(shared: &Shared, pass: &Pass, used: usize) -> Result<(), Barred> {
    let (project, declared) = (pass.project, &pass.declared);
    permit(shared, project, pass.automation, Some(declared.fingerprint)).map_err(|refused| {
        Barred::Stop(match refused {
            Refused::Held(Held::Unasked) => return Barred::Unasked,
            Refused::Held(_) => cancelled(HELD),
            Refused::Store => Stop::Failed("the automation's store couldn't be read".to_owned()),
            _ => Stop::Cancelled(None),
        })
    })?;
    if let Some(repository) = &pass.repository
        && !takes::covers(shared, Some(repository), &pass.sources)
    {
        return Err(Barred::Stop(cancelled(HELD)));
    }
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
    let mut store = shared.state.store();
    report::save(&shared.state, &mut store, pass.run, &done.report).map_err(store_failed)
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

/// Sets how the start of `session` stands in `report`, for each of its issues.
fn set_state(report: &mut PickupReport, session: SessionId, state: &PickedUpState) {
    for picked in &mut report.started {
        if picked.session == session {
            picked.state = state.clone();
        }
    }
}

/// Takes the start of `session` out of `report`, with each of its issues.
fn forget(report: &mut PickupReport, session: SessionId) {
    report.started.retain(|picked| picked.session != session);
}

/// Adds `issues` to `report`, left out because no place was free.
fn over_limit(report: &mut PickupReport, issues: impl IntoIterator<Item = PickupIssue>) {
    for issue in issues {
        report::leave_out(report, issue, LeftOutReason::OverLimit);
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
pub(super) fn issue_source(tracker: &Tracker) -> IssueSource {
    match tracker {
        Tracker::Linear(_) => IssueSource::Linear,
        Tracker::Kaneo(_) => IssueSource::Kaneo,
        Tracker::Gitlab { .. } => IssueSource::Gitlab,
        Tracker::Github { .. } | Tracker::Other => IssueSource::Github,
    }
}

/// The Session's first message: `prompt` and each of `issues` as a chip in its
/// text, as a `#` pick puts one there; an issue without a chip of its own is
/// its page. None holds a title, so a Linear page is cut after the identifier.
fn first_message(prompt: &str, issues: &[LinkedIssue]) -> Message {
    let offset = |text: &str| u32::try_from(text.len()).unwrap_or(u32::MAX);
    let mut message = Message::text(prompt.trim());
    for issue in issues {
        let page = page(&issue.tracker, &issue.url);
        message.text.push(' ');
        let Some(attachment) = crate::integrations::trackers::link(&issue.tracker, page) else {
            message.text.push_str(page);
            continue;
        };
        let start = offset(&message.text);
        message.text.push_str(&attachment.name);
        let range = start..offset(&message.text);
        message.tokens.push(Token { range, attachment });
    }
    message
}

#[cfg(test)]
mod tests {
    use ensemblr_core::attachment::AttachmentKind;
    use ensemblr_core::integrations::{
        LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
    };

    use super::*;

    #[test]
    fn the_first_message_names_each_issue_as_a_chip() {
        let linear = LinearIssueRef {
            organization: LinearOrganizationId::new("org"),
            issue: LinearIssueId::new("issue"),
            identifier: "ENG-1".to_owned(),
            team: LinearTeamId::new("team"),
        };
        let issues = [
            LinkedIssue {
                url: "https://linear.app/acme/issue/ENG-1/a-title".to_owned(),
                tracker: Tracker::Linear(Box::new(linear)),
            },
            LinkedIssue {
                url: "https://example.com/7".to_owned(),
                tracker: Tracker::Other,
            },
            LinkedIssue {
                url: "https://github.com/o/r/issues/2".to_owned(),
                tracker: Tracker::Github {
                    number: 2,
                    id: None,
                },
            },
        ];

        let message = first_message("/build é ", &issues);

        assert_eq!(message.text, "/build é ENG-1 https://example.com/7 #2");
        assert_eq!(message.check(), Ok(()));
        assert!(message.tray.is_empty(), "{message:?}");
        let chips: Vec<_> = message
            .tokens
            .iter()
            .map(|token| {
                let range = token.range.start as usize..token.range.end as usize;
                let page = token.attachment.path.to_str().unwrap();
                (&message.text[range], token.attachment.kind, page)
            })
            .collect();
        assert_eq!(
            chips,
            [
                (
                    "ENG-1",
                    AttachmentKind::LinearIssue,
                    "https://linear.app/acme/issue/ENG-1"
                ),
                (
                    "#2",
                    AttachmentKind::GithubIssue,
                    "https://github.com/o/r/issues/2"
                ),
            ]
        );
    }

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
