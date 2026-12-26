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
