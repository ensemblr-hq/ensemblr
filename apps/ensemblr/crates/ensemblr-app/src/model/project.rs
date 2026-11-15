//! One Project, however many Environments hold a clone of it (phase 19,
//! ADR 0193): clones with the same `origin` are one header in the sidebar,
//! one facet on the Board and one entry in the layout; a Project with no
//! `origin` stays the one Environment's.

use std::fmt;
use std::str::FromStr;

use ensemblr_core::{EnvironmentId, ProjectId, ProjectName, WorkspaceId};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::model::environment::{At, ProjectAt, UNKNOWN};
use crate::model::workspaces::Store;
use crate::state::layout::SavedLayout;

/// A Project as the app keys it: what the layout keeps its order, its fold
/// and its last Environment under.
///
/// It is written as one string, so it can be a JSON object's key:
/// `origin:github.com/owner/repo`, or `only:<environment>/<project>`. A
/// bare Project id, as layouts from before phase 19 hold, reads as
/// [`ProjectKey::Only`] in an Environment not yet known ([`UNKNOWN`]), which
/// [`AppProject::is`] matches to the Project with that id wherever it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ProjectKey {
    /// `ProjectInfo.origin`, already normalised by the daemon.
    Origin(String),
    /// A Project with no `origin`: it exists on one Environment only
    /// (ADR 0189).
    Only(ProjectAt),
}

impl fmt::Display for ProjectKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Origin(origin) => write!(f, "origin:{origin}"),
            Self::Only(at) => write!(f, "only:{}/{}", at.env, at.id),
        }
    }
}

/// Why a string isn't a [`ProjectKey`].
#[derive(Debug)]
pub(crate) struct NotAKey(String);

impl fmt::Display for NotAKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a Project key: {}", self.0)
    }
}

impl FromStr for ProjectKey {
    type Err = NotAKey;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || NotAKey(text.to_owned());
        if let Some(origin) = text.strip_prefix("origin:") {
            return Ok(Self::Origin(origin.to_owned()));
        }
        if let Some(rest) = text.strip_prefix("only:") {
            let (env, id) = rest.split_once('/').ok_or_else(bad)?;
            let env = env.parse().map_err(|_| bad())?;
            let id = id.parse().map_err(|_| bad())?;
            return Ok(Self::Only(At::new(env, id)));
        }
        // What layouts held before phase 19.
        let id = text.parse().map_err(|_| bad())?;
        Ok(Self::Only(At::new(UNKNOWN, id)))
    }
}

impl Serialize for ProjectKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ProjectKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// A Project as the app shows it: every clone with the same `origin`, or the
/// one that has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppProject {
    /// What identifies it across Environments.
    pub(crate) key: ProjectKey,
    /// The name of the clone on the Environment listed first.
    pub(crate) name: ProjectName,
    /// Each Environment's clone, the first listed Environment's first.
    pub(crate) clones: Vec<ProjectAt>,
}

impl AppProject {
    /// The clone that stands for it where one id is wanted (a header's
    /// row): the first listed.
    pub(crate) fn rep(&self) -> ProjectId {
        self.clones
            .first()
            .map_or_else(|| ProjectId::from_uuid(uuid::Uuid::nil()), |clone| clone.id)
    }

    /// Whether `project` is one of its clones.
    pub(crate) fn holds(&self, project: ProjectId) -> bool {
        self.clones.iter().any(|clone| clone.id == project)
    }

    /// `env`'s clone of it.
    pub(crate) fn clone_in(&self, env: EnvironmentId) -> Option<ProjectAt> {
        self.clones.iter().find(|clone| clone.env == env).copied()
    }

    /// Whether a key the layout kept is this Project's: its own, or a bare
    /// id from before phase 19 naming one of its clones.
    pub(crate) fn is(&self, saved: &ProjectKey) -> bool {
        *saved == self.key
            || matches!(saved, ProjectKey::Only(at) if at.env == UNKNOWN && self.holds(at.id))
    }
}

/// Every Project of `stores`, merged by [`ProjectKey`], in the order first
/// met: the first listed Environment's Projects, by creation, then what the
/// next ones add.
pub(crate) fn merge<'a>(
    stores: impl IntoIterator<Item = (EnvironmentId, &'a Store)>,
) -> Vec<AppProject> {
    let mut merged: Vec<AppProject> = Vec::new();
    for (env, store) in stores {
        for info in store.projects() {
            let key = info.origin.as_ref().map_or_else(
                || ProjectKey::Only(At::new(env, info.id)),
                |origin| ProjectKey::Origin(origin.clone()),
            );
            let clone = At::new(env, info.id);
            match merged.iter_mut().find(|project| project.key == key) {
                Some(project) => project.clones.push(clone),
                None => merged.push(AppProject {
                    key,
                    name: info.name.clone(),
                    clones: vec![clone],
                }),
            }
        }
    }
    merged
}

/// `projects` in the user's order; one the layout doesn't hold goes last,
/// in the order it was listed.
pub(crate) fn ordered(projects: Vec<AppProject>, layout: &SavedLayout) -> Vec<AppProject> {
    let place = |project: &AppProject| {
        layout
            .project_order
            .iter()
            .position(|saved| project.is(saved))
            .unwrap_or(usize::MAX)
    };
    let mut projects = projects;
    // Stable: the unplaced keep the order they were listed in.
    projects.sort_by_key(place);
    projects
}

/// The Projects the sidebar lists, in the user's order.
pub(crate) fn projects<'a>(
    stores: impl IntoIterator<Item = (EnvironmentId, &'a Store)>,
    layout: &SavedLayout,
) -> Vec<AppProject> {
    ordered(merge(stores), layout)
}

/// The Projects of a single Store, as the own Environment's: fixtures and
/// tests, which have no Environments.
#[cfg(test)]
pub(crate) fn of_store(store: &Store) -> Vec<AppProject> {
    merge([(UNKNOWN, store)])
}

impl SavedLayout {
    /// Whether `project`'s Workspaces are folded away.
    pub(crate) fn is_collapsed(&self, project: &AppProject) -> bool {
        self.collapsed.iter().any(|saved| project.is(saved))
    }

    /// Folds `project`, or unfolds it.
    pub(crate) fn set_collapsed(&mut self, project: &AppProject, collapsed: bool) {
        self.collapsed.retain(|saved| !project.is(saved));
        if collapsed {
            self.collapsed.insert(project.key.clone());
        }
    }

    /// `project`'s Workspaces in the user's order.
    pub(crate) fn order_of(&self, project: &AppProject) -> &[WorkspaceId] {
        self.workspace_order
            .iter()
            .find(|(saved, _)| project.is(saved))
            .map_or(&[], |(_, order)| order.as_slice())
    }

    /// Keeps `order` as `project`'s Workspaces' order.
    pub(crate) fn set_order_of(&mut self, project: &AppProject, order: Vec<WorkspaceId>) {
        self.workspace_order.retain(|saved, _| !project.is(saved));
        self.workspace_order.insert(project.key.clone(), order);
    }

    /// The Environment `+` last made a Workspace of `project` on.
    pub(crate) fn last_environment_of(&self, project: &AppProject) -> Option<EnvironmentId> {
        self.last_environment
            .iter()
            .find(|(saved, _)| project.is(saved))
            .map(|(_, env)| *env)
    }

    /// Keeps `env` as the Environment of `project`'s last Workspace.
    pub(crate) fn set_last_environment(&mut self, project: &AppProject, env: EnvironmentId) {
        self.last_environment.retain(|saved, _| !project.is(saved));
        self.last_environment.insert(project.key.clone(), env);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_client::WorkspacesEvent;

    use super::*;
    use crate::model::workspaces::testing::{project, project_id};

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn store(projects: Vec<(u128, &str, Option<&str>)>) -> Store {
        let mut store = Store::default();
        for (n, name, origin) in projects {
            let mut info = project(n, name);
            info.origin = origin.map(str::to_owned);
            store.apply(WorkspacesEvent::ProjectChanged(info));
        }
        store
    }

    #[test]
    fn clones_with_one_origin_are_one_project() {
        let mine = store(vec![(1, "repo", Some("github.com/o/repo"))]);
        let theirs = store(vec![(2, "repo-copy", Some("github.com/o/repo"))]);
        let merged = merge([(env(1), &mine), (env(2), &theirs)]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].key,
            ProjectKey::Origin("github.com/o/repo".to_owned())
        );
        assert_eq!(merged[0].name.as_str(), "repo");
        assert_eq!(
            merged[0].clones,
            [
                At::new(env(1), project_id(1)),
                At::new(env(2), project_id(2))
            ]
        );
        assert_eq!(merged[0].rep(), project_id(1));
        assert_eq!(
            merged[0].clone_in(env(2)),
            Some(At::new(env(2), project_id(2)))
        );
    }

    #[test]
    fn projects_without_an_origin_stay_one_environments() {
        let mine = store(vec![(1, "scratch", None)]);
        let theirs = store(vec![(2, "scratch", None)]);
        let merged = merge([(env(1), &mine), (env(2), &theirs)]);
        assert_eq!(merged.len(), 2);
        assert_eq!(
            merged[1].key,
            ProjectKey::Only(At::new(env(2), project_id(2)))
        );
    }

    #[test]
    fn the_layout_orders_by_key_and_puts_the_unplaced_last() {
        let mine = store(vec![
            (1, "a", Some("github.com/o/a")),
            (2, "b", Some("github.com/o/b")),
            (3, "c", None),
        ]);
        let layout = SavedLayout {
            project_order: vec![ProjectKey::Origin("github.com/o/b".to_owned())],
            ..SavedLayout::default()
        };
        let names: Vec<String> = projects([(env(1), &mine)], &layout)
            .into_iter()
            .map(|project| project.name.as_str().to_owned())
            .collect();
        assert_eq!(names, ["b", "a", "c"]);
    }

    #[test]
    fn a_bare_id_from_an_old_layout_finds_its_project_even_with_an_origin() {
        let mine = store(vec![(1, "a", Some("github.com/o/a"))]);
        let merged = merge([(env(1), &mine)]);
        let old: ProjectKey = project_id(1).to_string().parse().expect("a bare id reads");
        assert_eq!(old, ProjectKey::Only(At::new(UNKNOWN, project_id(1))));
        assert!(merged[0].is(&old));
        let mut layout = SavedLayout::default();
        layout.collapsed.insert(old);
        assert!(layout.is_collapsed(&merged[0]));
        layout.set_collapsed(&merged[0], false);
        assert!(layout.collapsed.is_empty());
    }

    #[test]
    fn a_key_is_one_string_and_reads_back() {
        for key in [
            ProjectKey::Origin("github.com/o/r".to_owned()),
            ProjectKey::Only(At::new(env(3), project_id(4))),
        ] {
            let text = serde_json::to_string(&key).expect("writes");
            assert_eq!(
                serde_json::from_str::<ProjectKey>(&text).expect("reads"),
                key
            );
        }
        let mut map = BTreeMap::new();
        map.insert(ProjectKey::Origin("x".into()), env(1));
        let text = serde_json::to_string(&map).expect("a key that is a string is a JSON key");
        assert_eq!(
            serde_json::from_str::<BTreeMap<ProjectKey, EnvironmentId>>(&text).expect("reads"),
            map
        );
    }
}
