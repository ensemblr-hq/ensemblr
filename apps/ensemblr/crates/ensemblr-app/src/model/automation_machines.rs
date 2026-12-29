//! Which Machine runs automations, as the app shows it (ADR 0276): the
//! runner whose automations a Repository pane shows and the line under its
//! Runs on ([`page`]). The default Machine's card is in [`card`], each
//! Machine's limit in [`limits`], what a runner lacks in [`lack`], and what the
//! choosing dialog offers is in [`choice`]. Plain data; no GPUI, no I/O.

pub(crate) mod card;
pub(crate) mod choice;
pub(crate) mod lack;
pub(crate) mod limits;
pub(crate) mod page;
pub(crate) mod scope;

use ensemblr_client::{AutomationHost, MachineRef, Stopping};
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::{EnvironmentId, ProjectId};

use super::Connection;

/// A Machine's clone of the repository a pane shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checkout {
    /// The Project there.
    pub(crate) project: ProjectId,
    /// Its forge's host, when it has a forge.
    pub(crate) forge_host: Option<String>,
}

/// One Environment as a Repository pane sees it.
#[derive(Debug, Clone)]
pub(crate) struct Machine {
    /// Its id.
    pub(crate) env: EnvironmentId,
    /// Its name in the Fleet, which every member uses for it; outside one,
    /// what the app's lists call it.
    pub(crate) name: String,
    /// It is the computer the app runs on.
    pub(crate) own: bool,
    /// Its key, when this Machine's Fleet lists it as a member.
    pub(crate) key: Option<MachineKey>,
    /// How the connection to it stands.
    pub(crate) contact: Connection,
    /// What it last said of who runs automations.
    pub(crate) host: Option<AutomationHost>,
    /// Its clone of the pane's repository.
    pub(crate) checkout: Option<Checkout>,
}

impl Machine {
    /// Whether it is this computer, called by its Fleet name: that name alone
    /// doesn't say so, so a view tags it.
    pub(crate) fn is_this_member(&self) -> bool {
        self.own && self.key.is_some()
    }
}

/// Why the switches of the runner's automations are held off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Off {
    /// The Fleet has no Machine selected.
    NoSelection,
    /// The runner is being dialed.
    Connecting,
    /// The runner can't be reached.
    Unreachable,
    /// The runner runs another Ensemblr version.
    NeedsUpdate,
    /// The runner has no clone of the repository.
    NoRepository,
}

/// The Environment that would run a pane's automations: the selected Machine
/// when the pane's Environment is in a Fleet, else the pane's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Runner {
    /// The Environment.
    pub(crate) env: EnvironmentId,
    /// What it is called, in a sentence.
    pub(crate) name: String,
    /// Its clone of the repository.
    pub(crate) project: Option<ProjectId>,
    /// Why nothing can be turned on there now.
    pub(crate) off: Option<Off>,
    /// Why it starts nothing now, as it says itself.
    pub(crate) held: Option<Held>,
    /// What the Machine is called that runs a repository with the same issues,
    /// while that holds this runner.
    pub(crate) shares_with: Option<String>,
    /// The unknown work that holds this runner.
    pub(crate) held_by: Option<UnknownWork>,
    /// The names of the members that haven't stopped.
    pub(crate) stopping: Vec<String>,
    /// The names of the members that don't let it in.
    pub(crate) turned_away: Vec<String>,
    /// The repository has a Machine of its own, so the default doesn't move it.
    pub(crate) own: bool,
}

/// What one Environment says of one repository.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Said<'a> {
    /// The Machine that runs it.
    pub(crate) selected: Option<&'a MachineRef>,
    /// It has a Machine of its own.
    pub(crate) own: bool,
    /// The Machines it waits for, those of another repository included.
    pub(crate) stopping: &'a [Stopping],
    /// Why the Environment starts nothing for it.
    pub(crate) held: Option<&'a Held>,
}

/// What `host` says of `repository`: its own row when it lists one, else what
/// it says of the default.
///
/// # Arguments
///
/// * `host` - What the Environment says.
/// * `repository` - The repository's `origin`; `None` without a git remote.
pub(crate) fn said<'a>(host: &'a AutomationHost, repository: Option<&str>) -> Said<'a> {
    let row = repository.and_then(|key| host.repositories.iter().find(|row| row.repository == key));
    row.map_or(
        Said {
            selected: host.selected.as_ref(),
            own: false,
            stopping: &host.stopping,
            held: host.held.as_ref(),
        },
        |row| Said {
            selected: row.selected.as_ref(),
            own: !row.follows,
            stopping: &row.stopping,
            held: row.held.as_ref(),
        },
    )
}

/// The Machine `env` among `machines`.
pub(crate) fn find(env: EnvironmentId, machines: &[Machine]) -> Option<&Machine> {
    machines.iter().find(|machine| machine.env == env)
}

/// Whether `machine` is in a Fleet: as it says itself, else as this
/// Machine's Fleet lists it.
fn in_fleet(machine: &Machine) -> bool {
    machine
        .host
        .as_ref()
        .map_or(machine.key.is_some(), |host| host.fleet)
}

/// Whether this Machine is in a Fleet.
pub(crate) fn joined(machines: &[Machine]) -> bool {
    machines
        .iter()
        .any(|machine| machine.own && machine.key.is_some())
}

/// What this Machine's Fleet says of the selection: this Machine's own word
/// while it answers, else a member's that answers, else the last one heard.
pub(crate) fn fleet_host(machines: &[Machine]) -> Option<&AutomationHost> {
    let hosts = |ready: bool| {
        machines
            .iter()
            .filter(move |machine| machine.key.is_some())
            .filter(move |machine| !ready || machine.contact == Connection::Ready)
            .filter_map(|machine| machine.host.as_ref())
            .filter(|host| host.fleet)
    };
    let own = machines
        .iter()
        .find(|machine| machine.own && machine.key.is_some())
        .filter(|machine| machine.contact == Connection::Ready)
        .and_then(|machine| machine.host.as_ref())
        .filter(|host| host.fleet);
    own.or_else(|| hosts(true).next())
        .or_else(|| hosts(false).next())
}

/// The word of the Fleet `pane` is in. `None` when `pane` is in no Fleet.
///
/// The pane's own word counts while it answers. Once it doesn't, a member of
/// this Machine's Fleet is spoken for by the Fleet's members that do; a
/// Machine outside it keeps the last word it said.
pub(crate) fn authority(pane: EnvironmentId, machines: &[Machine]) -> Option<&AutomationHost> {
    let machine = find(pane, machines)?;
    if !in_fleet(machine) {
        return None;
    }
    let answering = machine.contact == Connection::Ready;
    let own = machine.host.as_ref();
    let fleets = || fleet_host(machines).filter(|_| answering || machine.key.is_some());
    own.filter(|_| answering).or_else(fleets).or(own)
}

/// Whether a Machine that answers is saying `word`: nothing is changed on the
/// word of one that doesn't.
fn is_said(word: &AutomationHost, machines: &[Machine]) -> bool {
    machines.iter().any(|machine| {
        machine.contact == Connection::Ready
            && machine
                .host
                .as_ref()
                .is_some_and(|said| std::ptr::eq(said, word))
    })
}

/// Why nothing can be turned on at a Machine reached like `contact`.
const fn off_of(contact: Connection) -> Option<Off> {
    match contact {
        Connection::Ready => None,
        Connection::Connecting => Some(Off::Connecting),
        Connection::Unreachable => Some(Off::Unreachable),
        Connection::Incompatible => Some(Off::NeedsUpdate),
    }
}

/// The names in `stopping`.
fn names(stopping: &[Stopping]) -> Vec<String> {
    stopping
        .iter()
        .map(|stopping| stopping.machine.name.clone())
        .collect()
}

/// The Environment that would run the automations of a pane of `pane`.
///
/// # Arguments
///
/// * `pane` - The Environment whose clone the pane shows.
/// * `machines` - Every Environment the app knows, duplicates left out.
/// * `repository` - The clone's `origin`; `None` without a git remote.
///
/// # Returns
///
/// The runner; the pane's own Environment, held off, while its Fleet has
/// none selected for the repository.
pub(crate) fn runner(
    pane: EnvironmentId,
    machines: &[Machine],
    repository: Option<&str>,
) -> Runner {
    let here = find(pane, machines);
    let held = |machine: Option<&Machine>| {
        machine
            .and_then(|machine| machine.host.as_ref())
            .and_then(|host| said(host, repository).held.cloned())
    };
    let mut runner = Runner {
        env: pane,
        name: here.map(|machine| machine.name.clone()).unwrap_or_default(),
        project: here
            .and_then(|machine| machine.checkout.as_ref())
            .map(|checkout| checkout.project),
        off: here.and_then(|machine| off_of(machine.contact)),
        held: held(here),
        shares_with: shares_with(held(here).as_ref(), machines),
        held_by: unknown_work(held(here).as_ref(), machines),
        stopping: Vec::new(),
        turned_away: Vec::new(),
        own: false,
    };
    let Some(host) = authority(pane, machines) else {
        return runner;
    };
    let word = said(host, repository);
    runner.stopping = names(word.stopping);
    runner.own = word.own;
    let Some(selected) = word.selected else {
        runner.off = Some(Off::NoSelection);
        runner.held = Some(Held::NoSelection);
        return runner;
    };
    let there = find(selected.environment, machines);
    let checkout = there.and_then(|machine| machine.checkout.as_ref());
    let contact = there.map_or(Connection::Connecting, |machine| machine.contact);
    let stale = (!is_said(host, machines)).then_some(Off::Connecting);
    Runner {
        env: selected.environment,
        name: selected.name.clone(),
        project: checkout.map(|checkout| checkout.project),
        off: off_of(contact)
            .or_else(|| checkout.is_none().then_some(Off::NoRepository))
            .or(stale),
        held: held(there),
        shares_with: shares_with(held(there).as_ref(), machines),
        held_by: unknown_work(held(there).as_ref(), machines),
        stopping: runner.stopping,
        turned_away: there.map(turned_away).unwrap_or_default(),
        own: runner.own,
    }
}

/// The names of the members that `machine` says don't let it in (ADR 0279).
pub(crate) fn turned_away(machine: &Machine) -> Vec<String> {
    machine.host.as_ref().map_or_else(Vec::new, |host| {
        host.turned_away
            .iter()
            .map(|machine| machine.name.clone())
            .collect()
    })
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

/// Work from a pickup that can't be told by its issues, and so holds others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownWork {
    /// The Fleet name of the Machine that has it.
    pub(crate) machine: String,
    /// The Workspace it is in.
    pub(crate) workspace: String,
}

/// What `machines` call the member `key`, or its key when none has a name for it.
fn name_of(key: MachineKey, machines: &[Machine]) -> String {
    machines
        .iter()
        .find(|known| known.key == Some(key))
        .map_or_else(|| key.to_string(), |known| known.name.clone())
}

/// The name among `machines` of the Machine that a shared-issues hold in `held`
/// is about; `None` for any other hold.
fn shares_with(held: Option<&Held>, machines: &[Machine]) -> Option<String> {
    match held? {
        Held::SharedIssues { machine, .. } => Some(name_of(*machine, machines)),
        _ => None,
    }
}

/// Resolves the Machine named by an unknown-work hold in `held` against
/// `machines`, returning its Fleet name, or its key when no name is known, with
/// the Workspace.
fn unknown_work(held: Option<&Held>, machines: &[Machine]) -> Option<UnknownWork> {
    let Held::SharedIssues {
        repository: workspace,
        machine,
        from,
    } = held?
    else {
        return None;
    };
    if !from.is_unknown() {
        return None;
    }
    Some(UnknownWork {
        machine: name_of(*machine, machines),
        workspace: workspace.clone(),
    })
}
