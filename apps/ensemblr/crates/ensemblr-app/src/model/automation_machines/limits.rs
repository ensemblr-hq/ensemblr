//! How many issues of one repository each Machine works on at once, as You →
//! Automations lists it.

use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::PickupLimit;

use super::{Connection, Machine, Off};

/// A Machine's limit and whether it can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Limit {
    /// It can be changed; `None` leaves each repository's own.
    Open(Option<PickupLimit>),
    /// What was last heard, held for this reason.
    Held(Option<PickupLimit>, Off),
}

/// One Machine's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LimitRow {
    pub(crate) env: EnvironmentId,
    pub(crate) name: String,
    /// It is this computer, called by its Fleet name.
    pub(crate) this: bool,
    pub(crate) limit: Limit,
}

/// A row for each Machine that runs, or could run, automations: this one,
/// the Fleet's members and those that said who runs them. A Machine of another
/// version has no limit to show. This one first, then by name.
pub(crate) fn limits(machines: &[Machine]) -> Vec<LimitRow> {
    let mut rows: Vec<(bool, LimitRow)> = machines
        .iter()
        .filter(|machine| machine.own || machine.key.is_some() || machine.host.is_some())
        .filter_map(|machine| {
            let row = LimitRow {
                env: machine.env,
                name: machine.name.clone(),
                this: machine.is_this_member(),
                limit: limit(machine)?,
            };
            Some((!machine.own, row))
        })
        .collect();
    rows.sort_by(|(a_rank, a), (b_rank, b)| (a_rank, &a.name).cmp(&(b_rank, &b.name)));
    rows.into_iter().map(|(_, row)| row).collect()
}

/// The limit of `machine`, as far as it can be said.
fn limit(machine: &Machine) -> Option<Limit> {
    let heard = machine.host.as_ref().and_then(|host| host.limit);
    match machine.contact {
        Connection::Incompatible => None,
        Connection::Ready if machine.host.is_some() => Some(Limit::Open(heard)),
        Connection::Unreachable => Some(Limit::Held(heard, Off::Unreachable)),
        Connection::Ready | Connection::Connecting => Some(Limit::Held(heard, Off::Connecting)),
    }
}
