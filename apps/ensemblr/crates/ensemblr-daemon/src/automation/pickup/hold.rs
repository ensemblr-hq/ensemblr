//! Whether a pickup of this Environment still holds a ready issue: what a
//! move of the automations Machine waits for before another Environment may
//! start one (ADR 0276).

use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{ProjectId, WorkspaceId};

use super::report::{self, Kept};
use super::{PickedSession, at_work, issues_of, picked_sessions};
use crate::integrations::trackers::ready;
use crate::shared::Shared;

/// The live pickup Sessions of `projects`, by the Project that owns them now or
/// the one that started them; every one for `None`.
fn sessions_of(shared: &Shared, projects: Option<&[ProjectId]>) -> Vec<PickedSession> {
    let mut sessions = picked_sessions(shared);
    sessions.retain(|picked| {
        projects.is_none_or(|projects| {
            projects.contains(&picked.project) || projects.contains(&picked.by.project)
        })
    });
    sessions
}

/// Whether a pickup Session of `projects`, as [`holds_an_issue`] matches them,
/// is at work now. It reads memory only.
pub(crate) fn working(shared: &Shared, projects: Option<&[ProjectId]>) -> bool {
    sessions_of(shared, projects)
        .iter()
        .any(|picked| at_work(shared, picked.session))
}

/// Whether an issue that a pickup of this Environment started is still held: its
/// Session is at work, or its tracker doesn't say that the issue is closed, gone
/// or has left the marker of the block that started it. Each issue is asked for by
/// its own identity, whatever the repository takes issues from now, and what can't
/// be told counts as held. `projects` matches current ownership and original
/// charge aliases after a Move; `None` checks all.
pub(crate) async fn holds_an_issue(shared: &Arc<Shared>, projects: Option<&[ProjectId]>) -> bool {
    if working(shared, projects) {
        return true;
    }
    let kept = report::kept(&shared.state.store(), None)
        .inspect_err(|error| tracing::warn!(%error, "couldn't read the pickup reports"))
        .ok();
    for picked in sessions_of(shared, projects) {
        let markers = kept
            .as_deref()
            .and_then(|kept| markers(shared, &picked, kept));
        let issues = issues_in(shared, picked.workspace);
        if issues.is_empty() {
            return true;
        }
        for LinkedIssue { url, tracker } in issues {
            if ready::still_ready(shared, &tracker, &url, markers.as_deref()).await {
                return true;
            }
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

/// The issues `workspace` was made for; none once it is gone.
pub(super) fn issues_in(shared: &Shared, workspace: WorkspaceId) -> Vec<LinkedIssue> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace);
    entry.map_or_else(Vec::new, |entry| issues_of(&entry.workspace))
}
