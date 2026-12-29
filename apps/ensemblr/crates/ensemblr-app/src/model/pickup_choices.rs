//! What the Issue pickup pane offers from the connected trackers: the ready
//! markers of what the Issue links in effect take, the teams and projects a scope list can
//! name, what to write for a pick, and what a typed marker is missing from.
//! A list that is unread or was cut off never says "missing".

use std::collections::BTreeSet;

use ensemblr_client::PickupLinks;
use ensemblr_client::integrations::{ContainerChoice, IssueMetadata, LinkRow};
use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    IssueLink, IssueSource, KaneoNamed, LinkKind, LinkTracker, links_reach_team,
};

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
    /// The links in effect the daemon `listed`: the user's pick in the app for
    /// a tracker, else what the settings file names, with or without a pickup
    /// declared. A tracker it leaves out has nothing named.
    pub(crate) fn of(listed: &[PickupLinks]) -> Self {
        let in_effect = |tracker| {
            let held = listed.iter().find(|links| links.tracker == tracker);
            let linked = |rows: &Vec<LinkRow>| rows.iter().map(as_link).collect();
            InEffect {
                picked: held.is_some_and(|held| held.picked),
                links: held.map_or_else(|| Some(Vec::new()), |held| held.rows.as_ref().map(linked)),
            }
        };
        Self {
            linear: in_effect(LinkTracker::Linear),
            kaneo: in_effect(LinkTracker::Kaneo),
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
            match markers.iter_mut().find(|held| marks(&held.name, name)) {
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
mod tests;
