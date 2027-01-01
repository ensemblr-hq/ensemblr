//! The Harness's `PreToolUse` hook (ADR 0299): the Task decides about a shell
//! command, write or MCP call before the Harness's own rules run it. Codex's
//! hook decides shell commands alone: its patches give the hook nothing to
//! read, and an MCP call there has a name and no server, so both are judged
//! when Codex asks.
//!
//! A call the hook lets go on is remembered once, so the permission request
//! those rules may still send for it raises no second card. A call it holds
//! for the user ends by their answer, or is refused: by a Stop, by the end of
//! what asked, or after the longest wait.

use std::collections::HashSet;
use std::mem;

use concierge_core::Harness;
use concierge_protocol::Resolution;
use ensemblr_harness::{PATCH_CALL, PermissionDecision, PermissionRequest, STOPPED, SessionError};
use serde_json::Value;
use tokio::time::Instant;

use super::approving::By;
use super::{Actor, Waiting, describe};
use crate::task::approval;

/// Why a held call is refused once the longest wait passed.
pub(super) const UNANSWERED: &str =
    "Nobody answered the approval prompt in time, so Concierge refused this call.";

/// Why a hook that names no call is refused: it couldn't be told apart from
/// the request that follows it.
const UNNAMED: &str = "Concierge couldn't tell which call this is, so it refused it.";

/// Why a shell command the hook gives no text of is refused.
const UNREAD: &str = "Concierge couldn't read this command, so it refused it.";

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
    /// Whether the user was asked about it and allowed it.
    pub(super) asked: bool,
    /// The files of a patch run as this command that it has covered.
    pub(super) covered: HashSet<String>,
}

impl Actor {
    /// Decides about the call the hook asks about. A call that changes and
    /// reaches nothing goes on; the others follow the Approval mode, the
    /// Access level and the Connectors, as a permission request does. A
    /// Subagent's hook is refused while the user's Stop holds, also one that
    /// comes after the last Subagent ended.
    ///
    /// `request` is the hook's, answered through the session by its id.
    pub(super) async fn on_tool_gate(&mut self, request: PermissionRequest) {
        if !approval::judged_at_hook(&request.tool_name, &request.input) {
            self.allow(&request).await;
            return;
        }
        let stopping = request.agent_id.is_some()
            && (self.subagents.stop_by.is_some() || self.stop_hold.holds());
        let unnamed = request.tool_use_id.as_deref().is_none_or(str::is_empty);
        let unread = request.tool_name == "Bash"
            && !request.input.get("command").is_some_and(Value::is_string);
        let refusal = if stopping {
            Some(STOPPED)
        } else if unnamed {
            Some(UNNAMED)
        } else {
            unread.then_some(UNREAD)
        };
        if let Some(message) = refusal {
            self.refuse_unasked(&request, message).await;
            return;
        }
        let until = Instant::now() + request.hold_left(self.shared.tool_gate_hold);
        self.on_permission(request, Some(until)).await;
    }

    /// Tells the Harness that asks that `request` may go ahead. Returns
    /// whether it was told.
    pub(super) async fn allow(&mut self, request: &PermissionRequest) -> bool {
        let Some(session) = self.session_of(request.agent_id.as_deref()) else {
            return false;
        };
        match session
            .answer_permission(&request.id, PermissionDecision::allow())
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
    /// Of a Codex command only the command is compared (see [`same_input`]).
    /// A file of a patch is covered as [`Actor::covers_patch`] says.
    pub(super) fn take_allowance(&mut self, request: &PermissionRequest) -> bool {
        let harness = self.caller(request.agent_id.as_deref()).harness;
        let patch = request.extra.get(PATCH_CALL).and_then(Value::as_str);
        if harness == Harness::Codex
            && let Some(patch) = patch
        {
            return self.covers_patch(request, patch);
        }
        request
            .tool_use_id
            .as_deref()
            .and_then(|call| self.allowances.remove(call))
            .is_some_and(|allowance| {
                allowance.agent == request.agent_id
                    && allowance.tool == request.tool_name
                    && same_input(harness, &allowance.tool, &allowance.input, &request.input)
            })
    }

    /// Whether the shell command the user allowed at the hook covers
    /// `request`, a file of the patch Codex ran it as under the call id
    /// `patch`, so that one call asks one question. Each file is covered
    /// once. A command that went ahead unasked covers nothing: what its patch
    /// does, such as a delete, is judged by itself.
    fn covers_patch(&mut self, request: &PermissionRequest, patch: &str) -> bool {
        let file = request.tool_use_id.clone().unwrap_or_default();
        self.allowances.get_mut(patch).is_some_and(|allowance| {
            allowance.asked
                && allowance.tool == "Bash"
                && allowance.agent == request.agent_id
                && allowance.covered.insert(file)
        })
    }

    /// Forgets the allowances of the turn that ended, keeping those of the
    /// Subagents that go on.
    pub(super) fn end_turn_allowances(&mut self) {
        let allowances = mem::take(&mut self.allowances);
        self.allowances = allowances
            .into_iter()
            .filter(|(_, allowance)| {
                allowance
                    .agent
                    .as_deref()
                    .is_some_and(|agent| self.is_at_work(agent))
            })
            .collect();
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
            let concluded = self.conclude(&request, decision, Resolution::Denied, By::Concierge);
            if let Err(failure) = concluded.await {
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
        let Some(session) = self.session_of(waiting.agent.as_deref()) else {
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

/// Whether `asked`, the input of a Harness's own request for a call of `tool`,
/// is what the hook judged as `judged`. Codex's request names a command and
/// nothing else, while its hook's input can carry more, so a Codex command is
/// compared by itself.
fn same_input(harness: Harness, tool: &str, judged: &Value, asked: &Value) -> bool {
    if harness == Harness::Codex && tool == "Bash" {
        judged.get("command") == asked.get("command")
    } else {
        judged == asked
    }
}
