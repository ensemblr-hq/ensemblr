//! Repository → Automations' Runs on: what its picker offers, what the line
//! under it says of where this repository's automations run, and the button
//! that line needs.

use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::automations::Held;

use super::card::{Waited, card, waited};
use super::scope::Scope;
use super::{Machine, Off, Runner, UnknownWork, authority, find, fleet_host, joined, said};
use crate::model::Connection;

/// What the line says. The first that applies wins.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PageLine {
    /// No Fleet: automations run on the Machine that holds the repository.
    NoFleet,
    /// The pane's Machine is outside the Fleet, so the default says nothing of
    /// it.
    Outside(String),
    NoneChosen,
    /// The Machine chosen for this repository left the Fleet.
    OwnRemoved,
    Connecting(String),
    Unreachable(String),
    Outdated(String),
    /// These members don't let the runner in.
    TurnedAway {
        machine: String,
        by: Vec<String>,
    },
    /// The runner starts once `from` has finished; `shared` when it is work of
    /// another repository that takes the same issues.
    Stopping {
        to: String,
        from: String,
        shared: bool,
    },
    /// It waits for one that can't be reached.
    StoppingUnreachable {
        waited: Waited,
        shared: bool,
    },
    Asking(String),
    RepositoryUnreadable {
        machine: String,
    },
    UnknownWork(UnknownWork),
    NotCloned {
        machine: String,
        env: EnvironmentId,
    },
    /// The repository `other` takes the same issues and runs elsewhere.
    SameIssues {
        other: String,
        /// What the Machine it runs on is called.
        machine: String,
    },
    /// Without a git remote a repository has no name a choice could hold, and
    /// no other Machine can clone it. `lacking` is the default when it doesn't
    /// have it.
    NoRemote {
        lacking: Option<String>,
    },
    /// It has a Machine of its own; the default is called `default`.
    Own {
        default: Option<String>,
    },
    Follows,
}

impl PageLine {
    /// Whether nothing runs until the user does what the line says.
    pub(crate) const fn stops(&self) -> bool {
        matches!(
            self,
            Self::NoneChosen
                | Self::OwnRemoved
                | Self::Outdated(_)
                | Self::TurnedAway { .. }
                | Self::StoppingUnreachable { .. }
                | Self::RepositoryUnreadable { .. }
                | Self::UnknownWork(_)
                | Self::NotCloned { .. }
                | Self::SameIssues { .. }
                | Self::NoRemote { lacking: Some(_) }
        )
    }
}

/// A Machine the picker offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    /// Its Environment.
    pub(crate) env: EnvironmentId,
    /// Its name.
    pub(crate) name: String,
    /// It is this computer.
    pub(crate) this: bool,
    /// How the connection to it stands.
    pub(crate) contact: Connection,
    /// It has a clone of the repository.
    pub(crate) cloned: bool,
    /// The repository's own choice is this one.
    pub(crate) chosen: bool,
}

/// The picker of where the repository runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picker {
    /// The Machine it runs on; `None` while nothing is chosen.
    pub(crate) shown: Option<String>,
    /// The default Machine, when one is chosen.
    pub(crate) default: Option<(EnvironmentId, String)>,
    /// The repository goes by the default.
    pub(crate) follows: bool,
    /// Nothing can be picked: a repository without a git remote, once the
    /// default it goes by is chosen.
    pub(crate) off: bool,
    /// The Fleet's members, this Machine first.
    pub(crate) offers: Vec<Offer>,
}

impl Picker {
    /// What picking a Machine here moves: this `repository`, or the default
    /// while none is chosen and the repository goes by it.
    ///
    /// # Arguments
    ///
    /// * `repository` - The clone's `origin`; `None` without a git remote.
    pub(crate) fn moves(&self, repository: Option<String>) -> Scope {
        repository
            .filter(|_| self.shown.is_some() || !self.follows)
            .map_or(Scope::Default, |key| Scope::one(key, false))
    }
}

/// The picker and the line; no picker without a Fleet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RunsOn {
    pub(crate) picker: Option<Picker>,
    pub(crate) line: PageLine,
}

/// What Runs on shows for a pane of `pane`.
///
/// # Arguments
///
/// * `pane` - The Environment whose clone the pane shows.
/// * `machines` - Every Environment the app knows.
/// * `runner` - The pane's runner.
/// * `repository` - The clone's `origin`; `None` without a git remote.
pub(crate) fn runs_on(
    pane: EnvironmentId,
    machines: &[Machine],
    runner: &Runner,
    repository: Option<&str>,
) -> RunsOn {
    if authority(pane, machines).is_none() {
        let outside = joined(machines)
            && find(pane, machines).is_some_and(|here| here.key.is_none() && !here.own);
        let line = if outside {
            PageLine::Outside(runner.name.clone())
        } else {
            PageLine::NoFleet
        };
        return RunsOn { picker: None, line };
    }
    let picker = picker(machines, runner, repository);
    let name = runner.name.clone();
    let line = match runner.off {
        Some(Off::NoSelection) if runner.own => PageLine::OwnRemoved,
        Some(Off::NoSelection) => PageLine::NoneChosen,
        Some(Off::Connecting) => PageLine::Connecting(name),
        Some(Off::Unreachable) => PageLine::Unreachable(name),
        Some(Off::NeedsUpdate) => PageLine::Outdated(name),
        _ => line_of(
            pane,
            machines,
            runner,
            repository,
            picker.default.as_ref().map(|(_, name)| name.clone()),
        ),
    };
    RunsOn {
        picker: Some(picker),
        line,
    }
}

/// The picker over `machines` for a repository `runner` runs. No offer is
/// chosen while nothing is selected: the runner is then the pane's own
/// Environment, which nobody picked.
fn picker(machines: &[Machine], runner: &Runner, repository: Option<&str>) -> Picker {
    let fleet = card(machines);
    let shown = (runner.off != Some(Off::NoSelection)).then(|| runner.name.clone());
    let offers = fleet
        .members
        .into_iter()
        .map(|member| Offer {
            env: member.env,
            name: member.name,
            this: member.this,
            contact: member.contact,
            cloned: find(member.env, machines).is_some_and(|machine| machine.checkout.is_some()),
            chosen: runner.own && shown.is_some() && member.env == runner.env,
        })
        .collect();
    Picker {
        default: fleet.selected,
        follows: !runner.own,
        off: repository.is_none() && shown.is_some(),
        shown,
        offers,
    }
}

/// The Machines a pane of `pane` waits for, as its Fleet's word on
/// `repository` lists them.
pub(crate) fn waiting(
    pane: EnvironmentId,
    machines: &[Machine],
    repository: Option<&str>,
) -> Vec<Waited> {
    authority(pane, machines)
        .or_else(|| fleet_host(machines))
        .map_or_else(Vec::new, |host| {
            waited(host, said(host, repository).stopping, machines)
        })
}

/// Whether the work `waited` still owes is another repository's alone: it owes
/// no stop for `repository`, nor, for one that follows, for the default.
fn owes_elsewhere(waited: &Waited, repository: Option<&str>, own: bool) -> bool {
    !waited.scopes.is_empty()
        && !waited.scopes.iter().any(|scope| {
            scope.repository.as_deref() == repository || (!own && scope.repository.is_none())
        })
}

/// The line of a runner that answers.
fn line_of(
    pane: EnvironmentId,
    machines: &[Machine],
    runner: &Runner,
    repository: Option<&str>,
    default: Option<String>,
) -> PageLine {
    let name = runner.name.clone();
    if !runner.turned_away.is_empty() {
        return PageLine::TurnedAway {
            machine: name,
            by: runner.turned_away.clone(),
        };
    }
    if !runner.stopping.is_empty() {
        let waiting = waiting(pane, machines, repository);
        let shared = !waiting.is_empty()
            && waiting
                .iter()
                .all(|waited| owes_elsewhere(waited, repository, runner.own));
        let away = waiting.into_iter().find(|waited| {
            matches!(
                waited.contact,
                Connection::Unreachable | Connection::Incompatible
            )
        });
        return match away {
            Some(waited) => PageLine::StoppingUnreachable { waited, shared },
            None => PageLine::Stopping {
                to: name,
                from: runner.stopping.join(", "),
                shared,
            },
        };
    }
    if runner.held == Some(Held::Unasked) {
        return PageLine::Asking(name);
    }
    if runner.held == Some(Held::RepositoryUnreadable) {
        return PageLine::RepositoryUnreadable { machine: name };
    }
    if let Some(work) = &runner.held_by {
        return PageLine::UnknownWork(work.clone());
    }
    if repository.is_none() {
        let lacking = (runner.off == Some(Off::NoRepository)).then_some(name);
        return PageLine::NoRemote { lacking };
    }
    if runner.off == Some(Off::NoRepository) {
        return PageLine::NotCloned {
            machine: name,
            env: runner.env,
        };
    }
    if let Some(Held::SharedIssues {
        repository: other, ..
    }) = &runner.held
    {
        return PageLine::SameIssues {
            other: other.clone(),
            machine: runner.shares_with.clone().unwrap_or_default(),
        };
    }
    if runner.own {
        return PageLine::Own { default };
    }
    PageLine::Follows
}
