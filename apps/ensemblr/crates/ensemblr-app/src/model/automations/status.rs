//! What stands in a row's way, or how it is doing: one pure function, which
//! picks the case. `strings` words it and the view maps the fix to a handler.
//! The first cause that applies wins.

use ensemblr_client::{
    AutomationList, AutomationRunView, PickedUpState, PickupNotice, PickupReport, PickupRepository,
    RunOutcome,
};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::{IssueSource, LinkTracker};
use ensemblr_core::{AutomationRunId, EnvironmentId, WorkspaceId};

use super::rows::Row;
use crate::model::Connection;
use crate::model::automation_machines::card::Waited;
use crate::model::automation_machines::lack::{Lack, lack, sign_in_command};
use crate::model::automation_machines::{Off, Runner, UnknownWork};
use crate::model::settings::repo::Target;

/// Why the runner can't turn anything on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Away {
    NoMachine,
    Connecting,
    Unreachable,
    Outdated,
    NotCloned,
}

/// Why the runner starts nothing for the whole repository.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Hold {
    RepositoryUnreadable {
        machine: String,
    },
    UnknownWork(UnknownWork),
    /// `repository` takes the same issues and runs on `machine`.
    SharedIssues {
        repository: String,
        machine: String,
    },
    /// These members don't let the runner in.
    TurnedAway {
        machine: String,
        by: Vec<String>,
    },
    /// It ends without the user.
    Passing,
}

/// What stands in the row's way, or how it is doing. `machine` is what the
/// runner is called; a time is a span in milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cause {
    /// Only the file of `workspace` declares it.
    NotMerged {
        workspace: String,
    },
    /// It is off; `blocked` says why the switch can't turn it on.
    Off {
        blocked: Option<(Away, String)>,
    },
    /// What it runs changed since it was turned on.
    Changed {
        command: bool,
    },
    LinksChanged,
    RepositoryChanged(Option<PickupNotice>),
    Away {
        why: Away,
        machine: String,
    },
    /// The runner waits for `machines` to stop.
    Waiting {
        machines: String,
    },
    /// The runner starts nothing, for a reason the Runs on card may say.
    Held(Hold),
    /// The runner isn't signed in to where the issues are.
    SignedOut {
        machine: String,
        tracker: IssueSource,
    },
    /// The CLI that reads `tracker`'s issues isn't installed on the runner.
    CliMissing {
        machine: String,
        tracker: IssueSource,
    },
    /// Nothing is linked to take issues from.
    NoSource,
    /// A link takes nothing.
    Links(PickupNotice),
    UnknownMarker {
        marker: String,
    },
    Failed {
        ago: i64,
        exit: Option<i32>,
        reason: Option<String>,
        /// The newest run and how it stands, which may be under way again.
        run: Option<(AutomationRunId, RunOutcome)>,
    },
    Running {
        span: i64,
    },
    AtLimit {
        active: u32,
        limit: u8,
    },
    /// Something is said of a run that isn't a fix: a notice of the latest one.
    Notice(PickupNotice),
    Ran {
        ago: i64,
        ran: Ran,
        next: Option<i64>,
    },
    NeverRan {
        next: Option<i64>,
    },
    /// The runner's word hasn't come yet.
    Reading,
}

impl Cause {
    /// Whether nothing runs until the user does something about it. Off, not
    /// merged and any wait aren't that, nor is a Machine that can't be reached:
    /// it may still be running automations.
    pub(crate) const fn stops(&self) -> bool {
        matches!(
            self,
            Self::Changed { .. }
                | Self::LinksChanged
                | Self::RepositoryChanged(_)
                | Self::Away {
                    why: Away::NoMachine | Away::Outdated | Away::NotCloned,
                    ..
                }
                | Self::Held(
                    Hold::RepositoryUnreadable { .. }
                        | Hold::UnknownWork(_)
                        | Hold::SharedIssues { .. }
                        | Hold::TurnedAway { .. }
                )
                | Self::SignedOut { .. }
                | Self::CliMissing { .. }
                | Self::NoSource
                | Self::Links(_)
                | Self::UnknownMarker { .. }
        )
    }
}

/// What the latest run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ran {
    Command(RunOutcome),
    /// A pickup run that took `of` issues, and the agents of `started` of them
    /// didn't fail to start.
    Started {
        started: usize,
        of: usize,
    },
    NoneReady,
    ArchiveCheck,
}

/// The fix beside the problem. `Switch` is the row's own switch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fix {
    OpenWorkspace(WorkspaceId),
    Switch,
    /// The picker of the Runs on card, on the same page.
    ChooseMachine,
    GiveUp(Waited),
    NewWorkspace(EnvironmentId),
    Connect(EnvironmentId),
    /// The command that signs the runner in.
    SignIn(String),
    /// Where the runner's forge CLIs are installed.
    Install(EnvironmentId),
    LinkIssues,
    EditInIssues,
    Edit,
    ShowRun,
    RunNow,
}

/// A problem that doesn't stop the row, told under its result.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Aside {
    pub(crate) cause: Cause,
    pub(crate) fix: Option<Fix>,
}

/// What a row says and offers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Status {
    pub(crate) cause: Cause,
    pub(crate) fix: Option<Fix>,
    pub(crate) also: Option<Aside>,
}

/// Where a row is shown from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'a> {
    /// The Machine that would run it.
    pub(crate) runner: &'a Runner,
    /// The runner's own list; `None` while the rows come from another
    /// Machine's, whose states say nothing of the runner.
    pub(crate) list: Option<&'a AutomationList>,
    /// The Machines the runner waits for.
    pub(crate) waiting: &'a [Waited],
    /// The Sessions its pickups have at work.
    pub(crate) at_work: u32,
    /// The host of the repository's forge on the runner.
    pub(crate) forge_host: Option<&'a str>,
    /// The Workspace whose file the rows read.
    pub(crate) workspace: Option<&'a Target>,
}

impl Status {
    /// `cause` with `fix`, and nothing told under it.
    const fn of(cause: Cause, fix: Option<Fix>) -> Self {
        Self {
            cause,
            fix,
            also: None,
        }
    }
}

/// What stands in `row`'s way on `place`, or how it is doing.
///
/// # Arguments
///
/// * `row` - The row.
/// * `place` - Where it would run, and what is known there.
/// * `now` - Milliseconds since the Unix epoch.
pub(crate) fn status(row: &Row<'_>, place: &Place<'_>, now: i64) -> Status {
    let Some(view) = row.view else {
        return not_merged(place);
    };
    let Some(list) = place.list else {
        return place.away().map_or_else(
            || Status::of(Cause::Reading, None),
            |(why, machine)| Status::of(Cause::Away { why, machine }, place.away_fix(why)),
        );
    };
    match view.state {
        AutomationState::Off => off(place),
        AutomationState::Changed => {
            let command = matches!(view.action, Action::Command { .. });
            Status::of(Cause::Changed { command }, Some(Fix::Switch))
        }
        AutomationState::LinksChanged => Status::of(Cause::LinksChanged, Some(Fix::Switch)),
        AutomationState::RepositoryChanged => {
            let notice = view
                .pickup
                .iter()
                .flat_map(|status| &status.notices)
                .find(|notice| matches!(notice, PickupNotice::RepositoryChanged { .. }));
            Status::of(Cause::RepositoryChanged(notice.cloned()), Some(Fix::Switch))
        }
        AutomationState::On | AutomationState::Failing => on(row, list, place, now),
    }
}

/// The status of a block only the file declares.
fn not_merged(place: &Place<'_>) -> Status {
    let workspace = place.workspace;
    Status::of(
        Cause::NotMerged {
            workspace: workspace
                .map(|target| target.name.clone())
                .unwrap_or_default(),
        },
        workspace.map(|target| Fix::OpenWorkspace(target.id)),
    )
}

/// The status of an automation the user hasn't turned on.
fn off(place: &Place<'_>) -> Status {
    match place.away() {
        None => Status::of(Cause::Off { blocked: None }, Some(Fix::Switch)),
        Some((why, machine)) => Status::of(
            Cause::Off {
                blocked: Some((why, machine)),
            },
            place.away_fix(why),
        ),
    }
}

/// The status of an automation that is on.
fn on(row: &Row<'_>, list: &AutomationList, place: &Place<'_>, now: i64) -> Status {
    if let Some(status) = held(place) {
        return status;
    }
    let mut aside = None;
    if row.pickup() {
        match source(row, list, place) {
            Source::Stops(status) => return status,
            Source::Works(also) => aside = also,
        }
    }
    let result = latest(row, place, now);
    Status {
        also: aside,
        ..result
    }
}

/// The cause the runner itself is, for a row that is on.
fn held(place: &Place<'_>) -> Option<Status> {
    let runner = place.runner;
    if let Some((why, machine)) = place.away()
        && why != Away::NotCloned
    {
        return Some(Status::of(
            Cause::Away { why, machine },
            place.away_fix(why),
        ));
    }
    if !runner.stopping.is_empty() {
        let give_up = place
            .waiting
            .iter()
            .find(|waited| {
                matches!(
                    waited.contact,
                    Connection::Unreachable | Connection::Incompatible
                )
            })
            .cloned()
            .map(Fix::GiveUp);
        let machines = runner.stopping.join(", ");
        return Some(Status::of(Cause::Waiting { machines }, give_up));
    }
    if let Some(hold) = hold_of(runner) {
        return Some(Status::of(Cause::Held(hold), None));
    }
    let (why, machine) = place.away()?;
    Some(Status::of(
        Cause::Away { why, machine },
        place.away_fix(why),
    ))
}

/// Why `runner` starts nothing for the repository; `None` when no hold says so.
fn hold_of(runner: &Runner) -> Option<Hold> {
    if !runner.turned_away.is_empty() {
        return Some(Hold::TurnedAway {
            machine: runner.name.clone(),
            by: runner.turned_away.clone(),
        });
    }
    match (&runner.held, &runner.held_by) {
        (Some(Held::RepositoryUnreadable), _) => Some(Hold::RepositoryUnreadable {
            machine: runner.name.clone(),
        }),
        (_, Some(work)) => Some(Hold::UnknownWork(work.clone())),
        (Some(Held::SharedIssues { repository, .. }), _) => Some(Hold::SharedIssues {
            repository: repository
                .rsplit('/')
                .next()
                .unwrap_or(repository)
                .to_owned(),
            machine: runner.shares_with.clone().unwrap_or_default(),
        }),
        (
            Some(Held::TurnedAway { .. } | Held::Unasked | Held::Leaving | Held::Elsewhere { .. }),
            _,
        ) => Some(Hold::Passing),
        _ => None,
    }
}

/// Whether a pickup has a source left to take issues from.
enum Source {
    Stops(Status),
    Works(Option<Aside>),
}

/// What the pickup's notices and links say of where its issues come from.
fn source(row: &Row<'_>, list: &AutomationList, place: &Place<'_>) -> Source {
    let notices: &[PickupNotice] = row
        .view
        .and_then(|view| view.pickup.as_ref())
        .map_or(&[], |status| &status.notices);
    let lacking = lack(notices, place.forge_host).map(|lack| {
        let machine = place.runner.name.clone();
        match lack {
            Lack::Tracker(tracker) => (
                Cause::SignedOut { machine, tracker },
                Fix::Connect(place.runner.env),
            ),
            Lack::Forge { source, host } => (
                Cause::SignedOut {
                    machine,
                    tracker: source,
                },
                Fix::SignIn(sign_in_command(source, host.as_deref())),
            ),
            Lack::Cli(tracker) => (
                Cause::CliMissing { machine, tracker },
                Fix::Install(place.runner.env),
            ),
        }
    });
    let broken = notices
        .iter()
        .find(|notice| {
            matches!(
                notice,
                PickupNotice::LinksUnreadable { .. }
                    | PickupNotice::Ambiguous { .. }
                    | PickupNotice::UnknownLink { .. }
            )
        })
        .map(|notice| (Cause::Links(notice.clone()), Fix::EditInIssues));
    let marker = notices.iter().find_map(|notice| match notice {
        PickupNotice::UnknownMarker { marker, .. } => Some(marker.clone()),
        _ => None,
    });
    if !has_source(list, notices) {
        let (cause, fix) = lacking
            .or(broken)
            .unwrap_or((Cause::NoSource, Fix::LinkIssues));
        return Source::Stops(Status::of(cause, Some(fix)));
    }
    if let Some(marker) = marker {
        return Source::Stops(Status::of(Cause::UnknownMarker { marker }, Some(Fix::Edit)));
    }
    let also = lacking
        .or(broken)
        .map(|(cause, fix)| Aside {
            cause,
            fix: Some(fix),
        })
        .or_else(|| {
            notices
                .iter()
                .find(|notice| {
                    !matches!(
                        notice,
                        PickupNotice::NotConnected { .. } | PickupNotice::RepositoryChanged { .. }
                    )
                })
                .map(|notice| Aside {
                    cause: Cause::Notice(notice.clone()),
                    fix: None,
                })
        });
    Source::Works(also)
}

/// Whether some tracker or the forge has issues to give: a linked project that
/// was found on an account that is signed in, or a repository whose forge
/// reads. A repository not worked out yet counts as one that does.
fn has_source(list: &AutomationList, notices: &[PickupNotice]) -> bool {
    use ensemblr_client::integrations::LinkState;

    let refused = |source: IssueSource| {
        notices.iter().any(|notice| {
            matches!(
                notice,
                PickupNotice::NotConnected { tracker } | PickupNotice::LinksUnreadable { tracker }
                    if *tracker == source
            )
        })
    };
    let linked = list.links.iter().any(|links| {
        let source = match links.tracker {
            LinkTracker::Linear => IssueSource::Linear,
            LinkTracker::Kaneo => IssueSource::Kaneo,
        };
        !refused(source)
            && links
                .rows
                .as_ref()
                .is_some_and(|rows| rows.iter().any(|row| matches!(row.state, LinkState::Found)))
    });
    let forge_refused = notices.iter().any(|notice| {
        matches!(
            notice,
            PickupNotice::ForgeUnknown
                | PickupNotice::NotConnected {
                    tracker: IssueSource::Github | IssueSource::Gitlab
                }
                | PickupNotice::Unread {
                    tracker: IssueSource::Github | IssueSource::Gitlab,
                    ..
                }
        )
    });
    let forge = !forge_refused
        && !matches!(
            list.repository,
            Some(PickupRepository::Read { name: None } | PickupRepository::Unknown { .. })
        );
    linked || forge
}

/// The status of a row by its latest run and what it has at work.
fn latest(row: &Row<'_>, place: &Place<'_>, now: i64) -> Status {
    let Some(view) = row.view else {
        return Status::of(Cause::Reading, None);
    };
    let next = view.next_due_at.map(|due| due - now);
    let run = view.latest.as_ref();
    let at = run.map(|run| run.ended_at.or(run.started_at).unwrap_or(run.queued_at));
    if view.state == AutomationState::Failing {
        let cause = Cause::Failed {
            ago: at.map_or(0, |at| now - at),
            exit: run.and_then(|run| run.exit_code),
            reason: run.and_then(|run| run.reason.clone()),
            run: run.map(|run| (run.id, run.outcome)),
        };
        return Status::of(cause, Some(Fix::ShowRun));
    }
    if let Some(run) = run.filter(|run| !run.outcome.ended()) {
        let span = now - run.started_at.unwrap_or(run.queued_at);
        return Status::of(Cause::Running { span }, None);
    }
    let limit = view.pickup.as_ref().map(|status| status.limit.get());
    if let Some(limit) = limit
        && place.at_work >= u32::from(limit)
    {
        let cause = Cause::AtLimit {
            active: place.at_work,
            limit,
        };
        return Status::of(cause, None);
    }
    let (Some(run), Some(at)) = (run, at) else {
        return Status::of(Cause::NeverRan { next }, Some(Fix::RunNow));
    };
    let cause = Cause::Ran {
        ago: now - at,
        ran: ran_of(run),
        next,
    };
    Status::of(cause, Some(Fix::RunNow))
}

/// How `run` ended, told at `now` without saying when the next one is; `None`
/// while it runs.
pub(crate) fn last_known(run: &AutomationRunView, now: i64) -> Option<Cause> {
    if !run.outcome.ended() {
        return None;
    }
    let ago = now - run.ended_at.or(run.started_at).unwrap_or(run.queued_at);
    let failed = matches!(
        run.outcome,
        RunOutcome::Failed | RunOutcome::TimedOut | RunOutcome::FetchFailed
    );
    Some(if failed {
        Cause::Failed {
            ago,
            exit: run.exit_code,
            reason: run.reason.clone(),
            run: Some((run.id, run.outcome)),
        }
    } else {
        Cause::Ran {
            ago,
            ran: ran_of(run),
            next: None,
        }
    })
}

/// What `run` did.
pub(crate) fn ran_of(run: &AutomationRunView) -> Ran {
    match &run.pickup {
        Some(_)
            if run.outcome == RunOutcome::Succeeded
                && run.reason.as_deref() == Some(ensemblr_client::ARCHIVE_CHECK_REASON) =>
        {
            Ran::ArchiveCheck
        }
        Some(report) if run.outcome == RunOutcome::Succeeded => match report.started.len() {
            0 => Ran::NoneReady,
            of => Ran::Started {
                started: begun(report),
                of,
            },
        },
        _ => Ran::Command(run.outcome),
    }
}

/// How many of the issues `report` took have an agent that started, or still
/// is starting.
pub(crate) fn begun(report: &PickupReport) -> usize {
    report
        .started
        .iter()
        .filter(|picked| !matches!(picked.state, PickedUpState::NotStarted { .. }))
        .count()
}

impl Place<'_> {
    /// Why the runner can't turn anything on now, and what it is called.
    fn away(&self) -> Option<(Away, String)> {
        let why = match self.runner.off? {
            Off::NoSelection => Away::NoMachine,
            Off::Connecting => Away::Connecting,
            Off::Unreachable => Away::Unreachable,
            Off::NeedsUpdate => Away::Outdated,
            Off::NoRepository => Away::NotCloned,
        };
        Some((why, self.runner.name.clone()))
    }

    /// What fixes the runner being away for `why`.
    fn away_fix(&self, why: Away) -> Option<Fix> {
        match why {
            Away::NoMachine => Some(Fix::ChooseMachine),
            Away::NotCloned => Some(Fix::NewWorkspace(self.runner.env)),
            Away::Connecting | Away::Unreachable | Away::Outdated => None,
        }
    }
}

#[cfg(test)]
mod tests;
