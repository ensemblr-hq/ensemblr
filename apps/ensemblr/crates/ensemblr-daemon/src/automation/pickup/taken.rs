//! Which live Workspaces block an issue for one pickup block: every one that
//! holds it, but for those a block of another ready marker made and is done
//! with, so a triage block can hand an issue to a build block.

use std::collections::HashSet;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::{AutomationName, ProjectId, WorkspaceId};
use ensemblr_protocol::PickedUpState;

use super::report::Kept;
use super::{PickedSession, at_work, hold, issues_of, picked_sessions, report};
use crate::integrations::trackers::Taken;
use crate::shared::Shared;
use crate::store::StoreError;

/// The issues live Workspaces block for `automation` of `project`, whose ready
/// marker is `marker`: a batch's Workspace blocks each issue of the batch.
///
/// A Workspace another block of the Project made stops blocking once its
/// pickup Session is no longer at work, or when that block's report says its
/// Session never started. It counts as another block's only while that block's
/// marker is another one, so renaming a block doesn't start its failed issues
/// again (ADR 0280). Once neither a report nor a declaration tells that marker,
/// it blocks, which errs on the side of not starting.
///
/// # Errors
///
/// A [`StoreError`] when the reports can't be read.
pub(super) fn blocking(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    marker: &str,
) -> Result<Taken, StoreError> {
    let elsewhere = |other: AutomationName| other != automation;
    let kept = report::kept(&shared.state.store(), Some(project))?;
    let unstarted: HashSet<WorkspaceId> = kept
        .iter()
        .filter(|kept| elsewhere(kept.automation) && !marks(marker, &kept.report.marker))
        .flat_map(|kept| &kept.report.started)
        .filter(|picked| matches!(picked.state, PickedUpState::NotStarted { .. }))
        .map(|picked| picked.workspace)
        .collect();
    let picked = picked_sessions(shared);
    let handed_on: HashSet<WorkspaceId> = picked
        .iter()
        .filter(|picked| picked.by.project == project)
        .filter(|picked| !at_work(shared, picked.session))
        .filter(|picked| of_another_block(shared, picked, (automation, marker), &kept))
        .map(|picked| picked.workspace)
        .collect();
    let with_session: HashSet<WorkspaceId> = picked.iter().map(|picked| picked.workspace).collect();
    Ok(Taken::of(shared, |workspace| {
        let id = workspace.id;
        let blocks = if with_session.contains(&id) {
            !handed_on.contains(&id)
        } else {
            !unstarted.contains(&id)
        };
        if blocks {
            issues_of(workspace)
        } else {
            Vec::new()
        }
    }))
}

/// Whether another block than the one called `automation` with the ready marker
/// `marker` started `picked`, a Session of the same Project: one of another
/// name whose marker is known, from the reports in `kept` or its declaration,
/// and is another one (ADR 0280).
pub(super) fn of_another_block(
    shared: &Shared,
    picked: &PickedSession,
    (automation, marker): (AutomationName, &str),
    kept: &[Kept],
) -> bool {
    picked.by.automation != automation
        && hold::markers(shared, picked, kept)
            .is_some_and(|known| !known.iter().any(|known| marks(marker, known)))
}
