//! Whether a pickup of this Environment still holds a ready issue: what a
//! move of the automations Machine waits for before another Environment may
//! start one (ADR 0276).

use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::{Source, Tracker, WorkspaceId};
use ensemblr_protocol::PickupReport;

use super::{PickedSession, at_work, picked_sessions, report};
use crate::integrations::trackers::ready;
use crate::shared::Shared;

/// Whether an issue that a pickup of this Environment started is still held: its
/// Session is at work, or its tracker doesn't say that the issue has left the
/// marker of the block that started it. Each issue is asked for by its own identity, whatever
/// the repository takes issues from now, and what can't be told counts as held.
pub(crate) async fn holds_an_issue(shared: &Arc<Shared>) -> bool {
    let sessions = picked_sessions(shared);
    if sessions
        .iter()
        .any(|picked| at_work(shared, picked.session))
    {
        return true;
    }
    for picked in sessions {
        let Some(markers) = markers(shared, &picked) else {
            return true;
        };
        if let Some((tracker, url)) = issue_of(shared, picked.workspace)
            && ready::still_ready(shared, &tracker, &url, &markers).await
        {
            return true;
        }
    }
    false
}

/// What marked the issue of `picked` ready for the block that started it: the
/// marker it was picked by, while its run's report is kept, and the one that block
/// has now. Another block's doesn't count: an idle Session of this one hands the
/// issue on to it, here as on the next Machine (ADR 0275). `None` when neither
/// is known.
fn markers(shared: &Shared, picked: &PickedSession) -> Option<Vec<String>> {
    let (project, automation) = (picked.by.project, picked.by.automation);
    let kept = report::kept(&shared.state.store(), Some(project))
        .inspect_err(|error| tracing::warn!(%project, %error, "couldn't read the pickup reports"))
        .ok()?;
    let started = |report: &PickupReport| {
        let mut started = report.started.iter();
        started.any(|entry| entry.session == picked.session)
    };
    let picked_by = kept
        .into_iter()
        .map(|kept| kept.report)
        .find(started)
        .map(|report| report.marker);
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
