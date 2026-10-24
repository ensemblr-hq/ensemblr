//! What Ensemblr records in the shared log about Projects and Workspaces
//! (ADR 0113, 0117): whatever another Machine needs to carry on with them,
//! a Workspace's Session records included. Paths, ports, setup markers,
//! archive locations and Session timelines stay in the Machine's local
//! tables.
//!
//! Each event's Subject is the Project or Workspace it is about, under
//! [`PROJECT`] or [`WORKSPACE`]; the payload is the event's JSON, tagged by
//! `type`.

use std::collections::BTreeMap;

use ensemblr_event::SubjectKind;
use serde::{Deserialize, Serialize};

use crate::branch::{BaseBranch, BranchName};
use crate::id::{ProjectId, SessionId, WorkspaceId};
use crate::project::{Project, ProjectName};
use crate::session::{HarnessId, SessionRecord};
use crate::workspace::{
    BoardColumn, Lifecycle, NameState, Ownership, Source, Workspace, WorkspaceName,
};

/// The Subject kind of a Project's events.
pub const PROJECT: SubjectKind = SubjectKind::new("ensemblr/project");

/// The Subject kind of a Workspace's events.
pub const WORKSPACE: SubjectKind = SubjectKind::new("ensemblr/workspace");

/// Every kind Ensemblr writes, for reading kinds back from the log.
pub const KINDS: [SubjectKind; 2] = [PROJECT, WORKSPACE];

/// Something that happened to a Project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProjectEvent {
    /// The Project was opened or cloned.
    Registered {
        /// Its name.
        name: ProjectName,
        /// Its GitHub repository, as `owner/repo`.
        remote: Option<String>,
    },
    /// It was removed from Ensemblr. Its files stay.
    Removed,
}

/// Who gave a Workspace its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedBy {
    /// A guess from the first prompt (ADR 0050).
    Provisional,
    /// An agent.
    Agent,
    /// The user.
    User,
}

/// Something that happened to a Workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkspaceEvent {
    /// The Workspace was created.
    Created {
        /// Its Project.
        project: ProjectId,
        /// Its first name.
        name: WorkspaceName,
        /// Where that name stands.
        naming: NameState,
        /// Its Owned branch.
        branch: BranchName,
        /// Whether it cut that branch.
        ownership: Ownership,
        /// Its Base branch, if one is known.
        base: Option<BaseBranch>,
        /// What it was created from.
        source: Source,
        /// Its Board column.
        column: BoardColumn,
    },
    /// Its name, its branch's name, or both changed.
    Named {
        /// The new name, if it changed.
        name: Option<WorkspaceName>,
        /// The branch's new name, if it changed.
        branch: Option<BranchName>,
        /// Who named it.
        by: NamedBy,
    },
    /// Its Base branch changed.
    BaseChanged {
        /// The new one.
        base: Option<BaseBranch>,
    },
    /// It moved to another Board column.
    ColumnChanged {
        /// The new column.
        column: BoardColumn,
    },
    /// It was pinned or unpinned.
    PinChanged {
        /// Whether it is pinned now.
        pinned: bool,
    },
    /// Its worktree was archived. The archive ref is derived from its id.
    Archived {
        /// Whether its cut branch was deleted with it.
        branch_deleted: bool,
    },
    /// Its worktree was restored.
    Restored,
    /// It was deleted for good.
    Deleted,
    /// A Session was opened in it, pinned to `harness` (ADR 0110).
    SessionOpened {
        /// The Session.
        session: SessionId,
        /// Its Harness.
        harness: HarnessId,
        /// The model id it was opened with.
        model: Option<String>,
    },
}

impl NamedBy {
    /// Where a name given this way leaves the Workspace's [`NameState`].
    const fn naming(self) -> NameState {
        match self {
            Self::Provisional => NameState {
                placeholder: false,
                provisional: true,
                named: false,
            },
            Self::Agent => NameState {
                placeholder: false,
                provisional: false,
                named: true,
            },
            Self::User => NameState {
                placeholder: false,
                provisional: false,
                named: false,
            },
        }
    }
}

/// `state`, the Project `id` as it was, after `event`. `None` once it is
/// removed, or for an event that can't come first.
#[must_use]
pub fn fold_project(
    state: Option<Project>,
    id: ProjectId,
    event: &ProjectEvent,
) -> Option<Project> {
    // Registering again, from another Machine or after a removal, renames.
    match (state, event) {
        (_, ProjectEvent::Registered { name, remote }) => Some(Project {
            id,
            name: name.clone(),
            remote: remote.clone(),
        }),
        (_, ProjectEvent::Removed) => None,
    }
}

/// `state`, the Workspace `id` as it was, after `event`. `None` once it is
/// deleted, or for an event that can't come first. A second `Created`
/// changes nothing.
#[must_use]
pub fn fold_workspace(
    state: Option<Workspace>,
    id: WorkspaceId,
    event: &WorkspaceEvent,
) -> Option<Workspace> {
    match (state, event) {
        (None, WorkspaceEvent::Created { .. }) => created(id, event),
        (None, _) | (Some(_), WorkspaceEvent::Deleted) => None,
        (Some(workspace), event) => Some(changed(workspace, event)),
    }
}

/// The Workspace a `Created` event makes.
fn created(id: WorkspaceId, event: &WorkspaceEvent) -> Option<Workspace> {
    let WorkspaceEvent::Created {
        project,
        name,
        naming,
        branch,
        ownership,
        base,
        source,
        column,
    } = event
    else {
        return None;
    };
    Some(Workspace {
        id,
        project: *project,
        name: name.clone(),
        naming: *naming,
        branch: branch.clone(),
        ownership: *ownership,
        base: base.clone(),
        source: source.clone(),
        column: *column,
        pinned: false,
        lifecycle: Lifecycle::Live,
        sessions: BTreeMap::new(),
    })
}

/// `workspace` after any event but `Deleted`.
fn changed(workspace: Workspace, event: &WorkspaceEvent) -> Workspace {
    match event {
        WorkspaceEvent::Created { .. } | WorkspaceEvent::Deleted => workspace,
        WorkspaceEvent::Named { name, branch, by } => Workspace {
            name: name.clone().unwrap_or(workspace.name),
            branch: branch.clone().unwrap_or(workspace.branch),
            naming: by.naming(),
            ..workspace
        },
        WorkspaceEvent::BaseChanged { base } => Workspace {
            base: base.clone(),
            ..workspace
        },
        WorkspaceEvent::ColumnChanged { column } => Workspace {
            column: *column,
            ..workspace
        },
        WorkspaceEvent::PinChanged { pinned } => Workspace {
            pinned: *pinned,
            ..workspace
        },
        WorkspaceEvent::Archived { .. } => Workspace {
            lifecycle: Lifecycle::Archived,
            ..workspace
        },
        WorkspaceEvent::Restored => Workspace {
            lifecycle: Lifecycle::Live,
            ..workspace
        },
        WorkspaceEvent::SessionOpened {
            session,
            harness,
            model,
        } => {
            let mut sessions = workspace.sessions;
            // A second open of the same Session keeps the first record.
            sessions.entry(*session).or_insert_with(|| SessionRecord {
                harness: *harness,
                model: model.clone(),
            });
            Workspace {
                sessions,
                ..workspace
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NamedBy, ProjectEvent, WorkspaceEvent, fold_project, fold_workspace};
    use crate::{
        BaseBranch, BoardColumn, BranchName, HarnessId, Lifecycle, NameState, Ownership, Project,
        ProjectId, ProjectName, SessionRecord, Source, Workspace, WorkspaceId, WorkspaceName,
    };

    fn ids() -> (ProjectId, WorkspaceId) {
        (
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
        )
    }

    fn created() -> WorkspaceEvent {
        WorkspaceEvent::Created {
            project: ids().0,
            name: WorkspaceName::new("poulenc").unwrap(),
            naming: NameState {
                placeholder: true,
                ..NameState::default()
            },
            branch: BranchName::new("octocat/poulenc").unwrap(),
            ownership: Ownership::Cut,
            base: Some(BaseBranch::new("main").unwrap()),
            source: Source::DefaultBranch,
            column: BoardColumn::InProgress,
        }
    }

    fn fold(events: &[WorkspaceEvent]) -> Option<Workspace> {
        events
            .iter()
            .fold(None, |state, event| fold_workspace(state, ids().1, event))
    }

    #[test]
    fn created_makes_a_live_unpinned_workspace() {
        let workspace = fold(&[created()]).unwrap();

        assert_eq!(workspace.id, ids().1);
        assert_eq!(workspace.project, ids().0);
        assert_eq!(workspace.name.as_str(), "poulenc");
        assert!(workspace.naming.placeholder);
        assert!(!workspace.pinned);
        assert_eq!(workspace.lifecycle, Lifecycle::Live);
    }

    #[test]
    fn an_event_before_created_is_dropped() {
        assert_eq!(fold(&[WorkspaceEvent::Restored]), None);
        assert_eq!(
            fold(&[WorkspaceEvent::PinChanged { pinned: true }, created()]).map(|w| w.pinned),
            Some(false)
        );
    }

    #[test]
    fn a_second_created_changes_nothing() {
        let pinned = [created(), WorkspaceEvent::PinChanged { pinned: true }];
        let again = [&pinned[..], &[created()]].concat();

        assert_eq!(fold(&again), fold(&pinned));
    }

    #[test]
    fn archive_and_restore_flip_the_lifecycle() {
        let archived = [
            created(),
            WorkspaceEvent::Archived {
                branch_deleted: false,
            },
        ];
        let restored = [&archived[..], &[WorkspaceEvent::Restored]].concat();

        assert_eq!(fold(&archived).unwrap().lifecycle, Lifecycle::Archived);
        assert_eq!(fold(&restored).unwrap().lifecycle, Lifecycle::Live);
    }

    #[test]
    fn deleted_ends_it() {
        assert_eq!(fold(&[created(), WorkspaceEvent::Deleted]), None);
    }

    #[test]
    fn column_pin_and_base_changes_apply() {
        let workspace = fold(&[
            created(),
            WorkspaceEvent::ColumnChanged {
                column: BoardColumn::InReview,
            },
            WorkspaceEvent::PinChanged { pinned: true },
            WorkspaceEvent::BaseChanged { base: None },
        ])
        .unwrap();

        assert_eq!(workspace.column, BoardColumn::InReview);
        assert!(workspace.pinned);
        assert_eq!(workspace.base, None);
    }

    #[test]
    fn each_namer_leaves_its_own_name_state() {
        let named = |by| {
            fold(&[
                created(),
                WorkspaceEvent::Named {
                    name: Some(WorkspaceName::new("Dark mode").unwrap()),
                    branch: Some(BranchName::new("octocat/dark-mode").unwrap()),
                    by,
                },
            ])
            .unwrap()
        };
        let state = |placeholder, provisional, named| NameState {
            placeholder,
            provisional,
            named,
        };

        assert_eq!(
            named(NamedBy::Provisional).naming,
            state(false, true, false)
        );
        assert_eq!(named(NamedBy::Agent).naming, state(false, false, true));
        assert_eq!(named(NamedBy::User).naming, state(false, false, false));
        assert_eq!(named(NamedBy::User).name.as_str(), "Dark mode");
        assert_eq!(named(NamedBy::User).branch.as_str(), "octocat/dark-mode");
    }

    #[test]
    fn a_name_without_a_branch_keeps_the_branch() {
        let workspace = fold(&[
            created(),
            WorkspaceEvent::Named {
                name: Some(WorkspaceName::new("Dark mode").unwrap()),
                branch: None,
                by: NamedBy::User,
            },
        ])
        .unwrap();

        assert_eq!(workspace.branch.as_str(), "octocat/poulenc");
    }

    #[test]
    fn an_opened_session_is_recorded_once() {
        let session = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let opened = |model: &str| WorkspaceEvent::SessionOpened {
            session,
            harness: HarnessId::Fake,
            model: Some(model.to_owned()),
        };

        let workspace = fold(&[created(), opened("fake/mix-a"), opened("fake/mix-b")]).unwrap();

        assert_eq!(
            workspace.sessions.get(&session),
            Some(&SessionRecord {
                harness: HarnessId::Fake,
                model: Some("fake/mix-a".to_owned()),
            })
        );
        assert_eq!(workspace.sessions.len(), 1);
    }

    #[test]
    fn a_project_is_registered_then_removed() {
        let (id, _) = ids();
        let registered = ProjectEvent::Registered {
            name: ProjectName::new("concierge").unwrap(),
            remote: Some("octocat/concierge".to_owned()),
        };

        let project = fold_project(None, id, &registered);

        assert_eq!(
            project,
            Some(Project {
                id,
                name: ProjectName::new("concierge").unwrap(),
                remote: Some("octocat/concierge".to_owned()),
            })
        );
        assert_eq!(fold_project(project, id, &ProjectEvent::Removed), None);
    }

    #[test]
    fn an_event_is_written_tagged_by_its_type() {
        let json = serde_json::to_value(WorkspaceEvent::PinChanged { pinned: true }).unwrap();

        assert_eq!(
            json,
            serde_json::json!({ "type": "pin_changed", "pinned": true })
        );
    }
}
