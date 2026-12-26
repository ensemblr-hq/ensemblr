//! The Fleet in the app's model (phase 19, part D6): the own Environment's
//! view of it, the rows Settings shows, how an entry is dialed, and what a
//! merged list does to the app's entries. Plain data; no GPUI, no I/O.

use std::net::IpAddr;

use ensemblr_client::{FleetList, FleetMember, FleetView, Listen, ListenSetting};
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::MachineKey;

/// What the Fleet section is waiting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Busy {
    /// "Add to My Fleet" runs for this Environment.
    Adding(EnvironmentId),
    /// A removal of this Machine runs.
    Removing(MachineKey),
    /// A listening or hostname change runs.
    Saving,
}

/// What the user picked in the Environments pane, for the commands that act
/// on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pick {
    /// An Environment's card.
    Environment(EnvironmentId),
    /// A member's row.
    Member(MachineKey),
}

/// The app's view of its Fleet: what the own Environment last said, and
/// what the user is waiting on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FleetModel {
    /// What the commands act on.
    pub(crate) pick: Option<Pick>,
    /// The own Environment's view; `None` until it answers.
    pub(crate) view: Option<FleetView>,
    /// What runs now.
    pub(crate) busy: Option<Busy>,
    /// Why the last change failed, in words.
    pub(crate) notice: Option<String>,
    /// `Fleet…` asked Settings to bring the Fleet section into view; the
    /// section clears it when it has scrolled there.
    pub(crate) show_requested: bool,
}

impl FleetModel {
    /// Whether this Machine has a key and an entry.
    pub(crate) fn joined(&self) -> bool {
        self.view.as_ref().is_some_and(|view| view.me.is_some())
    }

    /// This Machine's own key.
    pub(crate) fn own_key(&self) -> Option<MachineKey> {
        self.view
            .as_ref()
            .and_then(|view| view.me.as_ref())
            .map(|me| me.key)
    }

    /// The list, when the own Environment has said it.
    pub(crate) fn list(&self) -> Option<&FleetList> {
        self.view.as_ref().map(|view| &view.list)
    }
}

/// How an entry is dialed, in order (ADR 0195, Assumption D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialOrder {
    /// The Fleet, then `ssh` when the Fleet can't connect.
    FleetThenSsh,
    /// The Fleet only.
    Fleet,
    /// `ssh` only.
    Ssh,
    /// No route: the entry is greyed.
    Nothing,
}

/// The routes an entry has: the Fleet needs a member entry and this
/// Machine's own key; `ssh` needs a login.
pub(crate) const fn dial_order(member: bool, joined: bool, ssh: bool) -> DialOrder {
    match (member && joined, ssh) {
        (true, true) => DialOrder::FleetThenSsh,
        (true, false) => DialOrder::Fleet,
        (false, true) => DialOrder::Ssh,
        (false, false) => DialOrder::Nothing,
    }
}

/// Whether a connection to an Environment ends with `compare`: both sides
/// are in a Fleet, so each should hear the other's list.
pub(crate) const fn compare_due(own_joined: bool, other_is_member: bool) -> bool {
    own_joined && other_is_member
}

/// Whether the app could reach a member just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberReach {
    /// This Machine.
    ThisMachine,
    /// Connected.
    Reachable,
    /// Tried and failed.
    Unreachable,
    /// Not tried yet, or trying.
    Checking,
}

/// One member in the Fleet section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemberRow {
    /// Its key.
    pub(crate) key: MachineKey,
    /// Its Machine's name.
    pub(crate) name: String,
    /// Its key's short form.
    pub(crate) fingerprint: String,
    /// Who added it, by name; `None` for the Machine that started the
    /// Fleet or one whose adder left.
    pub(crate) added_by: Option<String>,
    /// The Machines this one added, by name.
    pub(crate) added: Vec<String>,
    /// Where it listens.
    pub(crate) addresses: Vec<String>,
    /// How the app stands with it.
    pub(crate) reach: MemberReach,
}

/// The members of `list` as rows: this Machine first, the rest by name.
/// `reach` says how the app stands with a member.
pub(crate) fn member_rows(
    list: &FleetList,
    me: Option<MachineKey>,
    reach: impl Fn(&FleetMember) -> MemberReach,
) -> Vec<MemberRow> {
    let name_of = |key: &MachineKey| list.members.get(key).map(|member| member.name.clone());
    let mut rows: Vec<MemberRow> = list
        .members
        .values()
        .map(|member| MemberRow {
            key: member.key,
            name: member.name.clone(),
            fingerprint: member.key.fingerprint(),
            added_by: (member.added_by != member.key)
                .then(|| name_of(&member.added_by))
                .flatten(),
            added: list
                .members
                .values()
                .filter(|other| other.added_by == member.key && other.key != member.key)
                .map(|other| other.name.clone())
                .collect(),
            addresses: member
                .addresses
                .iter()
                .map(ToString::to_string)
                .chain(member.hostnames.iter().cloned())
                .collect(),
            reach: if Some(member.key) == me {
                MemberReach::ThisMachine
            } else {
                reach(member)
            },
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.reach != MemberReach::ThisMachine, &a.name)
            .cmp(&(b.reach != MemberReach::ThisMachine, &b.name))
    });
    rows
}

/// An entry of the app's list, as far as the Fleet cares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// The Environment it is.
    pub(crate) environment: EnvironmentId,
    /// Its Fleet entry, when it has one.
    pub(crate) member: Option<FleetMember>,
}

/// What a merged list does to the app's entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    /// Members to give a Fleet route: a new entry when the app has none for
    /// that Environment, the member set on the entry it has otherwise.
    pub(crate) set: Vec<FleetMember>,
    /// Members that left: their Fleet route goes.
    pub(crate) drop: Vec<MachineKey>,
}

/// Returns the index of the first entry with the listed member's Environment id,
/// or the first entry with its Fleet key. Each entry supplies its id and route key.
pub(crate) fn member_entry(
    member: &FleetMember,
    mut entries: impl Iterator<Item = (Option<EnvironmentId>, Option<MachineKey>)> + Clone,
) -> Option<usize> {
    entries
        .clone()
        .position(|(id, _)| id == Some(member.environment))
        .or_else(|| entries.position(|(_, key)| key == Some(member.key)))
}

/// Plans Fleet route changes for `entries` from `list`, skipping the
/// current Machine by `own` key or `own_environment` id. Newer members
/// replace older routes, and absent members lose their routes.
pub(crate) fn plan(
    list: &FleetList,
    own: Option<MachineKey>,
    own_environment: Option<EnvironmentId>,
    entries: &[Entry],
) -> Plan {
    let set = list
        .members
        .values()
        .filter(|member| Some(member.key) != own && Some(member.environment) != own_environment)
        .filter(|member| {
            let routes = entries.iter().map(|entry| {
                (
                    Some(entry.environment),
                    entry.member.as_ref().map(|have| have.key),
                )
            });
            let known = member_entry(member, routes).and_then(|at| entries.get(at));
            match known.and_then(|entry| entry.member.as_ref()) {
                Some(have) => have.key != member.key || have.revision < member.revision,
                None => true,
            }
        })
        .cloned()
        .collect();
    let drop = entries
        .iter()
        .filter_map(|entry| entry.member.as_ref())
        .map(|member| member.key)
        .filter(|key| !list.members.contains_key(key))
        .collect();
    Plan { set, drop }
}

/// Where the own Environment listens, as the user chooses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListenChoice {
    /// Every interface.
    All,
    /// The addresses the user picked.
    Chosen,
    /// Nowhere.
    Off,
}

impl ListenChoice {
    /// What `setting` is.
    pub(crate) const fn of(setting: &ListenSetting) -> Self {
        match setting.mode {
            Listen::All => Self::All,
            Listen::Addresses(_) => Self::Chosen,
            Listen::Off => Self::Off,
        }
    }

    /// The setting for this choice: `chosen` addresses and the `port`.
    pub(crate) fn setting(self, chosen: Vec<IpAddr>, port: Option<u16>) -> ListenSetting {
        ListenSetting {
            mode: match self {
                Self::All => Listen::All,
                Self::Chosen => Listen::Addresses(chosen),
                Self::Off => Listen::Off,
            },
            port,
        }
    }
}

/// The addresses a setting names, for the checkboxes.
pub(crate) fn chosen_of(setting: &ListenSetting) -> Vec<IpAddr> {
    match &setting.mode {
        Listen::Addresses(addresses) => addresses.clone(),
        Listen::All | Listen::Off => Vec::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn key(n: u8) -> MachineKey {
        MachineKey([n; 32])
    }

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    /// Returns Fleet member `n` called `name`, added by member `by` at
    /// `revision`.
    pub(crate) fn member(n: u8, name: &str, by: u8, revision: u64) -> FleetMember {
        FleetMember {
            key: key(n),
            environment: env(u128::from(n)),
            name: name.to_owned(),
            added_by: key(by),
            revision,
            addresses: vec![format!("10.0.0.{n}").parse().expect("an address")],
            hostnames: Vec::new(),
            port: 7733,
        }
    }

    fn list(members: &[FleetMember]) -> FleetList {
        FleetList {
            members: members.iter().map(|m| (m.key, m.clone())).collect(),
            removed: std::collections::BTreeMap::new(),
        }
    }

    fn entry(n: u8, member: Option<FleetMember>) -> Entry {
        Entry {
            environment: env(u128::from(n)),
            member,
        }
    }

    #[test]
    fn a_member_the_app_has_no_entry_for_becomes_one_and_this_machine_does_not() {
        let all = list(&[
            member(1, "mac", 1, 1),
            member(2, "studio", 1, 1),
            member(3, "nas", 2, 1),
        ]);
        let plan = plan(&all, Some(key(1)), Some(env(1)), &[entry(2, None)]);
        let names: Vec<&str> = plan.set.iter().map(|m| m.name.as_str()).collect();
        // `studio` is an ssh-only entry: it gains its Fleet route.
        assert_eq!(names, ["studio", "nas"]);
        assert_eq!(plan.drop, Vec::<MachineKey>::new());
    }

    #[test]
    fn a_member_already_known_at_the_same_revision_changes_nothing() {
        let studio = member(2, "studio", 1, 4);
        let all = list(&[member(1, "mac", 1, 1), studio.clone()]);
        let plan = plan(&all, Some(key(1)), Some(env(1)), &[entry(2, Some(studio))]);
        assert_eq!(plan, Plan::default());
    }

    #[test]
    fn a_member_at_the_same_revision_keeps_the_entry_that_adopted_another_id() {
        let studio = member(2, "studio", 1, 59);
        let all = list(std::slice::from_ref(&studio));
        assert_eq!(
            plan(&all, None, None, &[entry(3, Some(studio))]),
            Plan::default()
        );
    }

    #[test]
    fn a_higher_revision_replaces_the_entry_s_route() {
        let old = member(2, "studio", 1, 1);
        let new = member(2, "studio", 1, 2);
        let all = list(std::slice::from_ref(&new));
        let plan = plan(&all, None, None, &[entry(2, Some(old))]);
        assert_eq!(plan.set, [new]);
    }

    #[test]
    fn a_member_that_left_the_list_loses_its_fleet_route_and_keeps_its_ssh_one() {
        let gone = member(3, "nas", 1, 1);
        let all = list(&[member(1, "mac", 1, 1)]);
        let plan = plan(&all, Some(key(1)), Some(env(1)), &[entry(3, Some(gone))]);
        assert_eq!(plan.drop, [key(3)]);
        assert_eq!(plan.set, Vec::<FleetMember>::new());
    }

    #[test]
    fn the_fleet_is_dialed_first_and_only_once_this_machine_has_joined() {
        assert_eq!(dial_order(true, true, true), DialOrder::FleetThenSsh);
        assert_eq!(dial_order(true, true, false), DialOrder::Fleet);
        assert_eq!(dial_order(true, false, true), DialOrder::Ssh);
        assert_eq!(dial_order(false, true, true), DialOrder::Ssh);
        assert_eq!(dial_order(true, false, false), DialOrder::Nothing);
    }

    #[test]
    fn a_connection_is_compared_only_when_both_sides_are_in_the_fleet() {
        assert!(compare_due(true, true));
        assert!(!compare_due(false, true));
        assert!(!compare_due(true, false));
    }

    #[test]
    fn rows_lead_with_this_machine_and_name_who_added_whom() {
        let all = list(&[
            member(1, "mac", 1, 1),
            member(3, "nas", 1, 1),
            member(2, "studio", 1, 1),
        ]);
        let rows = member_rows(&all, Some(key(1)), |_| MemberReach::Unreachable);
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["mac", "nas", "studio"]);
        assert_eq!(rows[0].reach, MemberReach::ThisMachine);
        // In key order: studio's key sorts before nas's.
        assert_eq!(rows[0].added, ["studio", "nas"]);
        assert_eq!(rows[1].added_by.as_deref(), Some("mac"));
        assert_eq!(rows[0].added_by, None);
    }

    #[test]
    fn a_listening_choice_round_trips_through_its_setting() {
        let chosen: Vec<IpAddr> = vec!["10.0.0.2".parse().expect("an address")];
        let setting = ListenChoice::Chosen.setting(chosen.clone(), Some(7800));
        assert_eq!(ListenChoice::of(&setting), ListenChoice::Chosen);
        assert_eq!(chosen_of(&setting), chosen);
        assert_eq!(
            ListenChoice::of(&ListenChoice::Off.setting(Vec::new(), None)),
            ListenChoice::Off
        );
        assert_eq!(
            ListenChoice::of(&ListenSetting::default()),
            ListenChoice::All
        );
    }
}
