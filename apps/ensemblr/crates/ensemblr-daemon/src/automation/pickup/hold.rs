//! Whether a pickup of this Environment still holds a ready issue: what a
//! move of the automations Machine waits for before another Environment may
//! start one (ADR 0276).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::{ProjectId, Source, Tracker, WorkspaceId};
use ensemblr_protocol::PickupNotice;

use super::{PickedSession, at_work, picked_sessions, report};
use crate::integrations::trackers::{Taken, ready};
use crate::shared::Shared;

/// Whether a pickup Session of this Environment is at work and its issue is
/// still ready: asked of the tracker with the marker it was picked for and
/// with every marker the Project's verified declaration has now, the issue is
/// still listed. Whatever can't be told counts as yes.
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
    let sources = sources_of(shared, &workspaces);
    for marker in markers {
        let found = ready::find(shared, project, &root, &settings, &marker).await;
        let unsure = found
            .notices
            .iter()
            .any(|notice| sources.contains(&about(notice)));
        let listed = found.issues.iter().any(|issue| match &issue.source {
            Source::Issue { url, tracker, .. } => held.holder(tracker, url).is_some(),
            _ => false,
        });
        if unsure || listed {
            return true;
        }
    }
    false
}

/// Where a Project's issues are listed. A Project is on one forge, and a
/// notice that its repository couldn't be named can't always say which, so the
/// two forges are one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Listed {
    /// On Linear.
    Linear,
    /// On Kaneo.
    Kaneo,
    /// On the Project's forge.
    Forge,
}

/// Where the issues of `workspaces` are listed.
fn sources_of(shared: &Shared, workspaces: &HashSet<WorkspaceId>) -> HashSet<Listed> {
    let records = shared.state.records();
    workspaces
        .iter()
        .filter_map(|workspace| records.workspaces.get(workspace))
        .filter_map(|entry| match &entry.workspace.source {
            Source::Issue { tracker, .. } => match tracker {
                Tracker::Linear(_) => Some(Listed::Linear),
                Tracker::Kaneo(_) => Some(Listed::Kaneo),
                Tracker::Github { .. } | Tracker::Gitlab { .. } => Some(Listed::Forge),
                Tracker::Other => None,
            },
            _ => None,
        })
        .collect()
}

/// Where the issues `notice` is about are listed.
const fn about(notice: &PickupNotice) -> Listed {
    let tracker = match notice {
        PickupNotice::ForgeUnknown => return Listed::Forge,
        PickupNotice::NoScope { tracker }
        | PickupNotice::NotConnected { tracker }
        | PickupNotice::LinksUnreadable { tracker }
        | PickupNotice::Ambiguous { tracker, .. }
        | PickupNotice::Unread { tracker, .. }
        | PickupNotice::Truncated { tracker } => tracker,
    };
    match tracker {
        IssueSource::Linear => Listed::Linear,
        IssueSource::Kaneo => Listed::Kaneo,
        IssueSource::Github | IssueSource::Gitlab => Listed::Forge,
    }
}
