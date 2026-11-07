//! Phase 11 as plain data (the lead's): what its commands' availability
//! depends on. Builder A's own model (the toggles' and the review bar's
//! facts, the queue's rows) is in `modes`, Builder C's (chips of every
//! kind, the linked row, the checkpoint picker's rows) in `files`.

pub(crate) mod connectors;
pub(crate) mod files;
pub(crate) mod modes;

use ensemblr_client::SessionState;
use ensemblr_core::WorkspaceId;

use crate::model::chat::{ChatCtx, TabKey};
use crate::model::workspaces::Store;

/// What phase 11's commands' availability depends on (`command::agent`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AgentCtx {
    /// The open tab's plan waits for the user's review.
    pub(crate) plan_pending: bool,
    /// A turn runs, or waits for the user, in the selected Workspace: its
    /// files can't be restored now.
    pub(crate) turns_running: bool,
}

impl AgentCtx {
    /// The context of `workspace`'s open tab (`chat`), its Sessions' state
    /// from `store`.
    pub(crate) fn of(store: &Store, chat: &ChatCtx, workspace: Option<WorkspaceId>) -> Self {
        let plan_pending = match chat.active {
            Some(TabKey::Session(session)) => store
                .sessions
                .get(&session)
                .is_some_and(|summary| summary.state == SessionState::AwaitingPlanReview),
            _ => false,
        };
        let turns_running = workspace.is_some_and(|workspace| {
            store.sessions.values().any(|summary| {
                summary.workspace == workspace
                    && matches!(
                        summary.state,
                        SessionState::Starting
                            | SessionState::Running
                            | SessionState::AwaitingApproval
                            | SessionState::AwaitingAnswer
                    )
            })
        });
        Self {
            plan_pending,
            turns_running,
        }
    }
}
