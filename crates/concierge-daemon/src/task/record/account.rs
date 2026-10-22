//! Where a Task lives, as clients are told (ADR 0097).

use concierge_core::{AccountChoice, ProjectId, TaskId};
use concierge_store::{Reader, StoreError, Thing};

/// Where `task` lives: its Account, or This Machine only. Before its
/// conversation has `started`, a Task outside a Project shows the Account
/// its first message takes it to, and one in a Project shows its Project's.
pub(crate) fn task_account(
    reader: &Reader,
    task: TaskId,
    project: Option<ProjectId>,
    started: bool,
) -> Result<AccountChoice, StoreError> {
    if !started {
        if let Some(project) = project {
            return Ok(reader
                .home(&Thing::Project(project))?
                .unwrap_or(AccountChoice::ThisMachineOnly));
        }
        if let Some(pick) = reader.account_pick(task)? {
            return Ok(pick);
        }
    }
    Ok(reader
        .home(&Thing::Task(task))?
        .unwrap_or(AccountChoice::ThisMachineOnly))
}

/// Whether a Task's Account can still be picked: as its Harness can, and
/// only outside a Project, where the Project decides.
pub(crate) const fn can_change_account(can_change_harness: bool, in_project: bool) -> bool {
    can_change_harness && !in_project
}
