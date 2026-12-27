//! Whether a pickup of this Environment still holds a ready issue: what a
//! move of the automations Machine waits for before another Environment may
//! start one (ADR 0276).

use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::{Source, Tracker, WorkspaceId};

use super::report::{self, Kept};
use super::{PickedSession, at_work, picked_sessions};
use crate::integrations::trackers::ready;
use crate::shared::Shared;

/// Whether an issue that a pickup of this Environment started is still held: its
/// Session is at work, or its tracker doesn't say that the issue is closed, gone
/// or has left the marker of the block that started it. Each issue is asked for by
/// its own identity, whatever the repository takes issues from now, and what can't
/// be told counts as held.
pub(crate) async fn holds_an_issue(shared: &Arc<Shared>) -> bool {
    let sessions = picked_sessions(shared);
    if sessions
        .iter()
        .any(|picked| at_work(shared, picked.session))
    {
        return true;
    }
    let kept = report::kept(&shared.state.store(), None)
        .inspect_err(|error| tracing::warn!(%error, "couldn't read the pickup reports"))
        .ok();
    for picked in sessions {
        let markers = kept
            .as_deref()
            .and_then(|kept| markers(shared, &picked, kept));
        if let Some((tracker, url)) = issue_of(shared, picked.workspace)
            && ready::still_ready(shared, &tracker, &url, markers.as_deref()).await
        {
            return true;
        }
    }
    false
}

/// What marked the issue of `picked` ready for the block that started it: the
/// marker it was picked by, while `kept`, the retained reports, holds its run's,
/// and the one that block has now. Another block's doesn't count: an idle Session of this one hands the
/// issue on to it, here as on the next Machine (ADR 0275). `None` when neither
/// is known.
pub(super) fn markers(
    shared: &Shared,
    picked: &PickedSession,
    kept: &[Kept],
) -> Option<Vec<String>> {
    let (project, automation) = (picked.by.project, picked.by.automation);
    let started = |kept: &&Kept| {
        let mut started = kept.report.started.iter();
        started.any(|entry| entry.session == picked.session)
    };
    let picked_by = kept
        .iter()
        .find(started)
        .map(|kept| kept.report.marker.clone());
    let declared = shared.automations.cached(shared, project).declared;
    let block = declared.and_then(|declared| declared.get(&automation).cloned());
    let now = block.and_then(|block| match block.action {
        Action::Pickup { issues, .. } => Some(issues),
        Action::Command { .. } => None,
    });
    let markers: Vec<String> = picked_by.into_iter().chain(now).collect();
    (!markers.is_empty()).then_some(markers)
}

/// The issue `workspace` was made from, as its tracker names it, and its page.
fn issue_of(shared: &Shared, workspace: WorkspaceId) -> Option<(Tracker, String)> {
    let records = shared.state.records();
    match &records.workspaces.get(&workspace)?.workspace.source {
        Source::Issue { tracker, url, .. } => Some((tracker.clone(), url.clone())),
        _ => None,
    }
}
