//! Which live Workspaces block an issue for one pickup block: every one that
//! holds it, but for those another block of the Project made and is done
//! with, so a triage block can hand an issue to a build block.

use std::collections::HashSet;

use ensemblr_core::{AutomationName, ProjectId, WorkspaceId};
use ensemblr_protocol::PickedUpState;

use super::{at_work, picked_sessions, report};
use crate::integrations::trackers::Taken;
use crate::shared::Shared;
use crate::store::StoreError;

/// The issues live Workspaces block for `automation` of `project`.
///
/// A Workspace another block of the Project made stops blocking once its
/// pickup Session is no longer at work, or when that block's report says its
/// Session never started. Once that report is pruned it blocks again, which
/// errs on the side of not starting.
///
/// # Errors
///
/// A [`StoreError`] when the reports can't be read.
pub(super) fn blocking(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
) -> Result<Taken, StoreError> {
    let elsewhere = |other: AutomationName| other != automation;
    let unstarted: HashSet<WorkspaceId> = report::kept(&shared.state.store(), Some(project))?
        .into_iter()
        .filter(|kept| elsewhere(kept.automation))
        .flat_map(|kept| kept.report.started)
        .filter(|picked| matches!(picked.state, PickedUpState::NotStarted { .. }))
        .map(|picked| picked.workspace)
        .collect();
    let picked = picked_sessions(shared);
    let handed_on: HashSet<WorkspaceId> = picked
        .iter()
        .filter(|picked| picked.by.project == project && elsewhere(picked.by.automation))
        .filter(|picked| !at_work(shared, picked.session))
        .map(|picked| picked.workspace)
        .collect();
    let with_session: HashSet<WorkspaceId> = picked.iter().map(|picked| picked.workspace).collect();
    Ok(Taken::of(shared, |workspace| {
        let id = workspace.id;
        if with_session.contains(&id) {
            !handed_on.contains(&id)
        } else {
            !unstarted.contains(&id)
        }
    }))
}
