//! What one pickup block makes of another's work: which live Workspaces block
//! an issue for it, every one that holds the issue but for those a block of
//! another ready marker made and is done with, so a triage block can hand an
//! issue to a build block, and whether such a block is done since it last
//! fired.

use std::collections::HashSet;

use ensemblr_core::automation::pickup::marks;
use ensemblr_core::{AutomationName, ProjectId, WorkspaceId};
use ensemblr_protocol::{AutomationRunView, PickedUpState, SessionState};

use super::archive::{could_be_free, sessions_of};
use super::report::{self, Kept};
use super::{PickedSession, at_work, hold, issues_of, picked_sessions, sessions_picked};
use crate::control::ops::conversation;
use crate::integrations::trackers::Taken;
use crate::shared::Shared;
use crate::store::StoreError;

/// The issues live Workspaces block for `automation` of `project`, whose ready
/// marker is `marker`: a batch's Workspace blocks each issue of the batch.
///
/// A Workspace whose start was interrupted, the pickup's own included, doesn't
/// block while it holds no Session at all, one the user opened included.
/// A Workspace another block of the Project made stops blocking once its
/// pickup Session is no longer at work, or, while it holds no Session, when that
/// block's report says its Session never started. It counts as another block's only while that block's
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
    let kept = report::kept(&shared.state.store(), Some(project))?;
    let not_started = kept
        .iter()
        .filter(|kept| kept.automation != automation && !marks(marker, &kept.report.marker))
        .flat_map(|kept| &kept.report.started)
        .filter(|picked| matches!(picked.state, PickedUpState::NotStarted { .. }))
        .map(|picked| picked.workspace);
    let unstarted: HashSet<WorkspaceId> = report::interrupted(&shared.state.store())?
        .into_iter()
        .chain(not_started)
        .collect();
    let picked = picked_sessions(shared);
    let handed_on: HashSet<WorkspaceId> =
        done_elsewhere(shared, &picked, (project, automation), marker, &kept)
            .map(|picked| picked.workspace)
            .collect();
    let with_session: HashSet<WorkspaceId> = picked.iter().map(|picked| picked.workspace).collect();
    Ok(Taken::of(shared, |workspace| {
        let id = workspace.id;
        let blocks = if with_session.contains(&id) {
            !handed_on.contains(&id)
        } else {
            !(workspace.sessions.is_empty() && unstarted.contains(&id))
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

/// The Sessions among `picked` that another block of `project` than
/// `automation`, one with another ready marker than `marker`, started and that
/// are no longer at work. `kept` is what the retained reports say of markers.
fn done_elsewhere<'a>(
    shared: &'a Shared,
    picked: &'a [PickedSession],
    (project, automation): (ProjectId, AutomationName),
    marker: &'a str,
    kept: &'a [Kept],
) -> impl Iterator<Item = &'a PickedSession> {
    picked
        .iter()
        .filter(move |picked| picked.by.project == project)
        .filter(move |picked| !at_work(shared, picked.session))
        .filter(move |picked| of_another_block(shared, picked, (automation, marker), kept))
}

/// Whether a Session another block of `project` started, as [`blocking`] tells
/// them apart, stopped working after `since` and by `now` without failing: what
/// brings the pickup `automation`, whose ready marker is `marker`, forward
/// (ADR 0283). An archived Workspace's Session counts, since it can be archived
/// before the pickup had its turn: it keeps its feed, its state and its turn's
/// end, and only a deleted one loses its feed. A Session that failed brings
/// nothing forward, or two failing blocks would use up each other's lists at the
/// engine's pace. The end is looked at first, so that old archived Sessions cost
/// a tick no more than that. A turn the
/// daemon ran before its last start isn't known, so the interval decides then,
/// as it does for an end the clock has since gone back behind.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the block asked about.
/// * `marker` - its ready marker.
/// * `since` - when it last fired, by the automation engine's clock.
/// * `now` - the time of the tick that asks, by the same clock.
pub(in crate::automation) fn stopped_elsewhere(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    marker: &str,
    since: i64,
    now: i64,
) -> bool {
    let picked: Vec<PickedSession> = sessions_picked(shared, |_lifecycle| true)
        .into_iter()
        .filter(|picked| {
            conversation::ended_at(shared, picked.session)
                .is_some_and(|ended| since < ended && ended <= now)
        })
        .collect();
    let kept = report::kept(&shared.state.store(), Some(project)).unwrap_or_else(|error| {
        tracing::warn!(%project, %error, "couldn't read the pickup reports");
        Vec::new()
    });
    done_elsewhere(shared, &picked, (project, automation), marker, &kept).any(|picked| {
        shared
            .live
            .hub
            .session(picked.session)
            .is_some_and(|feed| !matches!(feed.summary().state, SessionState::Failed { .. }))
    })
}

/// Whether an own live pickup Session stopped successfully and every turn of
/// its Workspace's Sessions is over, the last of them after the newest run, in
/// a Workspace a check could still archive.
///
/// * `shared` - The daemon.
/// * `project`, `automation` - The pickup block.
/// * `run` - The block's newest run.
/// * `now` - The time of the tick that asks. A turn that ends at or after it,
///   and one that ends in the run's own millisecond, can't prove the run began
///   later, so still earns a check.
pub(in crate::automation) fn stopped_here(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    run: &AutomationRunView,
    now: i64,
) -> bool {
    picked_sessions(shared).iter().any(|picked| {
        if picked.by.project != project || picked.by.automation != automation {
            return false;
        }
        let tree = sessions_of(shared, picked.workspace);
        tree.iter()
            .filter_map(|session| conversation::ended_at(shared, *session))
            .max()
            .is_some_and(|ended| run.queued_at <= ended && ended < now)
            && !tree.iter().any(|session| at_work(shared, *session))
            && shared
                .live
                .hub
                .session(picked.session)
                .is_some_and(|feed| !matches!(feed.summary().state, SessionState::Failed { .. }))
            && could_be_free(shared, picked.workspace)
    })
}
