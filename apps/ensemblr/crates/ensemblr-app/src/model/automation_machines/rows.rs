//! One row per Machine, each with one state: the first of design order that
//! holds (ADR 0276).

use ensemblr_client::integrations::SourceProblem;
use ensemblr_client::{AutomationHost, AutomationList, PickupNotice};
use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::IssueSource;

use super::{Connection, Machine, Off, authority, find, joined};

/// The one state a row's pill says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// Another Ensemblr version.
    NeedsUpdate,
    /// Unreachable; `stops` when automations wait for it.
    Unreachable {
        /// Something doesn't run while it is away.
        stops: bool,
    },
    /// Being dialed.
    Connecting,
    /// The selected Machine lacks the repository.
    NoRepository,
    /// It finishes its work before another Machine takes over.
    Stopping,
    /// Selected, and waiting for another Machine: to stop, or to let it in.
    Waiting,
    /// Selected, and not yet asked its Fleet.
    Checking,
    /// An automation changed since it was turned on.
    Changed,
    /// An automation is failing.
    Failing,
    /// One or more are on.
    On,
    /// All are off.
    Off,
}

/// The sentence under a row's name. A row that waits or stops has none: the
/// line over the rows says who waits for whom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Line {
    /// It can still run what was turned on there.
    Older,
    /// This computer can't reach it; it may still be running automations.
    Unreached,
    /// These members don't let it in, so it starts nothing (ADR 0279).
    TurnedAway(Vec<String>),
    /// The repository isn't on it.
    NoRepository,
    /// It asks the Fleet first.
    Checking,
}

/// Something a Machine lacks to pick up issues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Lack {
    /// No account of a tracker is connected there.
    Tracker(IssueSource),
    /// `gh` or `glab` isn't signed in there.
    Forge {
        /// GitHub or GitLab.
        source: IssueSource,
        /// The host that needs the sign-in, when it is known.
        host: Option<String>,
    },
}

/// The terminal command that signs `gh` or `glab` in to `host`.
pub(crate) fn sign_in_command(source: IssueSource, host: Option<&str>) -> String {
    match (source, host) {
        (IssueSource::Gitlab, Some(host)) => format!("glab auth login --hostname {host}"),
        (IssueSource::Gitlab, None) => "glab auth login".to_owned(),
        (_, Some(host)) if host != "github.com" => format!("gh auth login --hostname {host}"),
        _ => "gh auth login".to_owned(),
    }
}

/// A row's "At once" limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Limit {
    /// It can be changed.
    Open(Option<PickupLimit>),
    /// The last one heard, held off for that reason.
    Held(Option<PickupLimit>, Off),
    /// It can't be read from another version.
    Unknown,
}

/// One Machine's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// The Environment.
    pub(crate) env: EnvironmentId,
    /// Its name.
    pub(crate) name: String,
    /// It is this computer, under its Fleet name.
    pub(crate) this: bool,
    /// Its pill.
    pub(crate) state: Option<State>,
    /// The sentence under its name.
    pub(crate) line: Option<Line>,
    /// What it lacks to pick up issues.
    pub(crate) lacks: Vec<Lack>,
    /// Its limit.
    pub(crate) limit: Limit,
    /// It is reached over SSH only, outside this Machine's Fleet.
    pub(crate) outside: bool,
}

/// What a row's Machine is to the Fleet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The selected Machine.
    Selected,
    /// A member that hasn't stopped.
    Stopping,
    /// Another member.
    Member,
    /// Outside this Machine's Fleet: it runs what is turned on there.
    Outside,
    /// Not in a Fleet at all.
    Alone,
}

/// The row of `env`, which plays `role`.
fn row(env: EnvironmentId, role: Role, pane: EnvironmentId, machines: &[Machine]) -> Row {
    let host = authority(pane, machines);
    let known = find(env, machines);
    let named = host.and_then(|host| {
        host.selected
            .iter()
            .chain(host.stopping.iter().map(|stopping| &stopping.machine))
            .find(|machine| machine.environment == env)
    });
    let machine = known.cloned().unwrap_or_else(|| {
        Machine::unheard(
            env,
            named
                .map(|machine| machine.name.clone())
                .unwrap_or_default(),
        )
    });
    let (state, line) = state(&machine, role, host);
    let lacks = match role {
        Role::Selected | Role::Outside | Role::Alone => lacks(&machine),
        Role::Stopping | Role::Member => Vec::new(),
    };
    Row {
        env,
        this: machine.is_this_member(),
        state,
        line,
        lacks,
        limit: limit(&machine),
        outside: role == Role::Outside,
        name: machine.name,
    }
}

/// The pill and sentence of `machine` as `role`: the first that holds.
fn state(
    machine: &Machine,
    role: Role,
    host: Option<&AutomationHost>,
) -> (Option<State>, Option<Line>) {
    let waiting = host.is_some_and(|host| !host.stopping.is_empty());
    match machine.contact {
        Connection::Incompatible => return (Some(State::NeedsUpdate), Some(Line::Older)),
        Connection::Unreachable => {
            let line = match role {
                Role::Selected => Some(Line::Unreached),
                Role::Stopping | Role::Member | Role::Outside | Role::Alone => None,
            };
            let stops = matches!(role, Role::Selected | Role::Stopping);
            return (Some(State::Unreachable { stops }), line);
        }
        Connection::Connecting => return (Some(State::Connecting), None),
        Connection::Ready => {}
    }
    let turned_away = super::turned_away(machine);
    match role {
        Role::Member => (None, None),
        Role::Stopping => (Some(State::Stopping), None),
        Role::Selected if !turned_away.is_empty() => {
            (Some(State::Waiting), Some(Line::TurnedAway(turned_away)))
        }
        Role::Selected if machine.checkout.is_none() => {
            (Some(State::NoRepository), Some(Line::NoRepository))
        }
        Role::Selected if waiting => (Some(State::Waiting), None),
        Role::Selected
            if machine
                .host
                .as_ref()
                .is_some_and(|host| host.held == Some(Held::Unasked)) =>
        {
            (Some(State::Checking), Some(Line::Checking))
        }
        Role::Selected | Role::Outside | Role::Alone => {
            (machine.list.as_ref().and_then(of_list), None)
        }
    }
}

/// What a runner's list says in one word; none while it declares nothing.
fn of_list(list: &AutomationList) -> Option<State> {
    let states = || list.automations.iter().map(|view| view.state);
    let any = |wanted| states().any(|state| state == wanted);
    if list.automations.is_empty() {
        None
    } else if states().any(AutomationState::changed) {
        Some(State::Changed)
    } else if any(AutomationState::Failing) {
        Some(State::Failing)
    } else if any(AutomationState::On) {
        Some(State::On)
    } else {
        Some(State::Off)
    }
}

/// What the latest words of `machine`'s pickups say it lacks, one per kind.
fn lacks(machine: &Machine) -> Vec<Lack> {
    let forge_host = machine
        .checkout
        .as_ref()
        .and_then(|checkout| checkout.forge_host.clone());
    let notices = machine
        .list
        .iter()
        .flat_map(|list| &list.automations)
        .filter_map(|view| view.pickup.as_ref())
        .flat_map(|pickup| &pickup.notices);
    notices.fold(Vec::new(), |mut lacks, notice| {
        let lack = match notice {
            PickupNotice::NotConnected { tracker } => Some(match tracker {
                IssueSource::Linear | IssueSource::Kaneo => Lack::Tracker(*tracker),
                IssueSource::Github | IssueSource::Gitlab => Lack::Forge {
                    source: *tracker,
                    host: forge_host.clone(),
                },
            }),
            PickupNotice::Unread { tracker, problem } => match problem {
                SourceProblem::GhMissing
                | SourceProblem::GhNotAuthenticated
                | SourceProblem::GlabMissing => Some(Lack::Forge {
                    source: *tracker,
                    host: forge_host.clone(),
                }),
                SourceProblem::GlabNotAuthenticated { host } => Some(Lack::Forge {
                    source: *tracker,
                    host: Some(host.clone())
                        .filter(|host| !host.is_empty())
                        .or_else(|| forge_host.clone()),
                }),
                _ => None,
            },
            _ => None,
        };
        if let Some(lack) = lack.filter(|lack| !lacks.contains(lack)) {
            lacks.push(lack);
        }
        lacks
    })
}

/// The "At once" limit of `machine`'s row.
fn limit(machine: &Machine) -> Limit {
    let heard = machine.host.as_ref().and_then(|host| host.limit);
    match machine.contact {
        Connection::Incompatible => Limit::Unknown,
        Connection::Ready if machine.host.is_some() => Limit::Open(heard),
        Connection::Unreachable => Limit::Held(heard, Off::Unreachable),
        Connection::Ready | Connection::Connecting => Limit::Held(heard, Off::Connecting),
    }
}

/// The rows of a pane of `pane`: the selected Machine, the ones still
/// stopping, and every other Environment that has the repository, this
/// Machine before the rest, then by name. A repository with no `origin`, a
/// Machine outside this one's Fleet and one in no Fleet have their own row
/// alone.
///
/// # Arguments
///
/// * `pane` - The Environment whose clone the pane shows.
/// * `shared` - The repository has an `origin`, so clones can be matched.
/// * `machines` - Every Environment the app knows, duplicates left out.
///
/// # Returns
///
/// One row for each, none twice.
pub(crate) fn rows(pane: EnvironmentId, shared: bool, machines: &[Machine]) -> Vec<Row> {
    let here = find(pane, machines);
    let outside = |machine: &Machine| joined(machines) && machine.key.is_none() && !machine.own;
    let Some(host) = authority(pane, machines) else {
        let role = if here.is_some_and(outside) {
            Role::Outside
        } else {
            Role::Alone
        };
        return vec![row(pane, role, pane, machines)];
    };
    let selected = host.selected.as_ref().map(|machine| machine.environment);
    let stopping: Vec<EnvironmentId> = host
        .stopping
        .iter()
        .map(|stopping| stopping.machine.environment)
        .collect();
    if !shared {
        let role = match selected {
            Some(env) if env == pane => Role::Selected,
            _ if stopping.contains(&pane) => Role::Stopping,
            _ => Role::Member,
        };
        return vec![row(pane, role, pane, machines)];
    }
    let holders = machines
        .iter()
        .filter(|machine| machine.checkout.is_some())
        .map(|machine| machine.env);
    let mut envs: Vec<EnvironmentId> = Vec::new();
    for env in selected.into_iter().chain(stopping.clone()).chain(holders) {
        if !envs.contains(&env) {
            envs.push(env);
        }
    }
    let mut rows: Vec<(u8, Row)> = envs
        .into_iter()
        .map(|env| {
            let machine = find(env, machines);
            let own = machine.is_some_and(|machine| machine.own);
            let (rank, role) = if Some(env) == selected {
                (0, Role::Selected)
            } else if stopping.contains(&env) {
                (1, Role::Stopping)
            } else if machine.is_some_and(outside) {
                (3, Role::Outside)
            } else {
                (3, Role::Member)
            };
            let rank = if own && rank == 3 { 2 } else { rank };
            (rank, row(env, role, pane, machines))
        })
        .collect();
    rows.sort_by(|(a_rank, a), (b_rank, b)| (a_rank, &a.name).cmp(&(b_rank, &b.name)));
    rows.into_iter().map(|(_, row)| row).collect()
}
