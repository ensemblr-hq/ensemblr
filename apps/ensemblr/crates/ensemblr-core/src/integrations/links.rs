//! Issue links: which Linear teams, Linear projects and Kaneo projects a
//! repository takes its issues from (ADR 0278).
//!
//! The user's pick is in effect when there is one, else what the committed
//! `settings.toml` names. An empty list takes every issue on the Backlog, and
//! none for issue pickup, which needs something named (ADR 0275).

use serde::{Deserialize, Serialize};

use super::TeamRef;
use crate::ProjectId;

/// The most links one repository keeps for one tracker.
pub const MAX_ISSUE_LINKS: usize = 200;

/// What an [`IssueLink`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// What numbers the issues: a Linear team or a Kaneo project.
    Container,
    /// A Linear project.
    Project,
}

/// One thing a repository takes issues from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct IssueLink {
    /// What it names.
    pub kind: LinkKind,
    /// The tracker's id, or the key a settings file names it by.
    pub id: String,
    /// Its name when it was picked, for showing a link no account can name;
    /// empty for one from a settings file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The Linear teams whose issues alone it takes, each by key or id, as a
    /// settings file's `teams` narrow its `projects`; empty for every team's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub teams: Vec<String>,
}

/// The Issue links of one tracker of a repository: those the user picked in the
/// app, which every pickup of it goes by in place of the settings file's, or
/// those in effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickedLinks {
    /// The tracker.
    pub tracker: LinkTracker,
    /// The list, no issue's when it is empty; `None` for one that can't be
    /// read, which takes none either.
    pub links: Option<Vec<IssueLink>>,
}

/// The Linear project an issue is in, as an [`IssueLink`] is matched against it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinearProjectRef {
    /// Linear's id of it; `None` in a row cached before ids were kept.
    pub id: Option<String>,
    /// Its name.
    pub name: Option<String>,
}

impl IssueLink {
    /// Whether this names the Linear project with `id`, or one called `name`, in
    /// any case, as a settings file names it.
    #[must_use]
    pub fn names_project(&self, id: Option<&str>, name: Option<&str>) -> bool {
        self.kind == LinkKind::Project
            && (id == Some(self.id.as_str())
                || name.is_some_and(|name| name.to_lowercase() == self.id.to_lowercase()))
    }

    /// Whether this takes a Linear issue of `team` in `project`.
    fn takes(&self, team: &TeamRef, project: Option<&LinearProjectRef>) -> bool {
        let teams = &self.teams;
        match self.kind {
            LinkKind::Container => self.names_container(team.id.as_str(), &team.key),
            LinkKind::Project => {
                project.is_some_and(|project| {
                    self.names_project(project.id.as_deref(), project.name.as_deref())
                }) && (teams.is_empty()
                    || teams
                        .iter()
                        .any(|named| names_team(named, team.id.as_str(), &team.key)))
            }
        }
    }

    /// Whether this names the container with `id`, or the one whose numbering
    /// prefix is `key`, in any case.
    #[must_use]
    pub fn names_container(&self, id: &str, key: &str) -> bool {
        self.kind == LinkKind::Container && names_team(&self.id, id, key)
    }

    /// Which of `projects`, each Kaneo project's id and key, this names: the
    /// one with its id, else the only one with its key, in any case. One
    /// project two accounts reach counts once.
    #[must_use]
    pub fn kaneo_project<'a>(
        &self,
        projects: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> KaneoNamed<'a> {
        let mut by_key = KaneoNamed::Nothing;
        for (id, key) in projects {
            if self.kind != LinkKind::Container {
                return KaneoNamed::Nothing;
            }
            if self.id == id {
                return KaneoNamed::One(id);
            }
            if self.id.eq_ignore_ascii_case(key) {
                by_key = match by_key {
                    KaneoNamed::Nothing => KaneoNamed::One(id),
                    KaneoNamed::One(held) if held == id => by_key,
                    _ => KaneoNamed::Several,
                };
            }
        }
        by_key
    }
}

/// Whether `named` is the id `id`, or the numbering prefix `key` in any case.
#[must_use]
pub fn names_team(named: &str, id: &str, key: &str) -> bool {
    named == id || named.eq_ignore_ascii_case(key)
}

/// What a link names among Kaneo's projects ([`IssueLink::kaneo_project`]).
/// Linear differs: there a key takes the issues of every team that has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaneoNamed<'a> {
    /// The project with this id.
    One(&'a str),
    /// A key more than one project has, which so names none of them.
    Several,
    /// No project there.
    Nothing,
}

/// Which tracker a repository's links are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkTracker {
    /// Linear: teams and projects.
    Linear,
    /// Kaneo: projects, each a [`LinkKind::Container`].
    Kaneo,
}

impl LinkTracker {
    /// Both, in the order the settings show them.
    pub const ALL: [Self; 2] = [Self::Linear, Self::Kaneo];

    /// The tracker's one text form, as the store files its links.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Kaneo => "kaneo",
        }
    }

    /// Whether `links` can be kept for this tracker: at most
    /// [`MAX_ISSUE_LINKS`], each with an id, no [`LinkKind::Project`] for Kaneo,
    /// whose projects are containers, and teams only beside a Linear project.
    #[must_use]
    pub fn accepts(self, links: &[IssueLink]) -> bool {
        links.len() <= MAX_ISSUE_LINKS
            && links.iter().all(|link| {
                !link.id.trim().is_empty()
                    && (self == Self::Linear || link.kind == LinkKind::Container)
                    && (link.kind == LinkKind::Project || link.teams.is_empty())
                    && link.teams.len() <= MAX_ISSUE_LINKS
            })
    }
}

/// One change of a repository's links for one tracker, as the user made it
/// (ADR 0278).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum LinkChange {
    /// Take issues from this one too.
    Add {
        /// The link, with the tracker's id and its name.
        link: IssueLink,
    },
    /// Take none from the entry with exactly this kind and id any more.
    Remove {
        /// What the entry names.
        kind: LinkKind,
        /// Its id, or its key where a settings file named it by one.
        id: String,
    },
    /// Follow the settings file from now on.
    FollowFile,
    /// Keep the list as it is, for every clone and Machine.
    Share,
}

impl LinkChange {
    /// The list this makes of the one `in_effect`; `None` follows the settings
    /// file. Every other entry is copied as it stands, so a key a settings file
    /// names stays a key and keeps its meaning.
    #[must_use]
    pub fn apply(&self, in_effect: &[IssueLink]) -> Option<Vec<IssueLink>> {
        let mut links = in_effect.to_vec();
        match self {
            Self::Add { link } => {
                let there = |held: &IssueLink| held.kind == link.kind && held.id == link.id;
                if !in_effect.iter().any(there) {
                    links.push(link.clone());
                }
            }
            Self::Remove { kind, id } => {
                links.retain(|held| held.kind != *kind || held.id != *id);
            }
            Self::FollowFile => return None,
            Self::Share => {}
        }
        Some(links)
    }
}

/// The links a settings file's `entries` make: each a team or Kaneo project by
/// key or id, with no name.
#[must_use]
pub fn file_links(entries: &[String]) -> Vec<IssueLink> {
    entries
        .iter()
        .map(|entry| IssueLink {
            kind: LinkKind::Container,
            id: entry.clone(),
            name: String::new(),
            teams: Vec::new(),
        })
        .collect()
}

/// The links a settings file's `[linear]` makes of its `teams` and `projects`:
/// each team, or with any project each project, narrowed to those teams when the
/// file names some. Each is a key, a name or an id, as the file has it.
#[must_use]
pub fn linear_file_links(teams: &[String], projects: &[String]) -> Vec<IssueLink> {
    if projects.is_empty() {
        return file_links(teams);
    }
    projects
        .iter()
        .map(|project| IssueLink {
            kind: LinkKind::Project,
            id: project.clone(),
            name: String::new(),
            teams: teams.to_vec(),
        })
        .collect()
}

/// The Linear teams `links` name, each once and as written: a link's own team,
/// and those a link to a Linear project is narrowed to.
#[must_use]
pub fn teams_named(links: &[IssueLink]) -> Vec<&str> {
    let mut named: Vec<&str> = Vec::new();
    for link in links {
        let own = (link.kind == LinkKind::Container).then_some(&link.id);
        for team in own.into_iter().chain(&link.teams) {
            if !named.contains(&team.as_str()) {
                named.push(team);
            }
        }
    }
    named
}

/// Whether `links` may take an issue of the Linear team with `id`, whose issues
/// `key` numbers: one names the team, or names a Linear project without
/// narrowing it to other teams. No link at all takes none.
#[must_use]
pub fn links_reach_team(links: &[IssueLink], id: &str, key: &str) -> bool {
    links.iter().any(|link| match link.kind {
        LinkKind::Container => link.names_container(id, key),
        LinkKind::Project => {
            link.teams.is_empty() || link.teams.iter().any(|named| names_team(named, id, key))
        }
    })
}

/// Whether one of `links` names the Linear issue's `team` or its Linear
/// `project`. No link at all names nothing.
#[must_use]
pub fn links_name(links: &[IssueLink], team: &TeamRef, project: Option<&LinearProjectRef>) -> bool {
    links.iter().any(|link| link.takes(team, project))
}

/// Whether a repository with `links` takes a Linear issue of `team` in
/// `project`: every issue when it has none, else what [`links_name`] says.
#[must_use]
pub fn links_take(links: &[IssueLink], team: &TeamRef, project: Option<&LinearProjectRef>) -> bool {
    links.is_empty() || links_name(links, team, project)
}

/// The Projects among `repos` that take a Linear issue of `team` in `project`
/// ([`links_take`]). An issue no Project takes stays off the Backlog.
#[must_use]
pub fn takers<'a>(
    repos: impl IntoIterator<Item = (ProjectId, &'a [IssueLink])>,
    team: &TeamRef,
    project: Option<&LinearProjectRef>,
) -> Vec<ProjectId> {
    repos
        .into_iter()
        .filter(|(_, links)| links_take(links, team, project))
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests;
