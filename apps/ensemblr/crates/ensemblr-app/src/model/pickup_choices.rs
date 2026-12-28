//! What the Issue pickup pane offers from the connected trackers: the ready
//! markers of what the Issue links in effect take, the teams and projects a scope list can
//! name, what to write for a pick, and what a typed marker is missing from.
//! A list that is unread or was cut off never says "missing".

use std::collections::BTreeSet;

use ensemblr_client::PickupLinks;
use ensemblr_client::integrations::{ContainerChoice, IssueMetadata, LinkRow};
use ensemblr_core::automation::pickup::{PickupScope, marks};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    IssueLink, IssueSource, KaneoNamed, LinkKind, LinkTracker, file_links, linear_file_links,
    links_reach_team,
};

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

/// The Issue links a pickup goes by for one tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InEffect {
    /// They; `None` for a pick that can't be read, which takes no issue.
    links: Option<Vec<IssueLink>>,
    /// The user picked them in the app, so the file's list doesn't count.
    picked: bool,
}

impl InEffect {
    /// What is linked; nothing for a pick that can't be read.
    fn links(&self) -> &[IssueLink] {
        self.links.as_deref().unwrap_or_default()
    }

    /// Whether they are the file's and name nothing.
    fn unnamed(&self) -> bool {
        !self.picked && self.links().is_empty()
    }
}

/// The Issue links a pickup goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Links {
    linear: InEffect,
    kaneo: InEffect,
}

impl Links {
    /// The links of the daemon's `listed` that the user picked in the app, else
    /// those the file's `scope` makes, by the rule the daemon goes by.
    pub(crate) fn of(scope: &PickupScope, listed: &[PickupLinks]) -> Self {
        let in_effect = |tracker, file| {
            let mut picks = listed.iter().filter(|links| links.picked);
            let pick = picks.find(|links| links.tracker == tracker);
            let linked = |rows: &Vec<LinkRow>| rows.iter().map(as_link).collect();
            InEffect {
                picked: pick.is_some(),
                links: pick.map_or(Some(file), |pick| pick.rows.as_ref().map(linked)),
            }
        };
        let linear = linear_file_links(&scope.linear_teams, &scope.linear_projects);
        Self {
            linear: in_effect(LinkTracker::Linear, linear),
            kaneo: in_effect(LinkTracker::Kaneo, file_links(&scope.kaneo_projects)),
        }
    }
}

/// The link `row` shows.
fn as_link(row: &LinkRow) -> IssueLink {
    IssueLink {
        kind: row.kind,
        id: row.id.clone(),
        name: row.name.clone().unwrap_or_default(),
        teams: row.teams.clone(),
    }
}

/// The containers of `source`'s `tracker` that `links` may take an issue of:
/// for a Linear project linked for every team, all of them, since the lists
/// don't say which teams it is in.
fn reached<'a>(
    source: IssueSource,
    tracker: &'a Tracker,
    links: &[IssueLink],
) -> Vec<&'a ContainerChoice> {
    let containers: Vec<&ContainerChoice> = tracker
        .containers()
        .into_iter()
        .map(|(_, container)| container)
        .collect();
    let all = || containers.iter().map(|c| (c.id.as_str(), c.key.as_str()));
    let named: BTreeSet<&str> = if source == IssueSource::Kaneo {
        let one = |link: &IssueLink| match link.kaneo_project(all()) {
            KaneoNamed::One(id) => Some(id),
            KaneoNamed::Several | KaneoNamed::Nothing => None,
        };
        links.iter().filter_map(one).collect()
    } else {
        all()
            .filter(|(id, key)| links_reach_team(links, id, key))
            .map(|(id, _)| id)
            .collect()
    };
    containers
        .iter()
        .filter(|container| named.contains(container.id.as_str()))
        .copied()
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
    /// Every link was removed in the app, whose pick counts.
    NonePicked,
    /// The pick made in the app can't be read.
    LinksUnreadable,
}

/// A tracker's group in the ready marker's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarkerGroup {
    pub(crate) source: IssueSource,
    pub(crate) markers: Vec<Marker>,
    pub(crate) held: Option<Held>,
}

/// The names of the statuses of `container` an issue can be ready in: not the
/// completed, canceled and duplicate ones, nor a final Kaneo column, which a
/// pickup skips.
fn open_statuses(container: &ContainerChoice) -> impl Iterator<Item = &str> {
    let open = container.states.iter().filter(|state| !state.closed);
    open.map(|state| state.name.as_str())
}

/// The open statuses of `containers`, a name once, each with the containers
/// that have it.
fn statuses(containers: &[&ContainerChoice]) -> Vec<Marker> {
    let mut markers: Vec<Marker> = Vec::new();
    for container in containers {
        for name in open_statuses(container) {
            match markers.iter_mut().find(|held| marks(&held.name, name))
            {
                Some(held) if !held.keys.contains(&container.key) => {
                    held.keys.push(container.key.clone());
                }
                Some(_) => {}
                None => markers.push(Marker {
                    name: name.to_owned(),
                    keys: vec![container.key.clone()],
                }),
            }
        }
    }
    markers
}

/// A status tracker's group, when it is connected or `in_effect` names
/// something of it.
fn status_group(
    source: IssueSource,
    tracker: &Tracker,
    in_effect: &InEffect,
    reading_accounts: bool,
) -> Option<MarkerGroup> {
    let links = in_effect.links();
    if tracker.accounts == 0 && links.is_empty() && !reading_accounts {
        return None;
    }
    let markers = statuses(&reached(source, tracker, links));
    let held = if reading_accounts || tracker.reading {
        Some(Held::Reading)
    } else if tracker.failed {
        Some(Held::Unreadable)
    } else if in_effect.links.is_none() {
        Some(Held::LinksUnreadable)
    } else if in_effect.unnamed() {
        Some(match source {
            IssueSource::Kaneo => Held::NoProject,
            _ => Held::NoTeam,
        })
    } else {
        links.is_empty().then_some(Held::NonePicked)
    };
    Some(MarkerGroup {
        source,
        markers,
        held,
    })
}

/// The ready marker's menu: a group per tracker that has something to say, with
/// the open statuses of what `links` may take issues of.
pub(crate) fn marker_groups(sources: &Sources, links: &Links) -> Vec<MarkerGroup> {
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
            &links.linear,
            sources.reading_accounts,
        ),
        status_group(
            IssueSource::Kaneo,
            &sources.kaneo,
            &links.kaneo,
            sources.reading_accounts,
        ),
        forge,
    ]
    .into_iter()
    .flatten()
    .filter(|group| !group.markers.is_empty() || group.held.is_some())
    .collect()
}

/// The forge's source.
pub(crate) const fn forge_source(forge: Forge) -> IssueSource {
    match forge {
        Forge::Github => IssueSource::Github,
        Forge::Gitlab => IssueSource::Gitlab,
    }
}

/// Which words the marker field is labelled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkerKind {
    Status,
    Label,
    StatusOrLabel,
}

/// The marker field's label: a status on Linear and Kaneo where `links` name
/// something, a label on a forge, or both.
pub(crate) fn marker_kind(sources: &Sources, links: &Links) -> MarkerKind {
    let tracked = !links.linear.links().is_empty() || !links.kaneo.links().is_empty();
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

/// What a status tracker lacks of `marker`, when it was fully read. Of a Linear
/// project linked for every team it says nothing: which teams it is in isn't
/// known.
fn status_missing(
    source: IssueSource,
    tracker: &Tracker,
    links: &[IssueLink],
    marker: &str,
) -> Option<Missing> {
    let of_any_team = |link: &IssueLink| link.kind == LinkKind::Project && link.teams.is_empty();
    if !tracker.complete() || links.iter().any(of_any_team) {
        return None;
    }
    let containers = reached(source, tracker, links);
    if containers.is_empty() {
        return None;
    }
    let lacking: Vec<String> = containers
        .iter()
        .filter(|container| !open_statuses(container).any(|name| marks(marker, name)))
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

/// What the typed `marker` is missing from, per tracker `links` take issues of.
pub(crate) fn missing(sources: &Sources, links: &Links, marker: &str) -> Vec<Missing> {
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
            links.linear.links(),
            marker,
        ),
        status_missing(
            IssueSource::Kaneo,
            &sources.kaneo,
            links.kaneo.links(),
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
                    closed: false,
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

    /// The links the file's `scope` makes, with nothing picked in the app.
    fn filed(scope: &PickupScope) -> Links {
        Links::of(scope, &[])
    }

    /// The links in effect once `links` are picked for `tracker` in the app, over
    /// a file that names the Linear team `API`; `None` for a pick that can't be
    /// read.
    fn picked(tracker: LinkTracker, links: Option<Vec<IssueLink>>) -> Links {
        let row = |link: IssueLink| LinkRow {
            teams: link.teams,
            ..crate::model::pickup::testing::link(link.kind, &link.id, &[])
        };
        let rows = links.map(|links| links.into_iter().map(row).collect());
        let picks = PickupLinks {
            tracker,
            picked: true,
            rows,
        };
        Links::of(&scope(&["API"]), &[picks])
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
        let groups = marker_groups(&sources(), &filed(&scope(&["team-web", "API"])));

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
            missing(&read, &filed(&teams), marker),
            [Missing::Status(IssueSource::Linear)]
        );
        assert_eq!(missing(&failed, &filed(&teams), marker), []);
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
            missing(&sources(), &filed(&scope(&["team-web", "API"])), "todo"),
            [Missing::Partly {
                source: IssueSource::Linear,
                keys: vec!["API".to_owned()]
            }]
        );
    }

    /// The keys of the containers whose statuses the marker menu offers by
    /// `links`, and why a group is short.
    fn offered(sources: &Sources, links: &Links) -> (BTreeSet<String>, Vec<Held>) {
        let groups = marker_groups(sources, links);
        let markers = groups.iter().flat_map(|group| &group.markers);
        (
            markers.flat_map(|marker| marker.keys.clone()).collect(),
            groups.iter().filter_map(|group| group.held).collect(),
        )
    }

    #[test]
    fn a_status_is_offered_of_what_the_links_in_effect_take_alone() {
        let sources = sources();
        let keys = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect();
        let linear = |links| offered(&sources, &picked(LinkTracker::Linear, links));
        let owned = |text: &str| vec![text.to_owned()];

        let api = scope(&["API"]);
        assert_eq!(offered(&sources, &filed(&api)), (keys(&["API"]), vec![]));
        assert_eq!(
            linear(Some(file_links(&owned("team-web")))),
            (keys(&["WEB"]), vec![]),
            "the pick counts and the file doesn't"
        );
        let narrowed = linear_file_links(&owned("API"), &owned("p1"));
        assert_eq!(linear(Some(narrowed)), (keys(&["API"]), vec![]));
        let anywhere = linear_file_links(&[], &owned("p1"));
        assert_eq!(linear(Some(anywhere)), (keys(&["API", "WEB"]), vec![]));
        assert_eq!(linear(Some(vec![])), (keys(&[]), vec![Held::NonePicked]));
        assert_eq!(linear(None), (keys(&[]), vec![Held::LinksUnreadable]));
        assert_eq!(
            offered(&sources, &filed(&PickupScope::default())),
            (keys(&[]), vec![Held::NoTeam])
        );
    }

    #[test]
    fn a_kaneo_status_is_offered_of_the_picked_projects_alone() {
        let project = |id, key, state| container(id, key, key, &[state]);
        let sources = Sources {
            kaneo: read(vec![
                table(
                    "Acme",
                    vec![project("k1", "WEB", "Todo"), project("k2", "API", "Ready")],
                    &[],
                ),
                table("Other", vec![project("k3", "WEB", "Next")], &[]),
            ]),
            ..Sources::default()
        };
        let by = |id: &str| {
            let links = Some(file_links(&[id.to_owned()]));
            offered(&sources, &picked(LinkTracker::Kaneo, links)).0
        };
        assert_eq!(by("k2"), BTreeSet::from(["API".to_owned()]));
        assert_eq!(by("WEB"), BTreeSet::new(), "a key two projects share");
    }

    #[test]
    fn a_status_is_missing_from_the_picked_teams_and_not_from_the_files() {
        let sources = sources();
        let said = |links: &Links| missing(&sources, links, "Done");
        let linear = |links| picked(LinkTracker::Linear, Some(links));
        assert_eq!(said(&filed(&scope(&["API"]))), []);
        assert_eq!(
            said(&linear(file_links(&["team-web".to_owned()]))),
            [Missing::Status(IssueSource::Linear)]
        );
        assert_eq!(said(&linear(vec![])), []);
        assert_eq!(
            said(&linear(linear_file_links(&[], &["p1".to_owned()]))),
            [],
            "which teams a Linear project is in isn't known"
        );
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
        let none = filed(&PickupScope::default());

        assert_eq!(missing(&sources, &none, "Ready"), []);
        assert_eq!(
            missing(&sources, &none, "triaged"),
            [Missing::Label(IssueSource::Github)]
        );
        assert_eq!(marker_kind(&sources, &none), MarkerKind::Label);
        assert_eq!(
            marker_kind(&sources, &filed(&scope(&["WEB"]))),
            MarkerKind::StatusOrLabel
        );
    }

    /// A Linear team `key` with `states`, each a status's name and whether it
    /// is closed.
    fn team(key: &str, states: &[(&str, bool)]) -> ContainerChoice {
        let names: Vec<&str> = states.iter().map(|(name, _)| *name).collect();
        let mut team = container(&format!("team-{key}"), key, key, &names);
        for (choice, (_, closed)) in team.states.iter_mut().zip(states) {
            choice.closed = *closed;
        }
        team
    }

    #[test]
    fn closed_statuses_are_not_offered_and_a_saved_one_is_reported_missing() {
        let web = team(
            "WEB",
            &[
                ("Todo", false),
                ("Ready", false),
                ("Done", true),
                ("Duplicate", true),
                ("Parked", true),
            ],
        );
        let api = team("API", &[("Parked", false)]);
        let sources = Sources {
            linear: read(vec![table("Acme", vec![web, api], &[])]),
            ..Sources::default()
        };
        let links = filed(&scope(&["WEB", "API"]));

        let groups = marker_groups(&sources, &links);
        let offered: Vec<(&str, Vec<&str>)> = groups[0]
            .markers
            .iter()
            .map(|marker| {
                (
                    marker.name.as_str(),
                    marker.keys.iter().map(String::as_str).collect(),
                )
            })
            .collect();

        assert_eq!(
            offered,
            [
                ("Todo", vec!["WEB"]),
                ("Ready", vec!["WEB"]),
                ("Parked", vec!["API"]),
            ]
        );
        assert_eq!(
            missing(&sources, &links, "Done"),
            [Missing::Status(IssueSource::Linear)]
        );
    }

    #[test]
    fn a_tracker_with_only_closed_statuses_has_no_group() {
        let sources = Sources {
            linear: read(vec![table(
                "Acme",
                vec![team("WEB", &[("Done", true)])],
                &[],
            )]),
            ..Sources::default()
        };

        assert_eq!(marker_groups(&sources, &filed(&scope(&["WEB"]))), []);
    }
}
