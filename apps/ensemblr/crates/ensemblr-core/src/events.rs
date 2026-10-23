//! What Ensemblr records in the shared log about Projects and Workspaces
//! (ADR 0113, 0117): whatever another Machine needs to carry on with them.
//! Paths, ports, setup markers and archive locations stay in the Machine's
//! local tables.
//!
//! Each event's Subject is the Project or Workspace it is about, under
//! [`PROJECT`] or [`WORKSPACE`]; the payload is the event's JSON, tagged by
//! `type`.

use ensemblr_event::SubjectKind;
use serde::{Deserialize, Serialize};

use crate::branch::{BaseBranch, BranchName};
use crate::id::{ProjectId, WorkspaceId};
use crate::project::{Project, ProjectName};
use crate::workspace::{BoardColumn, NameState, Ownership, Source, Workspace, WorkspaceName};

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
}

/// `state`, the Project `id` as it was, after `event`. `None` once it is
/// removed, or for an event that can't come first.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn fold_project(
    state: Option<Project>,
    id: ProjectId,
    event: &ProjectEvent,
) -> Option<Project> {
    let _ = (state, id, event);
    unimplemented!()
}

/// `state`, the Workspace `id` as it was, after `event`. `None` once it is
/// deleted, or for an event that can't come first.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn fold_workspace(
    state: Option<Workspace>,
    id: WorkspaceId,
    event: &WorkspaceEvent,
) -> Option<Workspace> {
    let _ = (state, id, event);
    unimplemented!()
}
