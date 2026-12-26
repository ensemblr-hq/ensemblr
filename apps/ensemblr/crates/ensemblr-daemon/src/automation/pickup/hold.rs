//! Whether a pickup of this Environment still holds a ready issue: what a
//! move of the automations Machine waits for before another Environment may
//! start one (ADR 0276).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};

use super::{PickedSession, at_work, picked_sessions, report};
use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::integrations::trackers::{Taken, ready};
use crate::shared::Shared;

/// Whether a pickup Session of this Environment is at work and its issue is
/// still ready: asked of the tracker with the marker it was picked for and
/// with every marker the Project's verified declaration has now, the issue
/// still carries one. Whatever can't be told counts as yes.
///
/// # Remarks
///
/// The issue is asked for by its own identity. Which teams and projects the
/// repository takes issues from may have changed since it was started, and
/// may change back before the Session is done with it (ADR 0278).
pub(crate) async fn holds_an_issue(shared: &Arc<Shared>) -> bool {
    let mut working: BTreeMap<ProjectId, Vec<PickedSession>> = BTreeMap::new();
    for picked in picked_sessions(shared) {
        if at_work(shared, picked.session) {
            working.entry(picked.by.project).or_default().push(picked);
        }
    }
    for (project, sessions) in working {
        if holds(shared, project, &sessions).await {
            return true;
        }
    }
    false
}

/// [`holds_an_issue`] for the working pickup `sessions` of `project`.
async fn holds(shared: &Arc<Shared>, project: ProjectId, sessions: &[PickedSession]) -> bool {
    let cached = shared.automations.cached(shared, project);
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone());
    let kept = report::kept(&shared.state.store(), Some(project));
    let (Some(settings), Some(root), Ok(kept)) = (cached.settings, root, kept) else {
        return true;
    };
    let mut markers = BTreeSet::new();
    for picked in sessions {
        let started_it = kept.iter().find(|kept| {
            let started = &kept.report.started;
            started.iter().any(|entry| entry.session == picked.session)
        });
        let Some(started_it) = started_it else {
            return true;
        };
        markers.insert(started_it.report.marker.clone());
    }
    let declared = cached
        .declared
        .iter()
        .flat_map(|declared| declared.values());
    markers.extend(declared.filter_map(|automation| match &automation.action {
        Action::Pickup { issues, .. } => Some(issues.clone()),
        Action::Command { .. } => None,
    }));
    let workspaces: HashSet<WorkspaceId> = sessions.iter().map(|picked| picked.workspace).collect();
    let held = Taken::of(shared, |workspace| workspaces.contains(&workspace.id));
    let trackers = trackers_of(shared, &workspaces);
    let on_forge = trackers
        .iter()
        .any(|tracker| matches!(tracker, Tracker::Github { .. } | Tracker::Gitlab { .. }));
    for marker in markers {
        if TrackerRegistry
            .still_ready(shared, &trackers, &marker)
            .await
        {
            return true;
        }
        if on_forge {
            let listed = ready::on_forge(shared, project, &root, &settings, &marker).await;
            if listed.is_none_or(|listed| still_lists(&listed, &held)) {
                return true;
            }
        }
    }
    false
}

/// Whether the forge's answer `listed` has an issue that is `held`, or is short
/// of something.
fn still_lists(listed: &ready::Ready, held: &Taken) -> bool {
    !listed.notices.is_empty()
        || listed.issues.iter().any(|issue| match &issue.source {
            Source::Issue { url, tracker, .. } => held.holder(tracker, url).is_some(),
            _ => false,
        })
}

/// The issues `workspaces` were made from, as their trackers name them.
fn trackers_of(shared: &Shared, workspaces: &HashSet<WorkspaceId>) -> Vec<Tracker> {
    let records = shared.state.records();
    workspaces
        .iter()
        .filter_map(|workspace| records.workspaces.get(workspace))
        .filter_map(|entry| match &entry.workspace.source {
            Source::Issue { tracker, .. } => Some(tracker.clone()),
            _ => None,
        })
        .collect()
}
