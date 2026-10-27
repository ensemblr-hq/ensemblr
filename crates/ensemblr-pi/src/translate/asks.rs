//! What Concierge's Pi extension asks and waits for, as Claude Code's
//! permission requests and Questions, and the answers going back.
//!
//! | Dialog | Event | Answer |
//! | --- | --- | --- |
//! | `input` titled `concierge:permission`, the call in its placeholder | permission for the call's tool | `{"behavior":"allow"}`, or `{"behavior":"deny","message","interrupt"}` |
//! | `input` titled `concierge:question`, the Questions in its placeholder | Questions | `{"answers":{<question>:<answer>}}`, `{"refused":<message>}` when refused, or dismissed when declined |
//! | any other dialog | none | dismissed at once: Concierge has no UI for it |
//!
//! A call another tool made, such as one in a `codemode` script, asks like
//! any other, with its `parentToolCallId` in the placeholder. It has no
//! `tool_use` in any assistant message, so its request names no call, as
//! Codex's approvals that match no item don't.
//!
//! The extension blocks a call whose dialog is dismissed or answered with
//! anything else. Pi dismisses a dialog itself when its call is aborted
//! and says nothing, so a call's end, and the turn's, withdraw what still
//! waits for it, as Claude Code's `control_cancel_request` does.

use ensemblr_harness::{
    DECLINED, Event, PermissionDecision, PermissionRequest, PermissionRequestId, QuestionRequest,
    SessionError,
};
use serde_json::{Map, Value, json};

use super::{Output, Translator, text, tools};
use crate::wire;

/// The name of Claude Code's Questions tool, which the extension adds to
/// Pi under the same name.
const QUESTION_TOOL: &str = "AskUserQuestion";

/// The dialogs that wait for the user, in the order they came.
#[derive(Debug, Default)]
pub(super) struct Asks {
    waiting: Vec<Asked>,
}

/// One dialog Pi waits on an answer to.
#[derive(Debug)]
struct Asked {
    /// What the daemon answers it under.
    id: PermissionRequestId,
    /// The dialog's own id, for the answer.
    dialog: String,
    /// The call it asks about.
    call: String,
    /// Whether it asks Questions rather than permission.
    question: bool,
}

impl Translator {
    pub(super) fn dialog(
        &mut self,
        id: &str,
        method: &str,
        title: &str,
        placeholder: &str,
        out: &mut Vec<Output>,
    ) {
        if !wire::is_concierges(method, title) {
            tracing::debug!(method, title, "dismissing a Pi extension's dialog");
            out.push(Output::Send(wire::dismiss(id)));
            return;
        }
        let Ok(asked) = serde_json::from_str::<Value>(placeholder) else {
            tracing::warn!("Concierge's Pi extension asked something unreadable; refusing it");
            out.push(Output::Send(wire::dismiss(id)));
            return;
        };
        let call = text(asked.get("toolCallId")).to_owned();
        let nested = asked
            .get("parentToolCallId")
            .is_some_and(|parent| !parent.is_null());
        // The call the request is about, as a `tool_use` the daemon knows.
        let known = (!call.is_empty() && !nested).then(|| call.clone());
        let permission_id = PermissionRequestId::new(format!("pi-{id}"));
        let event = if title == wire::PERMISSION_TITLE {
            let name = text(asked.get("toolName"));
            let input = asked.get("input").cloned().unwrap_or(json!({}));
            if known.is_some() {
                self.call(&call, name, &input, out);
            }
            let (tool, input) = tools::translate(name, &input, &self.paths);
            Event::PermissionRequest(permission(permission_id.clone(), tool, input, known))
        } else {
            let questions = asked.get("questions").cloned().unwrap_or(json!([]));
            let input = json!({"questions": questions});
            let Some(request) = QuestionRequest::read(permission_id.clone(), &input, known.clone())
            else {
                out.push(Output::Send(wire::dismiss(id)));
                return;
            };
            if known.is_some() {
                self.call(&call, QUESTION_TOOL, &input, out);
            }
            Event::Question(request)
        };
        self.asks.waiting.push(Asked {
            id: permission_id,
            dialog: id.to_owned(),
            call,
            question: title == wire::QUESTION_TITLE,
        });
        out.push(Output::Event(event));
    }

    pub(super) fn answer_ask(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
        out: &mut Vec<Output>,
    ) -> Result<(), SessionError> {
        let index = self
            .asks
            .waiting
            .iter()
            .position(|asked| asked.id == *id)
            .ok_or_else(|| SessionError::UnknownPermissionRequest(id.clone()))?;
        let asked = self.asks.waiting.remove(index);
        let answer = match (asked.question, decision) {
            (true, PermissionDecision::Allow { updated_input }) => updated_input
                .as_ref()
                .and_then(|input| input.get("answers"))
                .filter(|answers| answers.is_object())
                .map(|answers| wire::answer(&asked.dialog, &json!({"answers": answers}))),
            // A refusal (Ensemblr's AFK) tells the model what to do instead;
            // a declined Question is dismissed, as it always was.
            (true, PermissionDecision::Deny { message, .. }) => (message != DECLINED)
                .then(|| wire::answer(&asked.dialog, &json!({"refused": message}))),
            (false, PermissionDecision::Allow { .. }) => {
                Some(wire::answer(&asked.dialog, &json!({"behavior": "allow"})))
            }
            (false, PermissionDecision::Deny { message, interrupt }) => Some(wire::answer(
                &asked.dialog,
                &json!({"behavior": "deny", "message": message, "interrupt": interrupt}),
            )),
        };
        // A declined Question is dismissed: the extension tells the model
        // the user declined to answer.
        out.push(Output::Send(
            answer.unwrap_or_else(|| wire::dismiss(&asked.dialog)),
        ));
        Ok(())
    }

    /// Withdraws what still waits for the call `call`, or for any call.
    pub(super) fn withdraw(&mut self, call: Option<&str>, out: &mut Vec<Output>) {
        let (withdrawn, kept): (Vec<Asked>, Vec<Asked>) = std::mem::take(&mut self.asks.waiting)
            .into_iter()
            .partition(|asked| call.is_none_or(|call| asked.call == call));
        self.asks.waiting = kept;
        for asked in withdrawn {
            out.push(Output::Event(Event::PermissionCancelled(asked.id)));
        }
    }
}

/// A permission request to use `tool` with `input`.
fn permission(
    id: PermissionRequestId,
    tool: String,
    input: Value,
    call: Option<String>,
) -> PermissionRequest {
    PermissionRequest {
        id,
        tool_name: tool,
        input,
        tool_use_id: call,
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra: Map::new(),
    }
}
