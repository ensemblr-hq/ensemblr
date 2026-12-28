//! The Harness's `PreToolUse` hook (ADR 0299): the Task decides about a shell
//! command, write or MCP call before the Harness's own rules run it.
//!
//! A call the hook lets go on is remembered once, so the permission request
//! those rules may still send for it raises no second card. A call it holds
//! for the user ends by their answer, or is refused: by a Stop, by the end of
//! what asked, or after the longest wait.

use std::mem;

use concierge_protocol::Resolution;
use ensemblr_harness::{
    PermissionDecision, PermissionRequest, PermissionRequestId, STOPPED, SessionError,
};
use serde_json::Value;
use tokio::time::Instant;

use super::{Actor, Slot, Waiting, describe};
use crate::task::approval;

/// Why a held call is refused once the longest wait passed.
const UNANSWERED: &str =
    "Nobody answered the approval prompt in time, so Concierge refused this call.";

/// Why a hook that names no call is refused: it couldn't be told apart from
/// the request that follows it.
const UNNAMED: &str = "Concierge couldn't tell which call this is, so it refused it.";

/// Why a held call is refused when the Task's Harness is about to stop.
pub(super) const CLOSING: &str = "Concierge is stopping this session, so it refused this call.";

/// Why a held call is refused when what asked for it is over.
pub(super) const WITHDRAWN: &str =
    "Nobody answered before the request was withdrawn, so Concierge refused this call.";

/// A call the hook let go on.
#[derive(Debug)]
pub(super) struct Allowance {
    /// The Subagent that makes the call, or `None` for the agent itself.
    pub(super) agent: Option<String>,
    /// The tool it calls.
    pub(super) tool: String,
    /// Exactly what it gives the tool.
    pub(super) input: Value,
}

impl Actor {
    /// Decides about the call the hook asks about. A call that changes and
    /// reaches nothing goes on; the others follow the Approval mode, the
    /// Access level and the Connectors, as a permission request does.
    ///
    /// `request` is the hook's, answered through the session by its id.
    pub(super) async fn on_tool_gate(&mut self, request: PermissionRequest) {
        if !approval::judged_at_hook(&request.tool_name, &request.input) {
            self.allow(&request.id).await;
            return;
        }
        let stopping = request.agent_id.is_some() && self.subagents.stop_by.is_some();
        let refusal = match (stopping, &request.tool_use_id) {
            (true, _) => Some(STOPPED),
            (false, None) => Some(UNNAMED),
            (false, Some(_)) => None,
        };
        if let Some(message) = refusal {
            self.refuse_unasked(&request.id, request.tool_use_id, message)
                .await;
            return;
        }
        let until = Instant::now() + self.shared.tool_gate_hold;
        self.on_permission(request, Some(until)).await;
    }

    /// Tells the Harness the request `id` may go ahead. Returns whether it
    /// was told.
    pub(super) async fn allow(&mut self, id: &PermissionRequestId) -> bool {
        let Slot::Running(session) = &mut self.session else {
            return false;
        };
        match session
            .answer_permission(id, PermissionDecision::allow())
            .await
        {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't allow a tool call");
                false
            }
        }
    }

    /// Whether `request` repeats a call the hook let go on: the same call id,
    /// Subagent, tool and input. The call's allowance is used up either way.
    pub(super) fn take_allowance(&mut self, request: &PermissionRequest) -> bool {
        request
            .tool_use_id
            .as_deref()
            .and_then(|call| self.allowances.remove(call))
            .is_some_and(|allowance| {
                allowance.agent == request.agent_id
                    && allowance.tool == request.tool_name
                    && allowance.input == request.input
            })
    }

    /// Forgets the allowances of the turn that ended, keeping those of the
    /// Subagents that go on.
    pub(super) fn end_turn_allowances(&mut self) {
        let subagents = &self.subagents;
        self.allowances.retain(|_, allowance| {
            allowance
                .agent
                .as_deref()
                .is_some_and(|agent| subagents.runs_as(agent))
        });
    }

    /// When the held call that waited longest is refused.
    pub(super) fn hold_expires(&self) -> Option<Instant> {
        self.prompts
            .iter()
            .filter_map(|waiting| waiting.held_until)
            .min()
    }

    /// Refuses the held calls whose wait is over.
    pub(super) async fn refuse_unanswered(&mut self) {
        let now = Instant::now();
        let due: Vec<String> = self
            .prompts
            .iter_mut()
            .filter(|waiting| waiting.held_until.is_some_and(|until| until <= now))
            .map(|waiting| {
                waiting.held_until = None;
                waiting.prompt.request.clone()
            })
            .collect();
        for request in due {
            let decision = PermissionDecision::deny(UNANSWERED);
            if let Err(failure) = self.conclude(&request, decision, Resolution::Denied).await {
                tracing::warn!(task = %self.task.id(), %failure, "couldn't refuse an unanswered call");
            }
        }
    }

    /// Refuses the held calls `which` picks, telling the Harness `message`,
    /// and withdraws their cards.
    pub(super) async fn refuse_held(&mut self, message: &str, which: fn(&Waiting) -> bool) {
        let (held, kept) = mem::take(&mut self.prompts)
            .into_iter()
            .partition(|waiting| waiting.held_until.is_some() && which(waiting));
        self.prompts = kept;
        self.withdraw(held, message).await;
        self.settle_status();
    }

    /// Refuses the hook `waiting` holds, if it holds one that still has no
    /// answer, telling the Harness `message`. One answered already, as by a
    /// Stop, or cancelled by the Harness is left alone.
    pub(super) async fn release_hook(&mut self, waiting: &Waiting, message: &str) {
        if waiting.held_until.is_none() {
            return;
        }
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        match session
            .answer_permission(&waiting.id, PermissionDecision::deny(message))
            .await
        {
            Ok(()) => self.refused.extend(waiting.call.clone()),
            Err(SessionError::UnknownPermissionRequest(_)) => {}
            Err(error) => {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't refuse a held call");
            }
        }
    }
}
