//! The Fleet's "Automations run on" card: who can be chosen, and who the
//! choice still waits for (ADR 0276).

use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Pick;

use super::{Connection, Machine, find, fleet_host};

/// A member the Fleet's picker offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Member {
    /// Its Environment.
    pub(crate) env: EnvironmentId,
    /// Its key.
    pub(crate) key: MachineKey,
    /// Its name.
    pub(crate) name: String,
    /// It is this computer.
    pub(crate) this: bool,
    /// How the connection to it stands.
    pub(crate) contact: Connection,
}

/// A member the Fleet still waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Waited {
    /// Its key.
    pub(crate) key: MachineKey,
    /// The pick it has to stop for.
    pub(crate) pick: Pick,
    /// Its name.
    pub(crate) name: String,
    /// How the connection to it stands: it can confirm while the app reaches
    /// or dials it, and once another version is updated.
    pub(crate) contact: Connection,
}

/// The card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    /// Every member, this Machine first, then by name.
    pub(crate) members: Vec<Member>,
    /// The selected Machine's Environment and name.
    pub(crate) selected: Option<(EnvironmentId, String)>,
    /// Nothing is selected, though automations were on.
    pub(crate) stopped: bool,
    /// The members that haven't stopped.
    pub(crate) waiting: Vec<Waited>,
    /// The names of the members that don't let the selected Machine in.
    pub(crate) turned_away: Vec<String>,
    /// The names of the members on another Ensemblr version.
    pub(crate) older: Vec<String>,
}

impl Card {
    /// The names of the members that can't be reached now, `but` left out.
    pub(crate) fn unreached(&self, but: MachineKey) -> Vec<String> {
        self.members
            .iter()
            .filter(|member| member.key != but && member.contact != Connection::Ready)
            .map(|member| member.name.clone())
            .collect()
    }
}

/// The card of this Machine's Fleet, seen over `machines`.
pub(crate) fn card(machines: &[Machine]) -> Card {
    let host = fleet_host(machines);
    let mut own_first: Vec<(bool, Member)> = machines
        .iter()
        .filter_map(|machine| {
            let member = Member {
                env: machine.env,
                key: machine.key?,
                name: machine.name.clone(),
                this: machine.own,
                contact: machine.contact,
            };
            Some((!machine.own, member))
        })
        .collect();
    own_first.sort_by(|(a_far, a), (b_far, b)| (a_far, &a.name).cmp(&(b_far, &b.name)));
    let members: Vec<Member> = own_first.into_iter().map(|(_, member)| member).collect();
    let selected = host.and_then(|host| host.selected.as_ref());
    let waiting = host
        .into_iter()
        .flat_map(|host| &host.stopping)
        .map(|stopping| Waited {
            key: stopping.machine.key,
            pick: stopping.pick,
            name: stopping.machine.name.clone(),
            contact: find(stopping.machine.environment, machines)
                .map_or(Connection::Unreachable, |machine| machine.contact),
        })
        .collect();
    let needs_selection = machines
        .iter()
        .filter(|machine| machine.contact == Connection::Ready && machine.key.is_some())
        .filter_map(|machine| machine.host.as_ref())
        .any(|host| host.needs_selection);
    Card {
        selected: selected.map(|machine| (machine.environment, machine.name.clone())),
        stopped: selected.is_none() && needs_selection,
        older: members
            .iter()
            .filter(|member| member.contact == Connection::Incompatible)
            .map(|member| member.name.clone())
            .collect(),
        members,
        waiting,
        turned_away: selected
            .and_then(|machine| find(machine.environment, machines))
            .map(super::turned_away)
            .unwrap_or_default(),
    }
}
