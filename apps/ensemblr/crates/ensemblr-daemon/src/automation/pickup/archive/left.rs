//! Which pickup Workspaces are done with: the block that made one has run
//! since its Sessions last stopped working, read everything, and found none of
//! its issues marked. A Workspace made for an issue after another block's stays.
//! Workspace ids are made in time order, so they say which came first.

use std::collections::BTreeMap;

use ensemblr_core::automation::AutomationRef;
use ensemblr_core::automation::pickup::marks;
use ensemblr_core::automation::state::Fingerprint;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{AutomationName, Lifecycle, ProjectId, SessionId, WorkspaceId};
use ensemblr_protocol::{AutomationRunView, LeftOutReason, PickupNotice, PickupReport, RunOutcome};

use super::super::report::{self, Kept};
use super::super::{PickedSession, hold, issues_of, pass, sessions_picked};
use super::guard::Guard;
use crate::automation::store;
use crate::control::ops::conversation;
use crate::integrations::links;
use crate::integrations::trackers::same_issue;
use crate::shared::Shared;

/// A pickup's Workspace its block is done with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Left {
    /// The Workspace.
    pub(super) workspace: WorkspaceId,
    /// The block that made it.
    pub(super) by: AutomationRef,
    /// The Session that block started there.
    pub(super) root: SessionId,
}

/// The fingerprint of what the block `by` names declares now, with the Issue
/// links in effect.
pub(super) fn declared(shared: &Shared, by: AutomationRef) -> Option<Fingerprint> {
    let declared = shared.automations.cached(shared, by.project).declared?;
    let picked = links::picked(shared, by.project);
    Some(declared.get(&by.automation)?.action.fingerprint(&picked))
}

/// The live Workspaces of `project` whose block is done with them, each with
/// what the Project's blocks say of its archive: a guard when another block made
/// an earlier one for an issue of it, or the user doesn't have its own block on
/// and approved as it is declared now.
pub(super) fn unmarked(shared: &Shared, project: ProjectId) -> Vec<(Left, Result<(), Guard>)> {
    let (enabled, kept, latest) = {
        let store = shared.state.store();
        (
            store::enabled(&store, project),
            report::kept(&store, Some(project)),
            store::latest(&store, project),
        )
    };
    let (Ok(enabled), Ok(kept), Ok(latest)) = (enabled, kept, latest) else {
        tracing::warn!(%project, "couldn't read the Project's pickups: nothing is archived");
        return Vec::new();
    };
    let picked: Vec<PickedSession> = sessions_picked(shared, |_lifecycle| true)
        .into_iter()
        .filter(|picked| picked.by.project == project)
        .collect();
    let made = made(shared, &picked, &kept);
    let allowed = |picked: &PickedSession, own: &Made| {
        Guard::EarlierWorkspace.keeps_if(made_earlier(&made, picked, own))?;
        let approved = enabled.get(&picked.by.automation).is_some_and(|approved| {
            declared(shared, picked.by).is_some_and(|now| approved.approves(now))
        });
        Guard::BlockOff.keeps_if(!approved)
    };
    picked
        .iter()
        .filter_map(|picked| {
            let own = made.get(&picked.workspace).filter(|own| own.live)?;
            let run = latest.get(&picked.by.automation)?;
            says_unmarked(shared, picked, run, &kept).then(|| {
                let left = Left {
                    workspace: picked.workspace,
                    by: picked.by,
                    root: picked.session,
                };
                (left, allowed(picked, own))
            })
        })
        .collect()
}

/// Whether the Workspace of `left` is still one of [`unmarked`]'s that may go: a
/// later run of its block may have found an issue of it marked again, or one of
/// its Sessions may have worked since.
pub(super) fn still_unmarked(shared: &Shared, left: &Left) -> bool {
    let now = unmarked(shared, left.by.project);
    now.iter()
        .any(|(other, allowed)| other.workspace == left.workspace && allowed.is_ok())
}

/// A Workspace a pickup made.
struct Made {
    block: AutomationName,
    issues: Vec<LinkedIssue>,
    live: bool,
}

/// Every Workspace a pickup of the Project made for an issue: those `picked`
/// holds a Session of, and those `kept`, the retained reports, name.
fn made(shared: &Shared, picked: &[PickedSession], kept: &[Kept]) -> BTreeMap<WorkspaceId, Made> {
    let records = shared.state.records();
    let reported = kept.iter().flat_map(|kept| {
        let started = kept.report.started.iter();
        started.map(|started| (started.workspace, kept.automation))
    });
    picked
        .iter()
        .map(|picked| (picked.workspace, picked.by.automation))
        .chain(reported)
        .filter_map(|(id, block)| {
            let workspace = &records.workspaces.get(&id)?.workspace;
            let issues = issues_of(workspace);
            let live = workspace.lifecycle == Lifecycle::Live;
            (!issues.is_empty()).then_some((
                id,
                Made {
                    block,
                    issues,
                    live,
                },
            ))
        })
        .collect()
}

/// Whether another block than the one that started `picked` made an earlier
/// Workspace of `made` for any issue of `own`, the one of `picked`: the brake on
/// two blocks that send an issue back and forth.
fn made_earlier(made: &BTreeMap<WorkspaceId, Made>, picked: &PickedSession, own: &Made) -> bool {
    let shares = |other: &Made| {
        let mut theirs = other.issues.iter();
        theirs.any(|theirs| own.issues.iter().any(|mine| same_issue(mine, theirs)))
    };
    made.range(..picked.workspace)
        .any(|(_, other)| other.block != picked.by.automation && shares(other))
}

/// Whether `notice` leaves what a run says of `issues` whole. Only a missing
/// scope of a tracker none of them is on does: a repository that doesn't use
/// that tracker is told so at every run. Every other notice says that something
/// wasn't read, was cut or can't be told, a marker no tracker has among them,
/// since a renamed status still holds its issues.
fn harmless(notice: &PickupNotice, issues: &[LinkedIssue]) -> bool {
    matches!(notice, PickupNotice::NoScope { tracker }
        if issues.iter().all(|issue| pass::issue_source(&issue.tracker) != *tracker))
}

/// Whether `run`, the newest of the block that started `picked`, says that none
/// of its Workspace's issues is marked any more: it succeeded, began after the
/// Workspace last stopped working, looked for its marker, read everything,
/// named every issue it left out and found none of them. What can't be
/// told counts against it.
fn says_unmarked(
    shared: &Shared,
    picked: &PickedSession,
    run: &AutomationRunView,
    kept: &[Kept],
) -> bool {
    let issues = hold::issues_in(shared, picked.workspace);
    let began_after = run
        .started_at
        .is_some_and(|began| began > stopped_at(shared, picked.workspace));
    let Some(report) = kept.iter().find(|kept| kept.run == run.id) else {
        return false;
    };
    let report = &report.report;
    run.outcome == RunOutcome::Succeeded
        && began_after
        && report
            .notices
            .iter()
            .all(|notice| harmless(notice, &issues))
        && report.more_left_out == 0
        && hold::markers(shared, picked, kept).is_some_and(|markers| {
            let mut markers = markers.iter();
            markers.any(|marker| marks(marker, &report.marker))
        })
        && !still_marked(shared, report, &issues)
}

/// When a Session of `workspace` last ended a turn, by the engine's clock. When
/// none has since the daemon started, that start: a Session at rest hasn't
/// worked since.
fn stopped_at(shared: &Shared, workspace: WorkspaceId) -> i64 {
    sessions_of(shared, workspace)
        .into_iter()
        .filter_map(|session| conversation::ended_at(shared, session))
        .max()
        .unwrap_or_else(|| shared.automations.started_at())
}

/// Whether the run of `report` found one of `issues`, a Workspace's, marked: it
/// names each such issue as taken by a Workspace that holds it, which is that
/// one or an earlier one for the same issue, archived since or not. A holder
/// that names no issue any more, one deleted since among them, can't be told
/// and counts.
fn still_marked(shared: &Shared, report: &PickupReport, issues: &[LinkedIssue]) -> bool {
    report.left_out.iter().any(|left| {
        let LeftOutReason::Taken { workspace } = left.reason else {
            return false;
        };
        let held = hold::issues_in(shared, workspace);
        held.is_empty()
            || held
                .iter()
                .any(|held| issues.iter().any(|issue| same_issue(held, issue)))
    })
}

/// Every Session `workspace` records, closed chats and sub-agents included.
pub(in crate::automation::pickup) fn sessions_of(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Vec<SessionId> {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.sessions.keys().copied().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::Tracker;
    use ensemblr_core::integrations::IssueSource;

    use super::*;

    #[test]
    fn only_a_missing_scope_of_a_tracker_none_of_the_issues_is_on_leaves_a_run_whole() {
        let issues = [LinkedIssue {
            url: "https://github.com/o/r/issues/1".to_owned(),
            tracker: Tracker::Github {
                number: 1,
                id: None,
            },
        }];
        let no_scope = |tracker| PickupNotice::NoScope { tracker };
        let marker = "Todo".to_owned();
        let trackers = vec![IssueSource::Github];

        assert!(harmless(&no_scope(IssueSource::Linear), &issues));
        assert!(!harmless(&no_scope(IssueSource::Github), &issues));
        assert!(!harmless(
            &PickupNotice::UnknownMarker { marker, trackers },
            &issues
        ));
        assert!(!harmless(&PickupNotice::ForgeUnknown, &issues));
    }
}
