//! Issue links: which Linear teams, Linear projects and Kaneo projects a
//! repository takes its issues from (ADR 0276).
//!
//! The user's pick is in effect when there is one, else what the committed
//! `settings.toml` names. An empty list takes every issue.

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
}

impl IssueLink {
    /// Whether this names the container with `id`, or the one whose numbering
    /// prefix is `key`, in any case.
    #[must_use]
    pub fn names_container(&self, id: &str, key: &str) -> bool {
        self.kind == LinkKind::Container && (self.id == id || self.id.eq_ignore_ascii_case(key))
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
    /// [`MAX_ISSUE_LINKS`], each with an id, and no [`LinkKind::Project`] for
    /// Kaneo, whose projects are containers.
    #[must_use]
    pub fn accepts(self, links: &[IssueLink]) -> bool {
        links.len() <= MAX_ISSUE_LINKS
            && links.iter().all(|link| {
                !link.id.trim().is_empty()
                    && (self == Self::Linear || link.kind == LinkKind::Container)
            })
    }
}

/// One change of a repository's links for one tracker, as the user made it
/// (ADR 0276).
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
        })
        .collect()
}

/// Whether one of `links` names the Linear issue's `team`, or its Linear
/// `project` by id. No link at all names nothing.
#[must_use]
pub fn links_name(links: &[IssueLink], team: &TeamRef, project: Option<&str>) -> bool {
    links.iter().any(|link| match link.kind {
        LinkKind::Container => link.names_container(team.id.as_str(), &team.key),
        LinkKind::Project => project == Some(link.id.as_str()),
    })
}

/// Whether a repository with `links` takes a Linear issue of `team` in
/// `project`: every issue when it has none, else what [`links_name`] says.
#[must_use]
pub fn links_take(links: &[IssueLink], team: &TeamRef, project: Option<&str>) -> bool {
    links.is_empty() || links_name(links, team, project)
}

/// The Projects among `repos` that take a Linear issue of `team` in `project`
/// ([`links_take`]). An issue no Project takes stays off the Backlog.
#[must_use]
pub fn takers<'a>(
    repos: impl IntoIterator<Item = (ProjectId, &'a [IssueLink])>,
    team: &TeamRef,
    project: Option<&str>,
) -> Vec<ProjectId> {
    repos
        .into_iter()
        .filter(|(_, links)| links_take(links, team, project))
        .map(|(id, _)| id)
        .collect()
}

#[cfg(test)]
mod tests;
