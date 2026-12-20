//! Each Workspace's [`Activity`], folded from its Sessions' summaries as
//! the hub sends them (phase 6): a Session's mark comes from its problem,
//! state and unread count, and of two equally urgent the one whose summary changed
//! last sets the Workspace's mark and last line. Closed Sessions count for
//! nothing, and a sub-agent counts only as working or idle (ADR 0158). A
//! terminal waiting at a password prompt (phase 9) is Needs you too.

use std::collections::BTreeSet;

use ensemblr_core::activity::{Mark, NeedsYou, SessionActivity, fold};
use ensemblr_core::failure::StartCause;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{ProblemKind, SessionState, SessionSummary};

use super::{Key, State};

impl State {
    /// `session`'s summary changed: of its Workspace's Sessions, it changed
    /// last.
    pub(super) fn changed_last(&mut self, session: SessionId) {
        let Some(workspace) = self.sessions.get(&session).map(|feed| feed.workspace()) else {
            return;
        };
        let facts = self.workspaces.entry(workspace).or_default();
        facts.sessions.retain(|known| *known != session);
        facts.sessions.push(session);
    }

    /// Folds the Activity of each Workspace a Session of `due` belongs to,
    /// and marks the summary of each whose Activity changed dirty for
    /// every summaries subscriber. Reading the summaries tells their feeds
    /// to tell the hub of the next change.
    pub(super) fn fold_activities(&mut self, due: &BTreeSet<SessionId>) {
        let touched: BTreeSet<_> = due
            .iter()
            .filter_map(|session| self.sessions.get(session))
            .map(|feed| feed.workspace())
            .collect();
        for workspace in touched {
            self.refold(workspace);
        }
    }

    /// Folds `workspace`'s Activity again: its open Sessions, then each of
    /// its terminals waiting at a password prompt, as Needs you (phase 9).
    /// An unread notification keeps its Needs you mark until opened. Its summary
    /// is dirty for every summaries subscriber if the folded Activity changed.
    pub(super) fn refold(&mut self, workspace: WorkspaceId) {
        let Some(facts) = self.workspaces.get_mut(&workspace) else {
            return;
        };
        let summaries: Vec<SessionSummary> = facts
            .sessions
            .iter()
            .filter_map(|session| self.sessions.get(session))
            .map(|feed| feed.read_summary())
            .collect();
        let sessions = summaries
            .iter()
            .filter(|summary| summary.state != SessionState::Closed)
            .map(|summary| SessionActivity {
                mark: mark(summary),
                unread: summary.shows_unread(),
                last_line: &summary.last_line,
            });
        let prompts = facts
            .dock
            .terminals
            .iter()
            .filter_map(|terminal| terminal.prompt.as_deref())
            .map(|prompt| SessionActivity {
                mark: Mark::NeedsYou {
                    why: NeedsYou::Password,
                },
                unread: false,
                last_line: prompt,
            });
        let notifications = facts
            .notification
            .as_deref()
            .map(|message| SessionActivity {
                mark: Mark::NeedsYou {
                    why: NeedsYou::Notification,
                },
                unread: true,
                last_line: message,
            });
        let activity = fold(sessions.chain(prompts).chain(notifications));
        if facts.activity == activity {
            return;
        }
        facts.activity = activity;
        if facts.lifecycle.is_some() {
            for subscriber in &mut self.summaries {
                subscriber.dirty.insert(Key::Workspace(workspace));
            }
        }
    }
}

/// The mark a Session lends its Workspace from its `summary`. A start
/// or resume problem uses the failed mark while the Harness cannot start.
/// A sub-agent counts as working during its turn and idle otherwise (ADR 0158).
pub(super) const fn mark(summary: &SessionSummary) -> Mark {
    if summary.depth == 0
        && !matches!(summary.state, SessionState::Closed)
        && let Some(problem) = &summary.problem
    {
        let failure = match problem.kind {
            ProblemKind::StartFailed {
                cause: StartCause::NotSignedIn,
            } => TurnFailure::NotSignedIn,
            _ => TurnFailure::Other,
        };
        return Mark::Failed { failure };
    }
    match summary.state {
        SessionState::Starting | SessionState::Running => Mark::Working,
        SessionState::AwaitingApproval
        | SessionState::AwaitingAnswer
        | SessionState::AwaitingPlanReview
            if summary.depth > 0 =>
        {
            Mark::Working
        }
        _ if summary.depth > 0 => Mark::Idle,
        SessionState::AwaitingApproval => Mark::NeedsYou {
            why: NeedsYou::Approval,
        },
        SessionState::AwaitingAnswer => Mark::NeedsYou {
            why: NeedsYou::Question,
        },
        SessionState::AwaitingPlanReview => Mark::NeedsYou {
            why: NeedsYou::Plan,
        },
        SessionState::Failed { failure } => Mark::Failed { failure },
        SessionState::Idle if summary.unread > 0 => Mark::Finished,
        SessionState::Idle | SessionState::Closed => Mark::Idle,
    }
}
