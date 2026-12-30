//! Recognizes Ensemblr's own calls and supplies the facts on their timeline lines.

mod details;

use ensemblr_ui::timeline::{CallState, ChatTab, ControlIcon, ToolCall, ToolKind};
use serde_json::Value;

use super::worktree;
use crate::strings::control_calls::{self as words, Action, Op};

/// Returns the Ensemblr operation named by a native or namespaced tool string.
pub(in super::super) fn operation(tool: &str) -> Option<Op> {
    Op::from_tool(tool.strip_prefix("mcp__ensemblr__").unwrap_or(tool))
}

/// Returns a result object from the daemon's JSON or an MCP text block containing it.
pub(in super::super) fn payload(text: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.is_object() {
        return Some(value);
    }
    let block = value.as_array()?.first()?;
    serde_json::from_str(block.get("text")?.as_str()?).ok()
}

/// Whether a questionnaire reply records no answers and no dismissal.
pub(in super::super) fn unanswered_questionnaire(reply: &Value) -> bool {
    reply.get("cancelled").and_then(Value::as_bool) == Some(false)
        && reply
            .get("answers")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
}

/// Reads the bounded wait summary from the start of a clipped daemon JSON reply.
fn wait_prefix(text: &str) -> Option<Value> {
    let summary = text
        .trim_start()
        .strip_prefix('{')?
        .trim_start()
        .strip_prefix(r#""agentSummary""#)?
        .trim_start()
        .strip_prefix(':')?;
    let value = serde_json::Deserializer::from_str(summary)
        .into_iter::<Value>()
        .next()?
        .ok()?;
    value
        .is_object()
        .then(|| serde_json::json!({"agentSummary": value}))
}

/// Returns nonempty text at `path` in the JSON `value`.
pub(in super::super) fn field<'a>(value: &'a Value, path: &str) -> Option<&'a str> {
    value
        .pointer(path)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// Returns the verb, icon and description of `call` from the tool's input and output.
pub(super) fn refine(
    call: ToolCall,
    tool: &str,
    input: &Value,
    output: Option<super::Output<'_>>,
) -> ToolCall {
    let Some(op) = operation(tool) else {
        return call;
    };
    let action = op.action();
    let result = output
        .and_then(|output| {
            payload(output.text).or_else(|| {
                if op == Op::WaitForAgents && output.truncated {
                    wait_prefix(output.text)
                } else {
                    None
                }
            })
        })
        .unwrap_or(Value::Null);
    let state = outcome(op, &call.state, &result);
    let facts = details::Facts {
        op,
        input,
        result: &result,
    };
    let (tab, target) = facts.target();
    let reason = match &state {
        CallState::Failed { reason } => reason.clone(),
        CallState::Refused if result.is_null() => {
            output.and_then(|output| super::reason(output.text))
        }
        CallState::Refused => result_reason(&result),
        _ => None,
    };
    let (icon, verb) = worktree::verb(op, input, &state, &result).map_or_else(
        || (action.icon, verb(action, facts, &state)),
        |verb| (ControlIcon::Worktree, verb),
    );
    ToolCall {
        kind: ToolKind::Control {
            icon,
            tab: tab.map(Box::new),
        },
        verb: verb.into(),
        target: reason.or_else(|| target.map(Into::into)),
        target_full: None,
        state,
        ..call
    }
}

/// Returns the result's application-level failure where MCP itself returned successfully.
fn outcome(op: Op, state: &CallState, result: &Value) -> CallState {
    let linear_rejected = matches!(
        op,
        Op::LinearListIssues
            | Op::KaneoListIssues
            | Op::LinearGetIssue
            | Op::KaneoGetIssue
            | Op::LinearGetMetadata
            | Op::KaneoGetMetadata
            | Op::LinearCreateComment
            | Op::KaneoCreateComment
            | Op::LinearCreateIssue
            | Op::KaneoCreateIssue
            | Op::LinearUpdateIssue
            | Op::KaneoUpdateIssue
    ) && matches!(
        field(result, "/status"),
        Some("failed" | "not-connected" | "not-found" | "refused")
    );
    if op == Op::SaveMemory
        && *state == CallState::Done
        && result.get("saved").and_then(Value::as_bool) == Some(false)
    {
        return CallState::Failed { reason: None };
    }
    let rejected = linear_rejected
        || matches!(field(result, "/outcome"), Some("failed"))
        || result.get("ok").and_then(Value::as_bool) == Some(false)
        || (op == Op::CloseTab && result.get("closed").and_then(Value::as_bool) == Some(false));
    if (*state == CallState::Done && rejected) || state.is_failed() {
        CallState::Failed {
            reason: result_reason(result).or_else(|| match state {
                CallState::Failed { reason } => reason.clone(),
                _ => None,
            }),
        }
    } else {
        state.clone()
    }
}

/// Returns an actionable failure reason from a structured Control reply.
fn result_reason(result: &Value) -> Option<gpui::SharedString> {
    ["/error/message", "/error", "/message", "/reason", "/note"]
        .into_iter()
        .find_map(|path| field(result, path))
        .and_then(super::reason)
}

/// Returns the action wording, including outcomes more specific than a successful transport.
fn verb(action: Action, facts: details::Facts<'_>, state: &CallState) -> String {
    use Op as O;
    let option = match (facts.op, state) {
        (O::StartConversation, _) if facts.asked("/peer") => return words::PEER.verb(state),
        (O::WaitForAgents, _) => {
            return facts
                .agent_count()
                .map_or_else(|| action.verb(state), |count| words::waiting(count, state));
        }
        (O::SetName, CallState::Done) if facts.replied_no("/applied") => {
            Some(words::TITLE_KEPT.get())
        }
        (O::SetBranchName, CallState::Done) if facts.replied_no("/applied") => {
            Some(words::BRANCH_KEPT.get())
        }
        (
            O::FocusTab | O::FocusDockTab | O::FocusPanel | O::FocusWorkspace | O::OpenTab,
            CallState::Done,
        ) if facts.replied_no("/focused") => Some(words::FOCUS_UNAVAILABLE.get()),
        (O::OpenTab, CallState::Done) if field(facts.result, "/note").is_some() => {
            Some(words::FOCUS_UNAVAILABLE.get())
        }
        (O::SendFollowUp, CallState::Done) if facts.replied_no("/delivered") => {
            Some(words::FOLLOW_UP_DEFERRED.get())
        }
        (O::StartTerminal, CallState::Done) if facts.replied_yes("/restarted") => {
            Some(words::TERMINAL_RESTARTED.get())
        }
        (O::StopTerminal, CallState::Running) if facts.asked("/close") => {
            Some(words::TERMINAL_CLOSING.get())
        }
        (O::StopTerminal, CallState::Done)
            if facts.result.pointer("/closed").and_then(Value::as_bool) == Some(true) =>
        {
            Some(words::TERMINAL_CLOSED.get())
        }
        (O::MergePullRequest, CallState::Done)
            if field(facts.result, "/outcome") == Some("queued") =>
        {
            Some(words::MERGE_QUEUED.get())
        }
        (O::StartReview, CallState::Done) if facts.replied_yes("/reused") => {
            Some(words::REVIEW_REUSED.get())
        }
        (O::AskUserQuestion, CallState::Done) if unanswered_questionnaire(facts.result) => {
            Some(words::QUESTIONS_UNANSWERED.get())
        }
        (O::CancelJob, CallState::Done) => cancellation_verb(facts.result),
        (O::SaveMemory, CallState::Done)
            if facts
                .result
                .pointer("/replaced")
                .and_then(Value::as_array)
                .is_some_and(|replaced| !replaced.is_empty()) =>
        {
            Some(words::MEMORY_UPDATED.get())
        }
        (O::RunQueued, CallState::Done) => facts.job_verb(),
        _ => None,
    };
    option.map_or_else(|| action.verb(state), str::to_owned)
}

/// Returns the cancellation outcome from the job state in `result`, or the
/// default action wording when the job was cancelled.
fn cancellation_verb(result: &Value) -> Option<&'static str> {
    match field(result, "/job/state") {
        Some("running") => Some(words::CANCELLATION_REQUESTED.get()),
        Some("exited") => Some(words::JOB_ALREADY_FINISHED.get()),
        Some("cancelled") => None,
        _ => Some(words::CANCELLATION_STATUS_UNKNOWN.get()),
    }
}

/// Makes an unresolved tab reference from the identifier and optional title on the wire.
fn tab(id: &str, title: Option<&str>) -> ChatTab {
    ChatTab::new(id.to_owned(), title.map(|title| title.to_owned().into()))
}

#[cfg(test)]
mod tests;
