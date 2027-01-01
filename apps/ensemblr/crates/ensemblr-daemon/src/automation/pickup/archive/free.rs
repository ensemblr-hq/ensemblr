//! Whether a Workspace its pickup is done with is free to go: nothing in it
//! works or waits, the user hasn't taken it over and archiving it would lose
//! nothing. What can't be read counts against it. The checks in memory come
//! first and git last, and each check answers the guard that stopped it.

use std::sync::Arc;

use ensemblr_core::plan::PlanState;
use ensemblr_core::{BranchName, Lifecycle, MoveId, SessionId, WorkspaceId};
use ensemblr_protocol::{GoalStatus, SessionState, SessionSummary, WorkState};
use rusqlite::{Connection, OptionalExtension as _, params};

use super::guard::Guard;
use super::left::{self, Left};
use crate::control::ops::conversation::turn_open;
use crate::git::{WorkspaceGit, read};
use crate::moves::{busy, hold};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::{review, sessions, stats, terminals, workspaces};

/// The prompts of a Session's own thread that started a turn and that something
/// other than the daemon's Continue at reset sent. A record doesn't say who sent
/// one. A Steer joined the turn that ran, so it isn't one of them (ADR 0330).
const PROMPTS: &str = "SELECT COUNT(*) FROM timeline WHERE session = ?1 AND kind = 'user_prompt'
     AND parent_call IS NULL AND json_extract(body, '$.kind.continued_by') IS NULL
     AND json_extract(body, '$.kind.steered') IS NOT 1";

/// The kind of the last step of a Session's own thread, or `steer`: the newest
/// of what it wrote, thought or ran, what it was told and a turn that failed. A
/// failure the user's Stop writes is one. No row says that a turn ended well, so
/// one a restart, or closing its chat, cut off right after a text passes for an
/// answer.
const LAST_STEP: &str = "SELECT CASE WHEN kind = 'user_prompt'
         AND json_extract(body, '$.kind.steered') IS 1 THEN 'steer' ELSE kind END
     FROM timeline WHERE session = ?1 AND parent_call IS NULL AND kind IN
         ('text', 'thinking', 'tool_call', 'tool_result', 'user_prompt', 'failure')
     ORDER BY seq DESC LIMIT 1";

/// Whether any message waits in a Session's queue, a parked one included.
const QUEUED: &str = "SELECT EXISTS (SELECT 1 FROM queued_messages WHERE session = ?1)";

/// Whether a later check could still archive `workspace`: no pull or merge
/// request is on record for it and no message started a second turn in any of
/// its Sessions.
/// Neither clears, unlike a pin, an open window or changed files.
pub(in crate::automation::pickup) fn could_be_free(
    shared: &Shared,
    workspace: WorkspaceId,
) -> bool {
    let sessions = left::sessions_of(shared, workspace);
    unrequested(shared, workspace)
        && shared
            .state
            .store()
            .read(|sql| {
                for session in &sessions {
                    if prompted_again(sql, *session)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            })
            .unwrap_or_else(|error: StoreError| {
                tracing::warn!(%error, "couldn't read what was written to a pickup's Workspace");
                false
            })
}

/// Whether no pull or merge request was ever recorded for `workspace`.
fn unrequested(shared: &Shared, workspace: WorkspaceId) -> bool {
    shared.review.records.read(workspace, |review| {
        review.pr.is_none() && review.closed_out.is_empty()
    })
}

/// Whether `session` holds a prompt that started a turn beyond the one it was
/// started with.
///
/// # Errors
///
/// [`StoreError`] when the timeline can't be read.
fn prompted_again(sql: &Connection, session: SessionId) -> Result<bool, StoreError> {
    let prompts: i64 = sql.query_row(PROMPTS, params![session.to_string()], |row| row.get(0))?;
    Ok(prompts > 1)
}

/// What the checks that read only memory say of `left`, and whether its last
/// known change totals show nothing to lose: whether it is worth an archive
/// task at this tick.
///
/// # Errors
///
/// The guard that keeps it.
pub(super) fn looks_free(shared: &Shared, left: &Left) -> Result<(), Guard> {
    if let Some(changes) = shared.live.hub.changes(left.workspace) {
        Guard::Commits.keeps_if(changes.ahead > 0)?;
        Guard::Changes.keeps_if(changes.files > 0)?;
    }
    Guard::ArchiveFailed.keeps_if(shared.automations.has_failed_to_archive(left.workspace))?;
    untaken_and_at_rest(shared, left, None)
}

/// Whether the Workspace of `left` may be archived now. `own` is the hold the
/// caller has on it.
///
/// # Errors
///
/// The guard that keeps it.
pub(super) async fn is_free(
    shared: &Arc<Shared>,
    left: &Left,
    own: Option<MoveId>,
) -> Result<(), Guard> {
    untaken_and_at_rest(shared, left, own)?;
    Guard::ScriptOrJob.keeps_if(!busy::of(shared, left.workspace).await.is_empty())?;
    unwritten_and_merged(shared, left).await
}

/// Whether no other hold than `own` is on the Workspace of `left`, its record
/// shows the user left it alone, no app shows it, no pull request was recorded
/// for it, its terminals are idle and each of its Sessions is at rest. All of
/// it is read from memory, at once.
///
/// # Errors
///
/// The guard that keeps it.
pub(super) fn untaken_and_at_rest(
    shared: &Shared,
    left: &Left,
    own: Option<MoveId>,
) -> Result<(), Guard> {
    let workspace = left.workspace;
    record_untaken(shared, left)?;
    let held = hold::holding(shared, workspace);
    Guard::Moving.keeps_if(held.is_some() && held != own)?;
    Guard::OpenInAnApp.keeps_if(review::open_in_an_app(shared, workspace))?;
    Guard::Terminal.keeps_if(terminals::has_work(shared, workspace))?;
    Guard::ReviewRequest.keeps_if(!unrequested(shared, workspace))?;
    left::sessions_of(shared, workspace)
        .into_iter()
        .try_for_each(|session| at_rest(shared, session))
}

/// Whether the record of the Workspace of `left` is live and ready, not
/// pinned, never archived, with no live Child worktree, no chat outside the
/// pickup's own tree and no plan still open.
///
/// # Errors
///
/// The guard that keeps it.
fn record_untaken(shared: &Shared, left: &Left) -> Result<(), Guard> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&left.workspace)
        .ok_or(Guard::Unreadable)?;
    let workspace = &entry.workspace;
    Guard::NotReady
        .keeps_if(entry.work != WorkState::Ready || workspace.lifecycle != Lifecycle::Live)?;
    Guard::ArchivedBefore.keeps_if(entry.archive.is_some())?;
    Guard::Pinned.keeps_if(workspace.pinned)?;
    Guard::ChildWorktree.keeps_if(workspace.live_children().next().is_some())?;
    workspace.sessions.iter().try_for_each(|(id, record)| {
        let own = *id == left.root || record.lineage.root == Some(left.root);
        Guard::OtherChat.keeps_if(!own)?;
        Guard::OpenPlan.keeps_if(
            record
                .plan
                .as_ref()
                .is_some_and(|plan| matches!(plan.state, PlanState::Pending | PlanState::Refining)),
        )
    })
}

/// Whether `session` neither works nor waits: [`settled`], with no turn,
/// reserved turn or plan being handed off.
///
/// # Errors
///
/// The guard that keeps its Workspace.
fn at_rest(shared: &Shared, session: SessionId) -> Result<(), Guard> {
    let feed = shared.live.hub.session(session);
    settled(&feed.ok_or(Guard::SessionUnknown)?.summary())?;
    let reserved = shared.agent.modes.facts(session);
    Guard::Turn.keeps_if(
        turn_open(shared, session)
            || reserved.is_some_and(|facts| facts.running)
            || shared.agent.plans.handing_off(session),
    )
}

/// Whether `summary` shows a Session with nothing under way or to come: no turn
/// or review, no armed Continue at reset, no queued message, no background work
/// it has or may have, and no unfinished goal.
///
/// # Errors
///
/// The guard that keeps its Workspace.
fn settled(summary: &SessionSummary) -> Result<(), Guard> {
    let activity = &summary.activity;
    Guard::Turn.keeps_if(!matches!(
        summary.state,
        SessionState::Idle | SessionState::Failed { .. } | SessionState::Closed
    ))?;
    Guard::ContinueAtReset.keeps_if(summary.continue_at.is_some())?;
    Guard::Queued.keeps_if(summary.queued > 0)?;
    Guard::Background.keeps_if(activity.background > 0 || activity.stale)?;
    Guard::Goal.keeps_if(!matches!(activity.goal, None | Some(GoalStatus::Complete)))
}

/// Whether the pickup's Session of `left` finished with an answer, only the
/// pickup started turns in its Workspace and its worktree holds nothing its Base
/// branch doesn't, read off the async threads.
///
/// # Errors
///
/// The guard that keeps it.
async fn unwritten_and_merged(shared: &Arc<Shared>, left: &Left) -> Result<(), Guard> {
    let branch = {
        let records = shared.state.records();
        records
            .workspaces
            .get(&left.workspace)
            .map(|entry| entry.workspace.branch.clone())
    };
    let (Some(branch), Ok(git)) = (branch, workspaces::git(shared, left.workspace)) else {
        return Err(Guard::Unreadable);
    };
    let shared = Arc::clone(shared);
    let left = *left;
    tokio::task::spawn_blocking(move || {
        unwritten(&shared, &left)?;
        nothing_to_lose(&git, &branch)
    })
    .await
    .unwrap_or(Err(Guard::Unreadable))
}

/// Whether the root Session of `left` got as far as an answer, no message waits
/// for any Session of its Workspace, none was left at a Steer and none holds a
/// prompt that started a turn but the one it was started with, a sub-agent's
/// brief included.
///
/// # Errors
///
/// The guard that keeps it.
fn unwritten(shared: &Shared, left: &Left) -> Result<(), Guard> {
    let sessions = left::sessions_of(shared, left.workspace);
    sessions::flush_timeline(shared);
    let read = |sql: &Connection| -> Result<Result<(), Guard>, StoreError> {
        if last_step(sql, left.root)?.as_deref() != Some("text") {
            return Ok(Err(Guard::Unanswered));
        }
        for session in &sessions {
            let queued: bool =
                sql.query_row(QUEUED, params![session.to_string()], |row| row.get(0))?;
            let kept = if queued {
                Guard::Queued
            } else if prompted_again(sql, *session)? {
                Guard::PromptedAgain
            } else if last_step(sql, *session)?.as_deref() == Some("steer") {
                Guard::SteerUnanswered
            } else {
                continue;
            };
            return Ok(Err(kept));
        }
        Ok(Ok(()))
    };
    shared.state.store().read(read).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read what was written to a pickup's Workspace");
        Err(Guard::Unreadable)
    })
}

/// What [`LAST_STEP`] says of `session`; `None` when it has done nothing yet.
///
/// # Errors
///
/// [`StoreError`] when the timeline can't be read.
fn last_step(sql: &Connection, session: SessionId) -> Result<Option<String>, StoreError> {
    let session = params![session.to_string()];
    Ok(sql
        .query_row(LAST_STEP, session, |row| row.get(0))
        .optional()?)
}

/// Whether the worktree of `git` is on `branch` with nothing uncommitted or
/// untracked and no commit its Base branch hasn't.
///
/// # Errors
///
/// The guard that keeps it.
fn nothing_to_lose(git: &WorkspaceGit, branch: &BranchName) -> Result<(), Guard> {
    let look = || {
        let repo = read::open(&git.worktree).ok()?;
        let (head, on) = read::head(&repo).ok()?;
        let base = stats::base_tip(&repo, git.base.as_ref()?, &git.remote)?;
        let ahead = read::ahead_behind(&repo, head, base).ok()?.0;
        let changed = read::status_paths(&repo).ok()?;
        Some((on, ahead, changed))
    };
    let (on, ahead, changed) = look().ok_or(Guard::Unreadable)?;
    Guard::OtherBranch.keeps_if(on.as_deref() != Some(branch.as_str()))?;
    Guard::Commits.keeps_if(ahead > 0)?;
    Guard::Changes.keeps_if(!changed.is_empty())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::failure::ContinueBy;
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::session::HarnessId;
    use ensemblr_core::timeline::TurnFailure;
    use ensemblr_core::{SessionId, WorkspaceId};
    use ensemblr_protocol::{ActivityBrief, ContinueAt, GoalStatus, SessionState, SessionSummary};

    use super::settled;

    /// Whether nothing `summary` shows keeps its Workspace.
    fn rests(summary: &SessionSummary) -> bool {
        settled(summary).is_ok()
    }

    /// A Session that answered and is idle.
    fn idle() -> SessionSummary {
        SessionSummary {
            id: SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            harness: HarnessId::Fake,
            model: None,
            thinking: None,
            name: None,
            state: SessionState::Idle,
            unread: 0,
            last_line: String::new(),
            queued: 0,
            context: None,
            rank: String::new(),
            modes: SessionModes::default(),
            closed_at: None,
            depth: 0,
            parent: None,
            worktree: None,
            activity: ActivityBrief::EMPTY,
            problem: None,
            continue_at: None,
            unresponsive_since: None,
            started_by_automation: None,
        }
    }

    #[test]
    fn a_session_with_anything_under_way_or_to_come_is_not_at_rest() {
        let working: [fn(&mut SessionSummary); 8] = [
            |summary| summary.state = SessionState::Running,
            |summary| summary.state = SessionState::AwaitingPlanReview,
            |summary| summary.state = SessionState::Starting,
            |summary| {
                summary.continue_at = Some(ContinueAt {
                    at: 1,
                    by: ContinueBy::Afk,
                });
            },
            |summary| summary.queued = 1,
            |summary| summary.activity.background = 1,
            |summary| summary.activity.stale = true,
            |summary| summary.activity.goal = Some(GoalStatus::Paused),
        ];

        for (at, change) in working.into_iter().enumerate() {
            let mut summary = idle();
            change(&mut summary);
            assert!(!rests(&summary), "case {at}: {summary:?}");
        }

        let mut failed = idle();
        failed.state = SessionState::Failed {
            failure: TurnFailure::NotSignedIn,
        };
        failed.activity.goal = Some(GoalStatus::Complete);
        assert!(rests(&idle()) && rests(&failed));
    }
}
