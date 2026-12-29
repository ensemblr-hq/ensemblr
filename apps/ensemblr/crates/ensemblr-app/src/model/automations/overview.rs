//! Every repository that declares an automation, across the Machines, as You →
//! Automations lists it and the notices watch it (ADR 0317). Each automation's
//! word comes from [`status`], judged where the repository's own Machine runs
//! it, else where the default does. Plain data; no GPUI, no I/O.

use ensemblr_client::{AutomationList, AutomationView};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};

use super::rows::rows;
use super::status::{Away, Cause, Place, last_known, status};
use crate::model::automation_machines::page::waiting;
use crate::model::automation_machines::{Machine, Off, Runner, find, runner};

/// One repository as the app finds it across Machines.
#[derive(Debug, Clone)]
pub(crate) struct Group<'a> {
    /// Its `origin`, normalised; `None` for a clone with none.
    pub(crate) key: Option<String>,
    /// The Environment whose clone stands for it.
    pub(crate) pane: EnvironmentId,
    /// Every Machine, as the pane of that clone sees it.
    pub(crate) machines: Vec<Machine>,
    /// What each clone of it last said it declares.
    pub(crate) lists: Vec<Listed<'a>>,
}

/// What one clone's Environment last said of it.
#[derive(Debug, Clone)]
pub(crate) struct Listed<'a> {
    pub(crate) env: EnvironmentId,
    /// What the Project is called there.
    pub(crate) name: String,
    pub(crate) list: &'a AutomationList,
    /// The pickup Sessions at work there.
    pub(crate) at_work: usize,
}

/// What a repository does now, the worst first.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Now {
    CantRun(Cause),
    Failing,
    AtWork(usize),
    Off,
    Idle,
}

/// How one automation stands, for the notices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Working,
    CantRun,
    Failing,
    Off,
    /// Its Machine is away, being dialed or asking: nothing is known.
    Unheard,
}

/// One automation of a repository, on the Machine that would run it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Watched {
    pub(crate) name: AutomationName,
    pub(crate) cause: Cause,
    pub(crate) standing: Standing,
    /// It is merged, on nowhere and its switch works.
    pub(crate) ready: bool,
}

/// One repository's line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Repository {
    pub(crate) name: String,
    /// Its `origin`, normalised; `None` for a clone with none.
    pub(crate) key: Option<String>,
    /// The Environment and Project whose page the line opens.
    pub(crate) env: EnvironmentId,
    pub(crate) project: ProjectId,
    /// What its Machine is called; empty while none is chosen.
    pub(crate) runs_on: String,
    /// The Environment that Machine runs it on.
    pub(crate) runner: EnvironmentId,
    pub(crate) now: Now,
    /// What the newest finished run did.
    pub(crate) latest: Option<Cause>,
    pub(crate) automations: Vec<Watched>,
}

/// The lines of You → Automations.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Overview {
    /// By name, then Machine.
    pub(crate) repositories: Vec<Repository>,
    /// The Machines that can't be reached, by name.
    pub(crate) unreachable: Vec<String>,
    /// Some Machine that answers hasn't said what it declares.
    pub(crate) reading: bool,
}

/// The lines of `group` at `now`, milliseconds since the Unix epoch: one per
/// clone that declares an automation on the Machine that runs it, else on the
/// first Machine that has one; none when no clone declares one.
pub(crate) fn repositories(group: &Group<'_>, now: i64) -> Vec<Repository> {
    let declaring = || {
        group
            .lists
            .iter()
            .filter(|listed| !listed.list.automations.is_empty())
    };
    let Some(first) = declaring().next() else {
        return Vec::new();
    };
    let runner = runner(group.pane, &group.machines, group.key.as_deref());
    let there = declaring().any(|listed| listed.env == runner.env);
    let shown = if there { runner.env } else { first.env };
    declaring()
        .filter(|listed| listed.env == shown)
        .map(|listed| line(group, &runner, listed, now))
        .collect()
}

/// The line that `listed` gives of `group`, judged where `runner` is, at `now`.
fn line(group: &Group<'_>, runner: &Runner, listed: &Listed<'_>, now: i64) -> Repository {
    let there = listed.env == runner.env;
    let list = listed.list;
    let (machines, key) = (&group.machines, group.key.as_deref());
    let waiting = waiting(group.pane, machines, key);
    let forge_host = find(runner.env, machines)
        .and_then(|machine| machine.checkout.as_ref())
        .and_then(|checkout| checkout.forge_host.as_deref());
    let pickups = if there { listed.at_work } else { 0 };
    let place = Place {
        runner,
        list: there.then_some(list),
        waiting: &waiting,
        at_work: u32::try_from(pickups).unwrap_or(u32::MAX),
        forge_host,
        workspace: None,
    };
    let automations: Vec<Watched> = rows(list, None)
        .iter()
        .map(|row| {
            let cause = status(row, &place, now).cause;
            let wanted = group.lists.iter().any(|listed| {
                listed
                    .list
                    .automations
                    .iter()
                    .any(|view| view.name == row.name && view.state != AutomationState::Off)
            });
            watched(runner, row.name, cause, wanted)
        })
        .collect();
    let at_work = if there { at_work(list, pickups) } else { 0 };
    Repository {
        name: listed.name.clone(),
        key: group.key.clone(),
        env: listed.env,
        project: list.project,
        runs_on: runs_on(runner),
        runner: runner.env,
        now: now_of(&automations, at_work),
        latest: latest(list, now),
        automations,
    }
}

/// What the runner is called, or nothing while no Machine is chosen.
fn runs_on(runner: &Runner) -> String {
    match runner.held {
        Some(Held::NoSelection) => String::new(),
        _ => runner.name.clone(),
    }
}

/// The automation `name` with how it stands on `runner`: `wanted` when some
/// Machine has it turned on.
fn watched(runner: &Runner, name: AutomationName, cause: Cause, wanted: bool) -> Watched {
    let standing = match standing(runner, &cause) {
        Standing::CantRun if !wanted => Standing::Off,
        standing => standing,
    };
    let ready = !wanted
        && !unheard(runner)
        && !held_for_the_user(runner)
        && matches!(cause, Cause::Off { blocked: None });
    Watched {
        name,
        cause,
        standing,
        ready,
    }
}

/// Whether `runner` says nothing of its automations for now: it is away, being
/// dialed, outdated, asking its Fleet, leaving it, or waiting for another
/// Machine.
fn unheard(runner: &Runner) -> bool {
    matches!(
        runner.off,
        Some(Off::Connecting | Off::Unreachable | Off::NeedsUpdate)
    ) || !runner.stopping.is_empty()
        || matches!(
            runner.held,
            Some(Held::Unasked | Held::Leaving | Held::WaitingFor { .. } | Held::Elsewhere { .. })
        )
}

/// Whether `runner` starts nothing until the user does something.
fn held_for_the_user(runner: &Runner) -> bool {
    !runner.turned_away.is_empty()
        || matches!(
            runner.held,
            Some(Held::TurnedAway { .. } | Held::SharedIssues { .. } | Held::RepositoryUnreadable)
        )
}

/// What `cause` means for a notice. The runner is judged first: whatever a
/// cached row says, one that says nothing is [`Standing::Unheard`]. A hold that
/// is left after that lasts until the user acts.
fn standing(runner: &Runner, cause: &Cause) -> Standing {
    if unheard(runner) {
        return Standing::Unheard;
    }
    match cause {
        Cause::Away {
            why: Away::NoMachine | Away::NotCloned,
            ..
        }
        | Cause::Held(_)
        | Cause::Changed { .. }
        | Cause::LinksChanged
        | Cause::RepositoryChanged(_)
        | Cause::SignedOut { .. }
        | Cause::CliMissing { .. }
        | Cause::NoSource
        | Cause::Links(_)
        | Cause::UnknownMarker { .. } => Standing::CantRun,
        Cause::Failed { .. } => Standing::Failing,
        Cause::Off {
            blocked: Some((Away::Connecting | Away::Unreachable | Away::Outdated, _)),
        }
        | Cause::Away { .. }
        | Cause::Waiting { .. }
        | Cause::Reading => Standing::Unheard,
        Cause::Off { .. } | Cause::NotMerged { .. } => Standing::Off,
        Cause::Running { .. }
        | Cause::AtLimit { .. }
        | Cause::Notice(_)
        | Cause::Ran { .. }
        | Cause::NeverRan { .. } => Standing::Working,
    }
}

/// The `pickups` Sessions and the commands `list` has at work.
fn at_work(list: &AutomationList, pickups: usize) -> usize {
    let commands = list
        .automations
        .iter()
        .filter(|view| matches!(view.action, Action::Command { .. }))
        .filter(|view| view.latest.as_ref().is_some_and(|run| !run.outcome.ended()))
        .count();
    pickups.saturating_add(commands)
}

/// What the repository does now: the cause of the automation worst off, with
/// the ones turned off counted only when all of them are.
fn now_of(automations: &[Watched], at_work: usize) -> Now {
    let all_off = automations
        .iter()
        .all(|one| matches!(one.cause, Cause::Off { .. }));
    let counted = || {
        automations
            .iter()
            .filter(|one| all_off || !matches!(one.cause, Cause::Off { .. }))
    };
    if let Some(cause) = counted().find_map(|one| stops(&one.cause)) {
        Now::CantRun(cause)
    } else if counted().any(|one| one.standing == Standing::Failing) {
        Now::Failing
    } else if at_work > 0 {
        Now::AtWork(at_work)
    } else if all_off {
        Now::Off
    } else {
        Now::Idle
    }
}

/// Why nothing runs, when `cause` says so.
fn stops(cause: &Cause) -> Option<Cause> {
    match cause {
        Cause::Off {
            blocked: Some((why, machine)),
        } => Some(Cause::Away {
            why: *why,
            machine: machine.clone(),
        }),
        Cause::Away { .. }
        | Cause::Waiting { .. }
        | Cause::Held(_)
        | Cause::Changed { .. }
        | Cause::LinksChanged
        | Cause::RepositoryChanged(_)
        | Cause::SignedOut { .. }
        | Cause::CliMissing { .. }
        | Cause::NoSource
        | Cause::Links(_)
        | Cause::UnknownMarker { .. } => Some(cause.clone()),
        _ => None,
    }
}

/// What the newest finished run among `list`'s automations did.
fn latest(list: &AutomationList, now: i64) -> Option<Cause> {
    let run = list
        .automations
        .iter()
        .filter_map(|view: &AutomationView| view.latest.as_ref())
        .filter(|run| run.outcome.ended())
        .max_by_key(|run| run.ended_at.or(run.started_at).unwrap_or(run.queued_at))?;
    last_known(run, now)
}

#[cfg(test)]
mod tests;
