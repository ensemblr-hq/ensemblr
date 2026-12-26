//! The Environments pane's rows, the Settings switcher's entries and the
//! copy dialogs' targets, as plain data folded from [`Environments`] (phase 19
//! §7.1): what each Environment is called, how it stands, what to say about
//! it. No GPUI.

use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::MachineKey;

use super::{EnvironmentConn, Environments, Slot};
use crate::model::Connection;
use crate::model::environment::{Reach, UNKNOWN};
use crate::strings::environments as words;

/// How one Environment stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowState {
    /// Connected and following its daemon.
    Ready,
    /// Connecting, or starting.
    Connecting,
    /// Can't be reached.
    Unreachable,
    /// The versions don't match.
    Incompatible,
    /// It is another entry's Environment, under this name.
    Duplicate(String),
}

/// One Environment in the pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// Which connection it is.
    pub(crate) slot: Slot,
    /// Its id, once its daemon has said it.
    pub(crate) id: Option<EnvironmentId>,
    /// What it is called: the Machine's name; the own one's is "This Mac".
    pub(crate) name: String,
    /// This Machine's own.
    pub(crate) own: bool,
    /// How the app reaches it: `ssh://user@host`.
    pub(crate) route: String,
    /// What removing it removes; `None` for this Machine's own.
    pub(crate) removal: Option<Removal>,
    /// Reached over `ssh` and nothing else: "Add to My Fleet" is offered.
    pub(crate) over_ssh_only: bool,
    /// Left the Fleet, with no other route.
    pub(crate) removed: bool,
    /// How it stands.
    pub(crate) state: RowState,
    /// Its version, when known.
    pub(crate) version: Option<String>,
    /// Its Machine's addresses.
    pub(crate) addresses: Vec<String>,
    /// The sentence that says what is wrong, when something is.
    pub(crate) message: Option<String>,
    /// What `ssh` or the other computer said, verbatim.
    pub(crate) detail: Option<String>,
    /// The last lines of its log, once asked for.
    pub(crate) log: Vec<String>,
}

/// What removing a row removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Removal {
    /// Only this app's entry.
    Entry,
    /// The Machine with this key, from the Fleet.
    Member(MachineKey),
}

/// What `conn` is called.
pub(crate) fn name_of(conn: &EnvironmentConn) -> String {
    match (&conn.reach, &conn.name) {
        (Reach::Own, _) => words::THIS_MACHINE.get().to_owned(),
        (_, Some(name)) => name.clone(),
        (Reach::Ssh(target, _), None) => target.host.clone(),
        (Reach::Fleet { member, .. }, None) => member.name.clone(),
        (Reach::Removed, None) => words::UNKNOWN.get().to_owned(),
    }
}

/// How the app reaches `conn`: `ssh://user@host`, the Fleet, "This Mac".
fn route_of(conn: &EnvironmentConn) -> String {
    match &conn.reach {
        Reach::Own => words::ROUTE_OWN.get().to_owned(),
        Reach::Ssh(target, _) => target.describe(),
        Reach::Fleet { ssh: None, .. } => crate::strings::fleet::ROUTE_FLEET.get().to_owned(),
        Reach::Fleet {
            ssh: Some((target, _)),
            ..
        } => crate::strings::fleet::route_fleet_or_ssh(&target.describe()),
        Reach::Removed => crate::strings::fleet::REMOVED_FROM_FLEET.get().to_owned(),
    }
}

/// Returns what removing `conn`, the entry of `all` at `slot`, removes;
/// `None` for this Machine's own.
///
/// A member leaves through the Fleet, whose list would bring its entry back.
/// A duplicate, or one of several entries with the same key, goes alone: the
/// entry that is left stands for the Machine, which has to stay in the Fleet.
/// Entries that share a key count before they have connected, when nothing
/// has marked one as the other's duplicate yet. A duplicate stays marked for
/// a while after the entry it repeats is removed; it is the Machine's entry
/// then.
fn removal(slot: Slot, conn: &EnvironmentConn, all: &Environments) -> Option<Removal> {
    let primary = conn.duplicate_of.and_then(|of| all.get(of));
    match (slot, primary, conn.reach.member()) {
        (Slot::Own, _, _) => None,
        (Slot::Other(_), None, Some(member)) if !is_shared(all, member.key) => {
            Some(Removal::Member(member.key))
        }
        (Slot::Other(_), _, _) => Some(Removal::Entry),
    }
}

/// Returns whether more than one entry of `all` has the Fleet key `key`.
fn is_shared(all: &Environments, key: MachineKey) -> bool {
    let holders = all
        .others
        .iter()
        .filter_map(|conn| conn.reach.member())
        .filter(|member| member.key == key);
    holders.count() > 1
}

/// Returns the row for `conn` at `slot`. `all` names the entry a duplicate
/// repeats and decides what removing the row removes.
fn row(slot: Slot, conn: &EnvironmentConn, all: &Environments) -> Row {
    let name = name_of(conn);
    let state = match (&conn.duplicate_of, conn.connection) {
        (Some(of), _) => RowState::Duplicate(
            all.get(*of)
                .map_or_else(|| words::UNKNOWN.get().to_owned(), name_of),
        ),
        (None, Connection::Ready) => RowState::Ready,
        (None, Connection::Connecting) => RowState::Connecting,
        (None, Connection::Unreachable) => RowState::Unreachable,
        (None, Connection::Incompatible) => RowState::Incompatible,
    };
    let message = match &state {
        RowState::Incompatible
            if slot == Slot::Own && conn.older == Some(ensemblr_client::Older::App) =>
        {
            Some(ensemblr_ui::updates::reopen_label().to_owned())
        }
        RowState::Incompatible => Some(words::mismatch(&name, conn.older)),
        RowState::Unreachable => conn
            .failure
            .as_ref()
            .map(|failure| failure.headline.clone()),
        RowState::Duplicate(of) => Some(words::state_duplicate(of)),
        RowState::Ready | RowState::Connecting => None,
    };
    Row {
        slot,
        id: conn.id,
        own: slot == Slot::Own,
        removal: removal(slot, conn, all),
        over_ssh_only: matches!(conn.reach, Reach::Ssh(..)),
        removed: matches!(conn.reach, Reach::Removed),
        route: route_of(conn),
        version: conn.status.as_ref().map(|status| status.version.clone()),
        addresses: conn
            .status
            .as_ref()
            .map(|status| status.addresses.iter().map(ToString::to_string).collect())
            .unwrap_or_default(),
        detail: conn
            .failure
            .as_ref()
            .map(|failure| failure.detail.clone())
            .filter(|detail| !detail.is_empty()),
        log: conn.down_log.clone(),
        name,
        state,
        message,
    }
}

/// Every Environment in the pane's order: the own one, then the saved ones.
pub(crate) fn rows(all: &Environments) -> Vec<Row> {
    all.all().map(|(slot, conn)| row(slot, conn, all)).collect()
}

/// An Environment that can be picked: the Settings switcher's entries and
/// the copy dialogs' targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// Its id, [`UNKNOWN`] for the own Environment before it answers.
    pub(crate) id: EnvironmentId,
    /// What it is called.
    pub(crate) name: String,
    /// Whether it follows its daemon now; a greyed entry otherwise.
    pub(crate) ready: bool,
    /// This Machine's own.
    pub(crate) own: bool,
}

/// How `env` is reached: tells two Machines of one name apart.
pub(crate) fn route_named(all: &Environments, env: EnvironmentId) -> Option<String> {
    all.get(env).map(route_of)
}

/// Every Environment, the own one first; Duplicates are left out, being
/// another entry's.
pub(crate) fn choices(all: &Environments) -> Vec<Choice> {
    all.all()
        .filter(|(_, conn)| conn.duplicate_of.is_none())
        .map(|(slot, conn)| Choice {
            id: conn.id.unwrap_or(UNKNOWN),
            name: name_of(conn),
            ready: conn.is_ready(),
            own: slot == Slot::Own,
        })
        .collect()
}

/// The Ready Environments but `from`: where a copy can go.
pub(crate) fn targets(all: &Environments, from: EnvironmentId) -> Vec<Choice> {
    choices(all)
        .into_iter()
        .filter(|choice| choice.ready && choice.id != from)
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{Older, SshTarget};

    use super::*;
    use crate::state::environments::add::Failure;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn saved(n: u128, host: &str, connection: Connection) -> EnvironmentConn {
        let target = SshTarget {
            host: host.to_owned(),
            user: Some("me".to_owned()),
            port: None,
            identity: None,
        };
        let mut conn = EnvironmentConn::saved(env(n), format!("box {n}"), Reach::Ssh(target, None));
        conn.connection = connection;
        conn
    }

    fn all(others: Vec<EnvironmentConn>) -> Environments {
        let own = EnvironmentConn {
            id: Some(env(1)),
            connection: Connection::Ready,
            ..EnvironmentConn::default()
        };
        Environments {
            own,
            others,
            ..Environments::default()
        }
    }

    #[test]
    fn the_own_environment_leads_and_reads_this_machine() {
        let rows = rows(&all(vec![saved(2, "a", Connection::Ready)]));
        assert_eq!(rows[0].name, words::THIS_MACHINE);
        assert!(rows[0].own);
        assert_eq!(rows[0].route, words::ROUTE_OWN);
        assert_eq!(rows[1].route, "ssh://me@a");
        assert_eq!(rows[1].name, "box 2");
    }

    #[test]
    fn an_unreachable_environment_is_greyed_with_ssh_s_words_under_it() {
        let mut conn = saved(2, "a", Connection::Unreachable);
        conn.failure = Some(Failure {
            headline: "ssh couldn't reach box 2.".to_owned(),
            detail: "ssh: connect to host a port 22: Connection refused".to_owned(),
            older: None,
        });
        let rows = rows(&all(vec![conn]));
        assert_eq!(rows[1].state, RowState::Unreachable);
        assert_eq!(
            rows[1].message.as_deref(),
            Some("ssh couldn't reach box 2.")
        );
        assert_eq!(
            rows[1].detail.as_deref(),
            Some("ssh: connect to host a port 22: Connection refused")
        );
    }

    #[test]
    fn a_mismatch_names_the_older_side() {
        let mut theirs = saved(2, "a", Connection::Incompatible);
        theirs.older = Some(Older::Environment);
        let mut ours = saved(3, "b", Connection::Incompatible);
        ours.older = Some(Older::App);
        let rows = rows(&all(vec![theirs, ours]));
        assert_eq!(
            rows[1].message.as_deref(),
            Some("box 2 runs an older Ensemblr. Update Ensemblr there.")
        );
        assert_eq!(
            rows[2].message.as_deref(),
            Some("This app is older than Ensemblr on box 3. Update this app.")
        );
    }

    #[test]
    fn a_second_route_to_the_same_environment_says_so_and_is_no_target() {
        let mut twice = saved(1, "a", Connection::Ready);
        twice.duplicate_of = Some(env(1));
        let all = all(vec![twice, saved(3, "b", Connection::Ready)]);
        let rows = rows(&all);
        assert_eq!(
            rows[1].state,
            RowState::Duplicate(words::THIS_MACHINE.get().to_owned())
        );
        assert_eq!(choices(&all).len(), 2);
    }

    /// An entry for Environment `n` reached as the Fleet's member `key`,
    /// connected; returns it.
    fn fleet(n: u128, key: u8) -> EnvironmentConn {
        let mut conn = saved(n, "a", Connection::Ready);
        conn.reach = Reach::Fleet {
            member: Box::new(ensemblr_client::FleetMember {
                key: MachineKey([key; 32]),
                environment: env(n),
                name: format!("box {n}"),
                added_by: MachineKey([key; 32]),
                revision: 1,
                addresses: Vec::new(),
                hostnames: Vec::new(),
                port: 7362,
            }),
            ssh: None,
        };
        conn
    }

    #[test]
    fn a_fleet_member_is_removed_from_the_fleet_whether_it_answers_or_not() {
        let mut gone = fleet(3, 8);
        gone.connection = Connection::Unreachable;
        let rows = rows(&all(vec![fleet(2, 7), gone]));
        assert_eq!(rows[1].removal, Some(Removal::Member(MachineKey([7; 32]))));
        assert_eq!(rows[2].removal, Some(Removal::Member(MachineKey([8; 32]))));
    }

    #[test]
    fn removing_a_duplicate_never_removes_its_machine_from_the_fleet() {
        let mut twin = fleet(2, 7);
        twin.duplicate_of = Some(env(2));
        let rows = rows(&all(vec![saved(2, "a", Connection::Ready), twin]));
        assert_eq!(rows[2].removal, Some(Removal::Entry));
    }

    #[test]
    fn entries_sharing_a_fleet_key_go_alone_until_one_is_left() {
        let mut off = fleet(2, 7);
        off.connection = Connection::Unreachable;
        let mut dialing = fleet(3, 7);
        dialing.connection = Connection::Connecting;
        let both = rows(&all(vec![off, dialing]));
        assert_eq!(both[1].removal, Some(Removal::Entry));
        assert_eq!(both[2].removal, Some(Removal::Entry));

        let last = rows(&all(vec![fleet(3, 7), fleet(4, 8)]));
        assert_eq!(last[1].removal, Some(Removal::Member(MachineKey([7; 32]))));
    }

    #[test]
    fn a_duplicate_whose_primary_is_gone_leaves_through_the_fleet() {
        let mut twin = fleet(2, 7);
        twin.duplicate_of = Some(env(2));
        let rows = rows(&all(vec![twin]));
        assert_eq!(rows[1].removal, Some(Removal::Member(MachineKey([7; 32]))));
    }

    #[test]
    fn an_entry_outside_the_fleet_is_removed_alone_and_this_machine_s_stays() {
        let mut left = saved(3, "b", Connection::Unreachable);
        left.reach = Reach::Removed;
        let rows = rows(&all(vec![saved(2, "a", Connection::Ready), left]));
        assert_eq!(rows[0].removal, None);
        assert_eq!(rows[1].removal, Some(Removal::Entry));
        assert_eq!(rows[2].removal, Some(Removal::Entry));
    }

    #[test]
    fn two_machines_of_one_name_differ_by_route_and_id() {
        let mut first = saved(2, "a", Connection::Ready);
        let mut second = saved(3, "b", Connection::Ready);
        first.name = Some("build".to_owned());
        second.name = Some("build".to_owned());
        let all = all(vec![first, second]);
        let choices = choices(&all);
        assert_eq!(choices[1].name, choices[2].name);
        assert_ne!(choices[1].id, choices[2].id);
        assert_ne!(
            route_named(&all, choices[1].id),
            route_named(&all, choices[2].id)
        );
    }

    #[test]
    fn only_ready_environments_other_than_the_source_can_be_copied_to() {
        let all = all(vec![
            saved(2, "a", Connection::Ready),
            saved(3, "b", Connection::Unreachable),
        ]);
        let ids: Vec<EnvironmentId> = targets(&all, env(1)).iter().map(|c| c.id).collect();
        assert_eq!(ids, [env(2)]);
        let ids: Vec<EnvironmentId> = targets(&all, env(2)).iter().map(|c| c.id).collect();
        assert_eq!(ids, [env(1)]);
        assert!(choices(&all).iter().any(|choice| !choice.ready));
    }
}
