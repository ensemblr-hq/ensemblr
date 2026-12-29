//! Stable tracker identities published by each Machine's pickups.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// An issue source; names are for display, identities decide overlap.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum TakesFrom {
    /// All issues of a Linear team.
    LinearTeam {
        /// Linear organization id.
        organization: String,
        /// Team id.
        id: String,
        /// Team name for display.
        name: String,
    },
    /// A Linear project, optionally narrowed to teams.
    LinearProject {
        /// Linear organization id.
        organization: String,
        /// Project id.
        id: String,
        /// Project name for display.
        name: String,
        /// Allowed team ids; empty means every team.
        teams: BTreeSet<String>,
    },
    /// Issues of one Kaneo project.
    KaneoProject {
        /// Kaneo organization identity.
        organization: String,
        /// Project id.
        id: String,
        /// Project name for display.
        name: String,
    },
    /// Issues shown by a forge repository, including its parent or aliases.
    Forge {
        /// Normalized host/path, compared without regard to case.
        /// Empty is reserved for work nobody can attribute: it meets no source,
        /// is published under its Workspace's name and holds every scope.
        repository: String,
    },
}

impl TakesFrom {
    /// Whether this stands for work nobody can attribute, the reserved forge
    /// domain with no name, whose row is named after a Workspace.
    #[must_use]
    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Forge { repository } if repository.is_empty())
    }
}

impl fmt::Display for TakesFrom {
    /// Writes what it is and its name, in English and without the trackers' ids,
    /// for the CLI and a run's record.
    ///
    /// # Errors
    ///
    /// A formatter error when `formatter` can't be written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, name) = match self {
            Self::LinearTeam { name, .. } => ("Linear team", name),
            Self::LinearProject { name, .. } => ("Linear project", name),
            Self::KaneoProject { name, .. } => ("Kaneo project", name),
            Self::Forge { repository } => ("forge repository", repository),
        };
        write!(formatter, "{kind} {name}")
    }
}

use super::{FleetList, Held, MachineKey, for_repository, selected, stopping};

impl TakesFrom {
    /// Returns whether `self` and `other` can contain one issue, using stable ids.
    fn meets(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::LinearTeam { .. }, Self::LinearTeam { .. })
            | (Self::KaneoProject { .. }, Self::KaneoProject { .. }) => {
                self.identity() == other.identity()
            }
            (Self::LinearProject { teams: a, .. }, Self::LinearProject { teams: b, .. }) => {
                self.identity() == other.identity()
                    && (a.is_empty() || b.is_empty() || !a.is_disjoint(b))
            }
            (Self::Forge { repository: a }, Self::Forge { repository: b }) => {
                !a.is_empty() && a.to_lowercase() == b.to_lowercase()
            }
            _ => self.team_meets(other) || other.team_meets(self),
        }
    }

    /// Returns the organization and tracker id of `self`, absent for a forge.
    fn identity(&self) -> Option<(&str, &str)> {
        match self {
            Self::LinearTeam {
                organization, id, ..
            }
            | Self::LinearProject {
                organization, id, ..
            }
            | Self::KaneoProject {
                organization, id, ..
            } => Some((organization, id)),
            Self::Forge { .. } => None,
        }
    }

    /// Returns whether this Linear team can share an issue with project `other`.
    fn team_meets(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::LinearTeam {
                    organization: a,
                    id,
                    ..
                },
                Self::LinearProject {
                    organization: b,
                    teams,
                    ..
                },
            ) => a == b && (teams.is_empty() || teams.contains(id)),
            _ => false,
        }
    }
}

/// Returns the first shared source between `ours` and `theirs`, for display.
fn overlap<'a>(
    ours: impl IntoIterator<Item = &'a TakesFrom>,
    theirs: &BTreeSet<TakesFrom>,
) -> Option<TakesFrom> {
    ours.into_iter()
        .find(|from| theirs.iter().any(|other| from.meets(other)))
        .cloned()
}

/// Returns sources `machine` publishes for `repository` in `list`.
fn published<'a>(
    list: &'a FleetList,
    machine: MachineKey,
    repository: &str,
) -> impl Iterator<Item = &'a TakesFrom> {
    list.takes
        .get(&machine)
        .and_then(|(_, rows)| rows.get(repository))
        .into_iter()
        .flatten()
}

/// Whether `machine` runs, or still has to stop for, any scope of `list`.
fn engaged(list: &FleetList, machine: MachineKey) -> bool {
    std::iter::once(None)
        .chain(list.repositories.keys().map(|key| Some(key.as_str())))
        .any(|scope| {
            let scope = for_repository(list, scope);
            selected(&scope) == Some(machine)
                || stopping(&scope).iter().any(|(key, _)| *key == machine)
        })
}

/// Returns the unknown work of another member of `list` that runs or still
/// stops for something, which holds any scope on `me`. A Machine can't pay its
/// own stop over such work, so only a user's give-up releases it early.
fn unknown(list: &FleetList, me: MachineKey) -> Option<Held> {
    list.takes
        .iter()
        .filter(|(machine, _)| {
            **machine != me && super::is_member(list, **machine) && engaged(list, **machine)
        })
        .find_map(|(machine, (_, rows))| {
            rows.iter().find_map(|(workspace, sources)| {
                let from = sources.iter().find(|from| from.is_unknown())?;
                Some(Held::SharedIssues {
                    repository: workspace.clone(),
                    machine: *machine,
                    from: Box::new(from.clone()),
                })
            })
        })
}

/// Returns an overlapping selected or stopping publisher holding `repository`
/// on `me`; unknown work holds the same repository too.
pub(super) fn held(list: &FleetList, repository: Option<&str>, me: MachineKey) -> Option<Held> {
    if let Some(held) = unknown(list, me) {
        return Some(held);
    }
    let repository = repository.unwrap_or("");
    let mut waiting = BTreeSet::new();
    let mut shared = None;
    for (machine, (_, rows)) in &list.takes {
        if *machine == me || !super::is_member(list, *machine) {
            continue;
        }
        for (other, sources) in rows {
            if other == repository {
                continue;
            }
            let Some(from) = overlap(published(list, me, repository), sources) else {
                continue;
            };
            let scope = for_repository(list, (!other.is_empty()).then_some(other.as_str()));
            if stopping(&scope).iter().any(|(key, _)| key == machine) {
                waiting.insert(*machine);
            } else if selected(&scope) == Some(*machine) && shared.is_none() {
                shared = Some(Held::SharedIssues {
                    repository: other.clone(),
                    machine: *machine,
                    from: Box::new(from),
                });
            }
        }
    }
    if waiting.is_empty() {
        shared
    } else {
        Some(Held::WaitingFor {
            machines: waiting.into_iter().collect(),
        })
    }
}

/// Returns sources relevant to a move of `repository` from `before` to `after`.
fn moving_sources(before: &FleetList, after: &FleetList, repository: &str) -> BTreeSet<TakesFrom> {
    [before, after]
        .into_iter()
        .filter_map(|list| {
            selected(&for_repository(
                list,
                (!repository.is_empty()).then_some(repository),
            ))
        })
        .flat_map(|machine| published(before, machine, repository).cloned())
        .collect()
}

/// Returns the shared-issues refusal for a choice from `before` to `after`.
/// A moved repository includes sources at both its old and new Machines.
/// Unknown work refuses nothing here: a choice starts nothing, and every start
/// asks [`held`].
pub(super) fn refusal(before: &FleetList, after: &FleetList) -> Option<Held> {
    let repositories: BTreeSet<&str> = before
        .takes
        .values()
        .flat_map(|(_, rows)| rows.keys().map(String::as_str))
        .collect();
    for repository in &repositories {
        let scope = (!repository.is_empty()).then_some(*repository);
        let old = for_repository(before, scope);
        let new = for_repository(after, scope);
        if old.automations == new.automations {
            continue;
        }
        let Some(target) = selected(&new) else {
            continue;
        };
        let ours = moving_sources(before, after, repository);
        for other in &repositories {
            if repository == other {
                continue;
            }
            let there = for_repository(after, (!other.is_empty()).then_some(*other));
            let Some(machine) = selected(&there).filter(|key| *key != target) else {
                continue;
            };
            let theirs = moving_sources(before, after, other);
            if let Some(from) = overlap(&ours, &theirs) {
                return Some(Held::SharedIssues {
                    repository: (*other).into(),
                    machine,
                    from: Box::new(from),
                });
            }
        }
    }
    None
}
