//! What the Issue pickup pane offers from the connected trackers: the ready
//! markers of the declared scope, the teams and projects a scope list can
//! name, what to write for a pick, and what a typed marker is missing from.
//! A list that is unread or was cut off never says "missing".

use std::collections::BTreeSet;

use ensemblr_client::integrations::{ContainerChoice, IssueMetadata};
use ensemblr_core::automation::pickup::{PickupScope, marks};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, LinkTracker, names_team};

/// The most projects the daemon sends of one account
/// (`IssueMetadata::projects`): a table that holds this many may be cut off.
const PROJECTS_AT_MOST: usize = 250;

/// One account's tables and what the menus call its organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Table {
    pub(crate) organization: String,
    pub(crate) metadata: IssueMetadata,
}

/// What is known of one tracker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Tracker {
    /// How many accounts are connected.
    pub(crate) accounts: usize,
    /// The tables read so far.
    pub(crate) tables: Vec<Table>,
    /// An account's tables couldn't be read.
    pub(crate) failed: bool,
    /// Some account hasn't answered yet.
    pub(crate) reading: bool,
}

impl Tracker {
    /// Every connected account answered.
    pub(crate) const fn complete(&self) -> bool {
        !self.reading && !self.failed
    }

    /// Every account's containers, one per id.
    fn containers(&self) -> Vec<(&str, &ContainerChoice)> {
        let mut seen = BTreeSet::new();
        self.tables
            .iter()
            .flat_map(|table| {
                table
                    .metadata
                    .containers
                    .iter()
                    .map(|container| (table.organization.as_str(), container))
            })
            .filter(|(_, container)| seen.insert(container.id.as_str()))
            .collect()
    }
}

/// The forge's labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Labels {
    Reading,
    Failed,
    Read { names: Vec<String>, truncated: bool },
}

/// What the pane's trackers can offer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sources {
    /// The first answer about which accounts exist is still on its way.
    pub(crate) reading_accounts: bool,
    pub(crate) linear: Tracker,
    pub(crate) kaneo: Tracker,
    /// The Project's forge, when it has one.
    pub(crate) forge: Option<(Forge, Labels)>,
}

/// The containers of `tracker` that `list` claims.
fn scoped<'a>(tracker: &'a Tracker, list: &[String]) -> Vec<&'a ContainerChoice> {
    tracker
        .containers()
        .into_iter()
        .map(|(_, container)| container)
        .filter(|container| {
            let mut named = list.iter();
            named.any(|named| names_team(named, &container.id, &container.key))
        })
        .collect()
}

/// One marker the picker offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marker {
    pub(crate) name: String,
    /// The keys of the containers that have it.
    pub(crate) keys: Vec<String>,
}

/// Why a tracker's group offers nothing, or less than all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Reading,
    Unreadable,
    NoTeam,
    NoProject,
}

/// A tracker's group in the ready marker's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarkerGroup {
    pub(crate) source: IssueSource,
    pub(crate) markers: Vec<Marker>,
    pub(crate) held: Option<Held>,
}

/// The statuses of `containers`, a name once, each with the containers that
/// have it.
fn statuses(containers: &[&ContainerChoice]) -> Vec<Marker> {
    let mut markers: Vec<Marker> = Vec::new();
    for container in containers {
        for state in &container.states {
            match markers
                .iter_mut()
                .find(|held| marks(&held.name, &state.name))
            {
                Some(held) if !held.keys.contains(&container.key) => {
                    held.keys.push(container.key.clone());
                }
                Some(_) => {}
                None => markers.push(Marker {
                    name: state.name.clone(),
                    keys: vec![container.key.clone()],
                }),
            }
        }
    }
    markers
}

/// A status tracker's group, when it is connected or the scope names it.
fn status_group(
    source: IssueSource,
    tracker: &Tracker,
    list: &[String],
    reading_accounts: bool,
) -> Option<MarkerGroup> {
    if tracker.accounts == 0 && list.is_empty() && !reading_accounts {
        return None;
    }
    let markers = statuses(&scoped(tracker, list));
    let held = if reading_accounts || tracker.reading {
        Some(Held::Reading)
    } else if tracker.failed {
        Some(Held::Unreadable)
    } else if list.is_empty() {
        Some(match source {
            IssueSource::Kaneo => Held::NoProject,
            _ => Held::NoTeam,
        })
    } else {
        None
    };
    Some(MarkerGroup {
        source,
        markers,
        held,
    })
}

/// The ready marker's menu: a group per tracker that has something to say.
pub(crate) fn marker_groups(sources: &Sources, scope: &PickupScope) -> Vec<MarkerGroup> {
    let forge = sources.forge.as_ref().map(|(forge, labels)| {
        let (names, held) = match labels {
            Labels::Reading => (&[][..], Some(Held::Reading)),
            Labels::Failed => (&[][..], Some(Held::Unreadable)),
            Labels::Read { names, .. } => (names.as_slice(), None),
        };
        MarkerGroup {
            source: forge_source(*forge),
            markers: names
                .iter()
                .map(|name| Marker {
                    name: name.clone(),
                    keys: Vec::new(),
                })
                .collect(),
            held,
        }
    });
    [
        status_group(
            IssueSource::Linear,
            &sources.linear,
            &scope.linear_teams,
            sources.reading_accounts,
        ),
        status_group(
            IssueSource::Kaneo,
            &sources.kaneo,
            &scope.kaneo_projects,
            sources.reading_accounts,
        ),
        forge,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The forge's source.
pub(crate) const fn forge_source(forge: Forge) -> IssueSource {
    match forge {
        Forge::Github => IssueSource::Github,
        Forge::Gitlab => IssueSource::Gitlab,
    }
}

/// The containers whose statuses can be the ready marker: those `scope` names,
/// and every one the accounts have of a tracker that picks its issues by
/// something else, the links `picked` in the app or Linear projects alone.
pub(crate) fn reachable(
    sources: &Sources,
    scope: &PickupScope,
    picked: &[LinkTracker],
) -> PickupScope {
    let every = |tracker: &Tracker| {
        let containers = tracker.containers().into_iter();
        containers
            .map(|(_, container)| container.id.clone())
            .collect()
    };
    let no_teams = scope.linear_teams.is_empty() && !scope.linear_projects.is_empty();
    PickupScope {
        linear_teams: if picked.contains(&LinkTracker::Linear) || no_teams {
            every(&sources.linear)
        } else {
            scope.linear_teams.clone()
        },
        linear_projects: scope.linear_projects.clone(),
        kaneo_projects: if picked.contains(&LinkTracker::Kaneo) {
            every(&sources.kaneo)
        } else {
            scope.kaneo_projects.clone()
        },
    }
}

/// `scope` without the lists that the links `picked` in the app replace, so no
/// status is called missing from a team or project that doesn't count.
pub(crate) fn counting(scope: &PickupScope, picked: &[LinkTracker]) -> PickupScope {
    let kept = |list: List| {
        if picked.contains(&list.links()) {
            Vec::new()
        } else {
            list.of(scope).to_vec()
        }
    };
    PickupScope {
        linear_teams: kept(List::LinearTeams),
        linear_projects: kept(List::LinearProjects),
        kaneo_projects: kept(List::KaneoProjects),
    }
}

/// Which words the marker field is labelled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkerKind {
    Status,
    Label,
    StatusOrLabel,
}

/// The marker field's label: a status on Linear and Kaneo in scope, a label
/// on a forge, or both.
pub(crate) fn marker_kind(sources: &Sources, scope: &PickupScope) -> MarkerKind {
    let tracked = !scope.linear_teams.is_empty() || !scope.kaneo_projects.is_empty();
    match (tracked, sources.forge.is_some()) {
        (true, true) => MarkerKind::StatusOrLabel,
        (false, true) => MarkerKind::Label,
        _ => MarkerKind::Status,
    }
}

/// What the typed marker is missing from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Missing {
    /// No scoped container has a status of that name.
    Status(IssueSource),
    /// The forge has no label of that name.
    Label(IssueSource),
    /// Some scoped containers have it and others don't: the keys that don't.
    Partly {
        source: IssueSource,
        keys: Vec<String>,
    },
}

/// What a status tracker lacks of `marker`, when it was fully read.
fn status_missing(
    source: IssueSource,
    tracker: &Tracker,
    list: &[String],
    marker: &str,
) -> Option<Missing> {
    if !tracker.complete() || list.is_empty() {
        return None;
    }
    let containers = scoped(tracker, list);
    if containers.is_empty() {
        return None;
    }
    let lacking: Vec<String> = containers
        .iter()
        .filter(|container| {
            !container
                .states
                .iter()
                .any(|state| marks(marker, &state.name))
        })
        .map(|container| container.key.clone())
        .collect();
    if lacking.len() == containers.len() {
        Some(Missing::Status(source))
    } else {
        (!lacking.is_empty()).then_some(Missing::Partly {
            source,
            keys: lacking,
        })
    }
}

/// What the typed `marker` is missing from, per tracker in scope.
pub(crate) fn missing(sources: &Sources, scope: &PickupScope, marker: &str) -> Vec<Missing> {
    if marker.trim().is_empty() || sources.reading_accounts {
        return Vec::new();
    }
    let label = sources
        .forge
        .as_ref()
        .and_then(|(forge, labels)| match labels {
            Labels::Read {
                names,
                truncated: false,
            } if !names.iter().any(|name| marks(marker, name)) => {
                Some(Missing::Label(forge_source(*forge)))
            }
            _ => None,
        });
    [
        status_missing(
            IssueSource::Linear,
            &sources.linear,
            &scope.linear_teams,
            marker,
        ),
        status_missing(
            IssueSource::Kaneo,
            &sources.kaneo,
            &scope.kaneo_projects,
            marker,
        ),
        label,
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A scope list the pane edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum List {
    LinearTeams,
    LinearProjects,
    KaneoProjects,
}

impl List {
    /// The tracker whose links picked in the app count in place of this list.
    pub(crate) const fn links(self) -> LinkTracker {
        match self {
            Self::LinearTeams | Self::LinearProjects => LinkTracker::Linear,
            Self::KaneoProjects => LinkTracker::Kaneo,
        }
    }

    /// The entries `scope` holds in this list.
    pub(crate) fn of(self, scope: &PickupScope) -> &[String] {
        match self {
            Self::LinearTeams => &scope.linear_teams,
            Self::LinearProjects => &scope.linear_projects,
            Self::KaneoProjects => &scope.kaneo_projects,
        }
    }

    /// `scope` with this list holding `entries`.
    pub(crate) fn replaced(self, scope: &PickupScope, entries: Vec<String>) -> PickupScope {
        let mut scope = scope.clone();
        match self {
            Self::LinearTeams => scope.linear_teams = entries,
            Self::LinearProjects => scope.linear_projects = entries,
            Self::KaneoProjects => scope.kaneo_projects = entries,
        }
        scope
    }

    /// The tracker this list scopes.
    pub(crate) fn tracker(self, sources: &Sources) -> &Tracker {
        match self {
            Self::LinearTeams | Self::LinearProjects => &sources.linear,
            Self::KaneoProjects => &sources.kaneo,
        }
    }
}

/// One thing a scope list can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) label: String,
    /// The organization, when two share the label.
    pub(crate) detail: String,
    /// What the file gets.
    pub(crate) value: String,
    /// The id the entry may already be spelled with.
    id: String,
    /// The key or name the entry may already be spelled with.
    plain: String,
}

impl Candidate {
    /// Whether the file's `entry` names this.
    fn named_by(&self, entry: &str) -> bool {
        entry == self.id || (self.value == self.plain && entry.eq_ignore_ascii_case(&self.plain))
    }
}

/// The containers of `tracker` as candidates: the key, or the id when two
/// containers use the key.
fn containers(tracker: &Tracker) -> Vec<Candidate> {
    let containers = tracker.containers();
    containers
        .iter()
        .map(|(organization, container)| {
            let shared = containers
                .iter()
                .filter(|(_, other)| other.key.eq_ignore_ascii_case(&container.key))
                .count()
                > 1;
            Candidate {
                label: format!("{} {}", container.key, container.name),
                detail: if shared {
                    (*organization).to_owned()
                } else {
                    String::new()
                },
                value: if shared {
                    container.id.clone()
                } else {
                    container.key.clone()
                },
                id: container.id.clone(),
                plain: container.key.clone(),
            }
        })
        .collect()
}

/// Linear's projects as candidates: the name, or the id when two projects
/// share it.
fn linear_projects(tracker: &Tracker) -> Vec<Candidate> {
    let mut seen = BTreeSet::new();
    let projects: Vec<(&str, &str, &str)> = tracker
        .tables
        .iter()
        .flat_map(|table| {
            table.metadata.projects.iter().map(|project| {
                (
                    table.organization.as_str(),
                    project.id.as_str(),
                    project.name.as_str(),
                )
            })
        })
        .filter(|(_, id, _)| seen.insert(*id))
        .collect();
    projects
        .iter()
        .map(|(organization, id, name)| {
            let shared = projects
                .iter()
                .filter(|(_, _, other)| other.eq_ignore_ascii_case(name))
                .count()
                > 1;
            Candidate {
                label: (*name).to_owned(),
                detail: if shared {
                    (*organization).to_owned()
                } else {
                    String::new()
                },
                value: if shared { *id } else { *name }.to_owned(),
                id: (*id).to_owned(),
                plain: (*name).to_owned(),
            }
        })
        .collect()
}

/// Everything `list` can name.
fn candidates(list: List, sources: &Sources) -> Vec<Candidate> {
    match list {
        List::LinearTeams => containers(&sources.linear),
        List::LinearProjects => linear_projects(&sources.linear),
        List::KaneoProjects => containers(&sources.kaneo),
    }
}

/// What `list` can still take: everything no entry of `scope` names already.
pub(crate) fn addable(list: List, sources: &Sources, scope: &PickupScope) -> Vec<Candidate> {
    let entries = list.of(scope);
    candidates(list, sources)
        .into_iter()
        .filter(|candidate| !entries.iter().any(|entry| candidate.named_by(entry)))
        .collect()
}

/// A scope entry as its chip shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Chip {
    /// The name the entry stands for, or the entry as written.
    pub(crate) label: String,
    /// No connected account has it.
    pub(crate) unknown: bool,
}

/// `scope`'s entries of `list` as chips. An entry is unknown only when every
/// account answered with its whole list and nothing is called that: a key or
/// name two share is ambiguous, not unknown, and a list at
/// [`PROJECTS_AT_MOST`] may hold less than the account has.
pub(crate) fn chips(list: List, sources: &Sources, scope: &PickupScope) -> Vec<Chip> {
    let known = candidates(list, sources);
    let tracker = list.tracker(sources);
    let cut_off = list == List::LinearProjects
        && tracker
            .tables
            .iter()
            .any(|table| table.metadata.projects.len() >= PROJECTS_AT_MOST);
    let complete = !sources.reading_accounts && tracker.complete() && !cut_off;
    list.of(scope)
        .iter()
        .map(
            |entry| match known.iter().find(|candidate| candidate.named_by(entry)) {
                Some(candidate) => Chip {
                    label: candidate.label.clone(),
                    unknown: false,
                },
                None => Chip {
                    label: entry.clone(),
                    unknown: complete
                        && !known
                            .iter()
                            .any(|candidate| candidate.plain.eq_ignore_ascii_case(entry)),
                },
            },
        )
        .collect()
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::expect_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    //! Fixtures the choices tests and scenes share.

    use ensemblr_client::integrations::{NamedChoice, StateChoice};
    use ensemblr_core::integrations::Person;

    use super::{ContainerChoice, IssueMetadata, Table, Tracker};

    /// A team or Kaneo project `key` called `name`, with `states`.
    pub(crate) fn container(id: &str, key: &str, name: &str, states: &[&str]) -> ContainerChoice {
        ContainerChoice {
            id: id.to_owned(),
            key: key.to_owned(),
            name: name.to_owned(),
            organization: None,
            states: states
                .iter()
                .map(|state| StateChoice {
                    id: (*state).to_owned(),
                    name: (*state).to_owned(),
                    state: None,
                })
                .collect(),
        }
    }

    /// The tables of one organization called `organization`.
    pub(crate) fn table(
        organization: &str,
        containers: Vec<ContainerChoice>,
        projects: &[(&str, &str)],
    ) -> Table {
        Table {
            organization: organization.to_owned(),
            metadata: IssueMetadata {
                account: "00000000-0000-0000-0000-000000000001"
                    .parse()
                    .expect("an account id"),
                viewer: Person {
                    id: "me".to_owned(),
                    name: "Ada".to_owned(),
                },
                containers,
                users: Vec::new(),
                projects: projects
                    .iter()
                    .map(|(id, name)| NamedChoice {
                        id: (*id).to_owned(),
                        name: (*name).to_owned(),
                    })
                    .collect(),
                labels: Vec::new(),
            },
        }
    }

    /// A tracker with one account per table, all read.
    pub(crate) fn read(tables: Vec<Table>) -> Tracker {
        Tracker {
            accounts: tables.len(),
            tables,
            failed: false,
            reading: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{container, read, table};
    use super::*;

    /// Two Linear organizations, both with a team `WEB`.
    fn sources() -> Sources {
        Sources {
            linear: read(vec![
                table(
                    "Acme",
                    vec![
                        container("team-web", "WEB", "Website", &["Todo", "Ready for agent"]),
                        container(
                            "team-api",
                            "API",
                            "API Platform",
                            &["ready for Agent", "Done"],
                        ),
                    ],
                    &[("p1", "Website")],
                ),
                table(
                    "Other",
                    vec![container("team-other", "WEB", "Web too", &["Todo"])],
                    &[("p2", "Website"), ("p3", "Mobile")],
                ),
            ]),
            ..Sources::default()
        }
    }

    /// A scope naming the Linear teams `keys`.
    fn scope(keys: &[&str]) -> PickupScope {
        PickupScope {
            linear_teams: keys.iter().map(|key| (*key).to_owned()).collect(),
            ..PickupScope::default()
        }
    }

    #[test]
    fn a_status_of_two_teams_is_one_choice() {
        let groups = marker_groups(&sources(), &scope(&["team-web", "API"]));

        let [linear] = groups.as_slice() else {
            panic!("one group: {groups:?}");
        };
        let ready: Vec<&Marker> = linear
            .markers
            .iter()
            .filter(|marker| marks(&marker.name, "ready for agent"))
            .collect();
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].keys, ["WEB", "API"]);
    }

    #[test]
    fn a_key_of_two_organizations_is_written_as_its_id() {
        let sources = sources();
        let offered = addable(List::LinearTeams, &sources, &PickupScope::default());

        let values: Vec<(&str, &str)> = offered
            .iter()
            .map(|candidate| (candidate.value.as_str(), candidate.detail.as_str()))
            .collect();
        assert_eq!(
            values,
            [("team-web", "Acme"), ("API", ""), ("team-other", "Other")]
        );
        let projects = addable(List::LinearProjects, &sources, &PickupScope::default());
        let values: Vec<&str> = projects.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(values, ["p1", "p2", "Mobile"]);
    }

    #[test]
    fn a_chip_shows_an_id_as_its_name_and_drops_it_from_the_menu() {
        let sources = sources();
        let scope = scope(&["team-web", "API", "GONE"]);

        let shown = chips(List::LinearTeams, &sources, &scope);

        let labels: Vec<(&str, bool)> = shown
            .iter()
            .map(|chip| (chip.label.as_str(), chip.unknown))
            .collect();
        assert_eq!(
            labels,
            [
                ("WEB Website", false),
                ("API API Platform", false),
                ("GONE", true)
            ]
        );
        assert_eq!(addable(List::LinearTeams, &sources, &scope).len(), 1);
    }

    #[test]
    fn an_unread_list_never_says_missing() {
        let marker = "Nowhere";
        let teams = scope(&["API"]);
        let read = sources();
        let failed = Sources {
            linear: Tracker {
                failed: true,
                ..read.linear.clone()
            },
            forge: Some((
                Forge::Github,
                Labels::Read {
                    names: vec!["bug".to_owned()],
                    truncated: true,
                },
            )),
            ..Sources::default()
        };

        assert_eq!(
            missing(&read, &teams, marker),
            [Missing::Status(IssueSource::Linear)]
        );
        assert_eq!(missing(&failed, &teams, marker), []);
        assert_eq!(
            chips(List::LinearTeams, &failed, &scope(&["GONE"]))[0],
            Chip {
                label: "GONE".to_owned(),
                unknown: false
            }
        );
    }

    #[test]
    fn a_shared_key_is_ambiguous_and_a_cut_off_list_knows_of_no_absence() {
        let unknown = |list, sources: &Sources, scope: &PickupScope| {
            let chips = chips(list, sources, scope);
            chips.iter().map(|chip| chip.unknown).collect::<Vec<_>>()
        };
        let listed = scope(&["WEB", "NONE"]);
        assert_eq!(
            unknown(List::LinearTeams, &sources(), &listed),
            [false, true]
        );

        let written = PickupScope {
            linear_projects: vec!["Elsewhere".to_owned()],
            ..PickupScope::default()
        };
        let holding = |projects: usize| {
            let ids: Vec<String> = (0..projects).map(|n| format!("p{n}")).collect();
            let projects: Vec<(&str, &str)> =
                ids.iter().map(|id| (id.as_str(), id.as_str())).collect();
            Sources {
                linear: read(vec![table("Acme", Vec::new(), &projects)]),
                ..Sources::default()
            }
        };
        let whole = holding(PROJECTS_AT_MOST - 1);
        assert_eq!(unknown(List::LinearProjects, &whole, &written), [true]);
        let cut_off = holding(PROJECTS_AT_MOST);
        assert_eq!(unknown(List::LinearProjects, &cut_off, &written), [false]);
    }

    #[test]
    fn a_marker_in_some_teams_names_the_others() {
        assert_eq!(
            missing(&sources(), &scope(&["team-web", "API"]), "todo"),
            [Missing::Partly {
                source: IssueSource::Linear,
                keys: vec!["API".to_owned()]
            }]
        );
    }

    #[test]
    fn a_status_is_offered_of_every_team_once_links_are_picked_or_only_projects_named() {
        let sources = sources();
        let groups = |scope: &PickupScope, picked: &[LinkTracker]| {
            marker_groups(&sources, &reachable(&sources, scope, picked))
                .iter()
                .flat_map(|group| &group.markers)
                .flat_map(|marker| marker.keys.clone())
                .collect::<BTreeSet<String>>()
        };
        let all = BTreeSet::from(["API".to_owned(), "WEB".to_owned()]);
        let api = scope(&["API"]);
        assert_eq!(groups(&api, &[]), BTreeSet::from(["API".to_owned()]));
        assert_eq!(groups(&api, &[LinkTracker::Linear]), all);
        let mobile = PickupScope {
            linear_projects: vec!["Mobile".to_owned()],
            ..PickupScope::default()
        };
        assert_eq!(groups(&mobile, &[]), all);
        assert_eq!(groups(&PickupScope::default(), &[]), BTreeSet::new());
    }

    #[test]
    fn a_status_the_files_teams_lack_isnt_missing_once_links_are_picked() {
        let sources = sources();
        let api = scope(&["API"]);
        let said = |picked: &[LinkTracker]| missing(&sources, &counting(&api, picked), "Nowhere");
        assert_eq!(said(&[]), [Missing::Status(IssueSource::Linear)]);
        assert_eq!(said(&[LinkTracker::Kaneo]), said(&[]));
        assert_eq!(said(&[LinkTracker::Linear]), []);
    }

    #[test]
    fn a_missing_label_is_said_of_a_whole_list_only() {
        let sources = Sources {
            forge: Some((
                Forge::Github,
                Labels::Read {
                    names: vec!["ready".to_owned()],
                    truncated: false,
                },
            )),
            ..Sources::default()
        };
        let scope = PickupScope::default();

        assert_eq!(missing(&sources, &scope, "Ready"), []);
        assert_eq!(
            missing(&sources, &scope, "triaged"),
            [Missing::Label(IssueSource::Github)]
        );
        assert_eq!(marker_kind(&sources, &scope), MarkerKind::Label);
        assert_eq!(
            marker_kind(&sources, &self::scope(&["WEB"])),
            MarkerKind::StatusOrLabel
        );
    }
}
