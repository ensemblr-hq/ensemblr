//! Wire values that the tests and snapshot scenes of more than one crate
//! start from (feature `test-support`). A caller overrides what differs with
//! struct update syntax.

use ensemblr_core::activity::Activity;
use ensemblr_core::{
    BoardColumn, BranchName, Lifecycle, NameState, Ownership, PermissionMode, ProjectId,
    WorkspaceId, WorkspaceName,
};

use crate::{SetupState, WorkState, WorkspaceSummary};

/// An idle Workspace in In progress that was never moved. `id` is its id,
/// `project` its Project, `name` its name and `branch` its Owned branch;
/// every other field is its empty or default value. Returns the summary.
#[must_use]
pub fn workspace_summary(
    id: WorkspaceId,
    project: ProjectId,
    name: WorkspaceName,
    branch: BranchName,
) -> WorkspaceSummary {
    WorkspaceSummary {
        pickup: None,
        id,
        project,
        name,
        naming: NameState::default(),
        branch,
        ownership: Ownership::Cut,
        base: None,
        column: BoardColumn::InProgress,
        rank: String::new(),
        pinned: false,
        locked: false,
        lifecycle: Lifecycle::Live,
        state: WorkState::Ready,
        setup: SetupState::NotRun,
        changes: None,
        permission_mode: PermissionMode::default(),
        activity: Activity::default(),
        pr: None,
        pr_number: None,
        moved_to: None,
        children: Vec::new(),
        asked_from_another_machine: false,
        running: Vec::new(),
        linear_issue: None,
        issue_page: None,
    }
}
