//! Whether a Workspace its pickup is done with is free to go: nothing in it
//! works or waits, the user hasn't taken it over and archiving it would lose
//! nothing. What can't be read counts against it. The checks in memory come
//! first and git last.

use std::sync::Arc;

use ensemblr_core::plan::PlanState;
use ensemblr_core::{BranchName, Lifecycle, MoveId, SessionId, WorkspaceId};
use ensemblr_protocol::{GoalStatus, SessionState, SessionSummary, WorkState};
use rusqlite::{Connection, params};

use super::left::{self, Left};
use crate::control::ops::conversation::turn_open;
use crate::git::{WorkspaceGit, read};
use crate::moves::{busy, hold};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::{review, sessions, stats, terminals, workspaces};

/// The prompts of a Session's own thread that something other than the daemon's
/// Continue at reset sent. A record doesn't say who sent one.
const PROMPTS: &str = "SELECT COUNT(*) FROM timeline WHERE session = ?1 AND kind = 'user_prompt'
     AND parent_call IS NULL AND json_extract(body, '$.kind.continued_by') IS NULL";

/// Whether the last step of a Session's own thread was text: the newest of what
/// it wrote, thought or ran, what it was told and a turn that failed. A failure
/// the user's Stop writes is one. No row says that a turn ended well, so one a
/// restart, or closing its chat, cut off right after a text passes.
const ANSWERED: &str = "SELECT EXISTS (SELECT 1 FROM (SELECT kind FROM timeline
     WHERE session = ?1 AND parent_call IS NULL AND kind IN
         ('text', 'thinking', 'tool_call', 'tool_result', 'user_prompt', 'failure')
     ORDER BY seq DESC LIMIT 1) WHERE kind = 'text')";

/// Whether any message waits in a Session's queue, a parked one included.
const QUEUED: &str = "SELECT EXISTS (SELECT 1 FROM queued_messages WHERE session = ?1)";

/// Whether a later check could still archive `workspace`: no pull or merge
/// request is on record for it and none of its Sessions holds a second prompt.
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

/// Whether `session` holds a prompt beyond the one it was started with.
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
pub(super) fn looks_free(shared: &Shared, left: &Left) -> bool {
    let holds_work = shared
        .live
        .hub
        .changes(left.workspace)
        .is_some_and(|changes| changes.files > 0 || changes.ahead > 0);
    !holds_work
        && !shared.automations.has_failed_to_archive(left.workspace)
        && untaken_and_at_rest(shared, left, None)
}

/// Whether the Workspace of `left` may be archived now. `own` is the hold the
/// caller has on it.
pub(super) async fn is_free(shared: &Arc<Shared>, left: &Left, own: Option<MoveId>) -> bool {
    untaken_and_at_rest(shared, left, own)
        && busy::of(shared, left.workspace).await.is_empty()
        && unwritten_and_merged(shared, left).await
}

/// Whether no other hold than `own` is on the Workspace of `left`, its record
/// shows the user left it alone, no app shows it, no pull request was recorded
/// for it, its terminals are idle and each of its Sessions is at rest. All of
/// it is read from memory, at once.
pub(super) fn untaken_and_at_rest(shared: &Shared, left: &Left, own: Option<MoveId>) -> bool {
    record_untaken(shared, left)
        && hold::holding(shared, left.workspace).is_none_or(|held| Some(held) == own)
        && !review::open_in_an_app(shared, left.workspace)
        && !terminals::has_work(shared, left.workspace)
        && unrequested(shared, left.workspace)
        && left::sessions_of(shared, left.workspace)
            .into_iter()
            .all(|session| at_rest(shared, session))
}

/// Whether the record of the Workspace of `left` is live and ready, not
/// pinned, never archived, with no live Child worktree, no chat outside the
/// pickup's own tree and no plan still open.
fn record_untaken(shared: &Shared, left: &Left) -> bool {
    let records = shared.state.records();
    records
        .workspaces
        .get(&left.workspace)
        .is_some_and(|entry| {
            let workspace = &entry.workspace;
            entry.work == WorkState::Ready
                && entry.archive.is_none()
                && workspace.lifecycle == Lifecycle::Live
                && !workspace.pinned
                && workspace.live_children().next().is_none()
                && workspace.sessions.iter().all(|(id, record)| {
                    (*id == left.root || record.lineage.root == Some(left.root))
                        && !record.plan.as_ref().is_some_and(|plan| {
                            matches!(plan.state, PlanState::Pending | PlanState::Refining)
                        })
                })
        })
}

/// Whether `session` neither works nor waits: no turn, reserved turn or plan
/// being handed off, and [`rests`].
fn at_rest(shared: &Shared, session: SessionId) -> bool {
    shared
        .live
        .hub
        .session(session)
        .is_some_and(|feed| rests(&feed.summary()))
        && !turn_open(shared, session)
        && !shared
            .agent
            .modes
            .facts(session)
            .is_some_and(|facts| facts.running)
        && !shared.agent.plans.handing_off(session)
}

/// Whether `summary` shows a Session with nothing under way or to come: no turn
/// or review, no armed Continue at reset, no queued message, no background work
/// it has or may have, and no unfinished goal.
fn rests(summary: &SessionSummary) -> bool {
    matches!(
        summary.state,
        SessionState::Idle | SessionState::Failed { .. } | SessionState::Closed
    ) && summary.continue_at.is_none()
        && summary.queued == 0
        && summary.activity.background == 0
        && !summary.activity.stale
        && matches!(summary.activity.goal, None | Some(GoalStatus::Complete))
}

/// Whether the pickup's Session of `left` finished with an answer, only the
/// pickup wrote to its Workspace and its worktree holds nothing its Base branch
/// doesn't, read off the async threads.
async fn unwritten_and_merged(shared: &Arc<Shared>, left: &Left) -> bool {
    let branch = {
        let records = shared.state.records();
        records
            .workspaces
            .get(&left.workspace)
            .map(|entry| entry.workspace.branch.clone())
    };
    let (Some(branch), Ok(git)) = (branch, workspaces::git(shared, left.workspace)) else {
        return false;
    };
    let shared = Arc::clone(shared);
    let left = *left;
    tokio::task::spawn_blocking(move || unwritten(&shared, &left) && nothing_to_lose(&git, &branch))
        .await
        .unwrap_or(false)
}

/// Whether the root Session of `left` got as far as an answer, no message waits
/// for any Session of its Workspace and none holds a prompt but the one it was
/// started with, a sub-agent's brief included.
fn unwritten(shared: &Shared, left: &Left) -> bool {
    let sessions = left::sessions_of(shared, left.workspace);
    sessions::flush_timeline(shared);
    let read = |sql: &Connection| -> Result<bool, StoreError> {
        let root = params![left.root.to_string()];
        if !sql.query_row(ANSWERED, root, |row| row.get::<_, bool>(0))? {
            return Ok(false);
        }
        for session in &sessions {
            let queued: bool =
                sql.query_row(QUEUED, params![session.to_string()], |row| row.get(0))?;
            if queued || prompted_again(sql, *session)? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    shared.state.store().read(read).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read what was written to a pickup's Workspace");
        false
    })
}

/// Whether the worktree of `git` is on `branch` with nothing uncommitted or
/// untracked and no commit its Base branch hasn't.
fn nothing_to_lose(git: &WorkspaceGit, branch: &BranchName) -> bool {
    let clean = || {
        let repo = read::open(&git.worktree).ok()?;
        let (head, on) = read::head(&repo).ok()?;
        let base = stats::base_tip(&repo, git.base.as_ref()?, &git.remote)?;
        let ahead = read::ahead_behind(&repo, head, base).ok()?.0;
        let changed = read::status_paths(&repo).ok()?;
        Some(on.as_deref() == Some(branch.as_str()) && ahead == 0 && changed.is_empty())
    };
    clean() == Some(true)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::failure::ContinueBy;
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::session::HarnessId;
    use ensemblr_core::timeline::TurnFailure;
    use ensemblr_core::{SessionId, WorkspaceId};
    use ensemblr_protocol::{ActivityBrief, ContinueAt, GoalStatus, SessionState, SessionSummary};

    use super::rests;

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
