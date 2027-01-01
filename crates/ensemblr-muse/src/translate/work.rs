//! Work beside the turn: backgrounded commands, subagents and goals.

use std::collections::HashMap;

use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundOutcome, BackgroundOutput, BackgroundStarted, Event,
    Goal, GoalStatus,
};
use serde_json::{Map, Value};

use super::{Translator, events, items, string};

/// A subagent the session may poll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Child {
    /// Muse's `subagentId`.
    pub subagent_id: String,
    /// The child's transcript session, or empty for a ready child with no readable session.
    pub session_id: String,
    /// Whether it finished and waits for one last read.
    pub result_ready: bool,
}

/// What a `subagent` item has said so far.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "MSP reports independent start, readiness, end and stop facts"
)]
struct Subagent {
    /// The task id: the item's `itemId`.
    task: String,
    /// The child's session id.
    session: Option<String>,
    /// What it was asked to do.
    objective: String,
    /// Whether its start was reported.
    reported: bool,
    /// Whether its result is ready.
    ready: bool,
    /// Whether the final transcript read has settled.
    drained: bool,
    /// Whether its end was reported.
    ended: bool,
    /// The item's own status, once it is terminal.
    status: Option<BackgroundOutcome>,
    /// The `resultStatus` of its `subagentResult`.
    result: Option<BackgroundOutcome>,
    /// Whether the user stopped it.
    owner_stopped: bool,
    /// The last thing it said.
    said: String,
}

impl Subagent {
    /// How it finished, or `None` while Muse hasn't said. The item's terminal
    /// status decides, then its result's, then a stop by the user.
    fn finished(&self) -> Option<BackgroundOutcome> {
        self.status
            .clone()
            .or_else(|| self.result.clone())
            .or_else(|| self.owner_stopped.then_some(BackgroundOutcome::Stopped))
    }
}

/// Background tasks and subagents of one session.
#[derive(Debug, Default)]
pub(super) struct Work {
    /// Every backgrounded call, by call id, and whether its end was reported.
    background: HashMap<String, bool>,
    /// Muse's `callId` to the call id of every tool call.
    calls: HashMap<String, String>,
    /// Each subagent's `Agent` call, by `subagentId`.
    spawns: HashMap<String, String>,
    /// The subagents, by `subagentId`.
    subagents: HashMap<String, Subagent>,
}

impl Work {
    /// Records the `callId` of the call `item`.
    pub(super) fn remember(&mut self, item: &Value, call: &str) {
        self.calls
            .insert(string(item, "callId").to_owned(), call.to_owned());
    }

    /// Whether `call` ever ran in the background.
    pub(super) fn is_backgrounded(&self, call: &str) -> bool {
        self.background.contains_key(call)
    }

    /// The `subagentId` a finished `subagent_spawn` call made, remembered
    /// with its call.
    pub(super) fn spawned(&mut self, item: &Value) -> Option<String> {
        if string(item, "tool") != "subagent_spawn" {
            return None;
        }
        let output: Value = serde_json::from_str(string(item, "visibleOutput")).ok()?;
        let subagent = output.get("subagent_id")?.as_str()?.to_owned();
        self.spawns
            .insert(subagent.clone(), string(item, "itemId").to_owned());
        Some(subagent)
    }

    /// Keeps the last text the subagent under `call` wrote.
    pub(super) fn say(&mut self, call: &str, text: &str) {
        let id = self
            .spawns
            .iter()
            .find(|(_, spawn)| *spawn == call)
            .map(|(id, _)| id.clone());
        if let Some(subagent) = id.and_then(|id| self.subagents.get_mut(&id))
            && subagent.result.is_none()
        {
            text.clone_into(&mut subagent.said);
        }
    }
}

impl Translator {
    /// Reports the call `item` as a background task, once, when Muse
    /// backgrounds it.
    pub(super) fn background(&mut self, item: &Value, out: &mut Vec<Event>) {
        if item
            .pointer("/backgroundStatus/state")
            .and_then(Value::as_str)
            != Some("backgrounded")
        {
            return;
        }
        let call = string(item, "itemId").to_owned();
        if self.completed.contains(&call) || self.work.is_backgrounded(&call) {
            return;
        }
        self.work.background.insert(call.clone(), false);
        self.open.retain(|open| open.call != call);
        out.push(events::tool_result(
            &self.session,
            None,
            &call,
            string(item, "visibleOutput").into(),
            false,
            true,
        ));
        let args = items::arguments(item);
        let (kind, description) = if string(item, "tool") == "monitor" {
            ("local_monitor", string(&args, "command"))
        } else {
            ("local_bash", string(&args, "command"))
        };
        out.push(Event::Background(Background::Started(BackgroundStarted {
            id: call.clone(),
            run_id: None,
            call: Some(call),
            kind: kind.to_owned(),
            is_backgrounded: Some(true),
            description: description.to_owned(),
            extra: Map::new(),
        })));
    }

    /// Ends the backgrounded call `item` finished, once.
    pub(super) fn background_ended(&mut self, item: &Value, out: &mut Vec<Event>) {
        let call = string(item, "itemId").to_owned();
        let printed = printed(item.get("visibleOutput"), false);
        self.end_task(
            &call,
            string(item, "status"),
            (string(item, "failureReason"), printed),
            out,
        );
    }

    /// Ends the backgrounded call a `backgroundTerminalCompletion` names.
    pub(super) fn background_completion(&mut self, item: &Value, out: &mut Vec<Event>) {
        let Some(done) = item.get("backgroundTerminalCompletion") else {
            return;
        };
        let Some(call) = self.work.calls.get(string(done, "toolCallId")).cloned() else {
            return;
        };
        let cut = done.get("outputTruncated").and_then(Value::as_bool) == Some(true);
        let printed = printed(done.get("output"), cut);
        self.end_task(
            &call,
            string(done, "terminalStatus"),
            (string(done, "reason"), printed),
            out,
        );
    }

    /// Reports the end of the background task `call` if it still runs: its
    /// `status`, why it ended so and what it printed, when Muse said.
    fn end_task(
        &mut self,
        call: &str,
        status: &str,
        (why, printed): (&str, Option<BackgroundOutput>),
        out: &mut Vec<Event>,
    ) {
        match self.work.background.get_mut(call) {
            Some(done) if !*done => *done = true,
            _ => return,
        }
        out.push(ended(call, call, outcome(status), (why, printed)));
    }

    /// Tracks a `subagent` item.
    pub(super) fn subagent(&mut self, item: &Value, out: &mut Vec<Event>) {
        let id = string(item, "subagentId").to_owned();
        let subagent = self.work.subagents.entry(id.clone()).or_default();
        string(item, "itemId").clone_into(&mut subagent.task);
        string(item, "objective").clone_into(&mut subagent.objective);
        if let Some(session) = item.get("childSessionId").and_then(Value::as_str) {
            subagent.session = Some(session.to_owned());
        }
        subagent.ready |= string(item, "controlStatus") == "resultReady";
        subagent.owner_stopped |= item.get("ownerStopped").and_then(Value::as_bool) == Some(true);
        let status = string(item, "status");
        if !matches!(status, "" | "inProgress") {
            subagent.status = Some(outcome(status));
            subagent.ready = true;
        }
        subagent.drained |= subagent.session.is_none() && subagent.ready;
        if let Some(summary) = item.pointer("/result/text").and_then(Value::as_str) {
            summary.clone_into(&mut subagent.said);
        }
        self.subagent_started(&id, out);
        self.settle_child(&id, out);
    }

    /// Reports a subagent's start once both its item and its spawning call
    /// are known.
    pub(super) fn subagent_started(&mut self, id: &str, out: &mut Vec<Event>) {
        let Some(call) = self.work.spawns.get(id).cloned() else {
            return;
        };
        let Some(subagent) = self.work.subagents.get_mut(id) else {
            return;
        };
        if subagent.reported || subagent.ended {
            return;
        }
        subagent.reported = true;
        out.push(Event::Background(Background::Started(BackgroundStarted {
            id: subagent.task.clone(),
            run_id: None,
            call: Some(call),
            kind: "local_agent".to_owned(),
            is_backgrounded: Some(true),
            description: subagent.objective.clone(),
            extra: Map::new(),
        })));
    }

    /// Keeps a `subagentResult`'s text as the child's summary, and its
    /// `resultStatus` as how the child finished.
    pub(super) fn subagent_result(&mut self, item: &Value, out: &mut Vec<Event>) {
        if let Some(subagent) = self.work.subagents.get_mut(string(item, "subagentId")) {
            string(item, "text").clone_into(&mut subagent.said);
            if let Some(status) = item.get("resultStatus").and_then(Value::as_str) {
                subagent.result = Some(outcome(status));
            }
        }
        self.settle_child(string(item, "subagentId"), out);
    }

    /// The `subagentId`, which `subagent/stop` names, of the published task
    /// `task`, or `None` when `task` is no subagent.
    pub(crate) fn subagent_id(&self, task: &str) -> Option<&str> {
        self.work
            .subagents
            .iter()
            .find(|(_, subagent)| subagent.task == task)
            .map(|(id, _)| id.as_str())
    }

    /// The subagents awaiting reads or outcomes, in `subagentId` order.
    pub(crate) fn children(&self) -> Vec<Child> {
        let mut children: Vec<Child> = self
            .work
            .subagents
            .iter()
            .filter(|(_, subagent)| !subagent.ended)
            .filter_map(|(id, subagent)| {
                Some(Child {
                    subagent_id: id.clone(),
                    session_id: subagent
                        .session
                        .clone()
                        .or_else(|| subagent.ready.then(String::new))?,
                    result_ready: subagent.ready,
                })
            })
            .collect();
        children.sort_by(|a, b| a.subagent_id.cmp(&b.subagent_id));
        children
    }

    /// The events of the completed `item` a `view/page` of the subagent `id`
    /// returned. An item seen before says nothing.
    pub(crate) fn child_item(&mut self, id: &str, item: &Value) -> Vec<Event> {
        let mut out = Vec::new();
        if let Some(call) = self.work.spawns.get(id).cloned() {
            self.child(item, &call, &mut out);
        }
        out
    }

    /// Settles the final read of child `id`, ending it once its outcome is known.
    pub(crate) fn child_ended(&mut self, id: &str) -> Vec<Event> {
        let mut out = Vec::new();
        if let Some(child) = self.work.subagents.get_mut(id) {
            child.drained = true;
        }
        self.settle_child(id, &mut out);
        out
    }

    /// Ends child `id` after its outcome grace expires, retaining known status and summary.
    pub(crate) fn child_unavailable(&mut self, id: &str) -> Vec<Event> {
        let mut out = Vec::new();
        if let Some(child) = self.work.subagents.get_mut(id) {
            child.drained = true;
            if child.finished().is_none() {
                child.result = Some(BackgroundOutcome::Failed);
            }
            if child.said.is_empty() {
                "Child result unavailable after the final read deadline"
                    .clone_into(&mut child.said);
            }
        }
        self.settle_child(id, &mut out);
        out
    }

    /// Ends child `id` only after both its transcript and outcome have settled.
    fn settle_child(&mut self, id: &str, out: &mut Vec<Event>) {
        if let Some(child) = self.work.subagents.get(id)
            && child.drained
            && let Some(finished) = child.finished()
        {
            self.end_subagent(id, finished, out);
        }
    }

    /// Ends the subagent `id` with `outcome`, once.
    fn end_subagent(&mut self, id: &str, outcome: BackgroundOutcome, out: &mut Vec<Event>) {
        let call = self.work.spawns.get(id).cloned();
        let Some(subagent) = self.work.subagents.get_mut(id) else {
            return;
        };
        if subagent.ended {
            return;
        }
        subagent.ended = true;
        if let Some(call) = call {
            out.push(ended(
                &subagent.task,
                &call,
                outcome,
                (&subagent.said, None),
            ));
        }
    }

    /// Ends every task and subagent still running, as stopped by `why`. A
    /// subagent that had already finished keeps its outcome.
    pub(super) fn stop_work(&mut self, why: &str, out: &mut Vec<Event>) {
        let mut calls: Vec<String> = self
            .work
            .background
            .iter_mut()
            .filter(|(_, done)| !**done)
            .map(|(call, done)| {
                *done = true;
                call.clone()
            })
            .collect();
        calls.sort();
        for call in calls {
            out.push(ended(&call, &call, BackgroundOutcome::Stopped, (why, None)));
        }
        let mut ids: Vec<String> = self.work.subagents.keys().cloned().collect();
        ids.sort();
        for id in ids {
            let finished = self.work.subagents.get(&id).and_then(Subagent::finished);
            self.end_subagent(&id, finished.unwrap_or(BackgroundOutcome::Stopped), out);
        }
    }
}

/// What a call printed: the whole of `text`, or its end when Muse `cut` it,
/// which never says how much there was. `None` when Muse sent no text.
fn printed(text: Option<&Value>, cut: bool) -> Option<BackgroundOutput> {
    let text = text?.as_str()?;
    Some(BackgroundOutput {
        text: text.to_owned(),
        total_bytes: text.len() as u64,
        truncated: cut,
    })
}

/// The end of the task `id` that the call `call` started, with what it
/// reported and what it printed.
fn ended(
    id: &str,
    call: &str,
    outcome: BackgroundOutcome,
    (summary, output): (&str, Option<BackgroundOutput>),
) -> Event {
    Event::Background(Background::Ended(BackgroundEnded {
        id: id.to_owned(),
        run_id: None,
        call: Some(call.to_owned()),
        outcome,
        summary: summary.to_owned(),
        exit_code: None,
        duration_ms: None,
        output,
        extra: Map::new(),
    }))
}

/// Muse's status word as a background outcome.
fn outcome(status: &str) -> BackgroundOutcome {
    match status {
        "cancelled" => BackgroundOutcome::Stopped,
        other => BackgroundOutcome::from(other.to_owned()),
    }
}

/// The goal a `session/goalChanged` reports, or none.
pub(super) fn goal(params: &Value) -> Event {
    Event::Goal(params.get("goal").and_then(|goal| {
        Some(Goal {
            objective: goal.get("objective")?.as_str()?.to_owned(),
            status: match goal.get("status")?.as_str()? {
                "active" => GoalStatus::Active,
                "paused" => GoalStatus::Paused,
                "blocked" => GoalStatus::Blocked,
                "usageLimited" => GoalStatus::UsageLimited,
                "complete" => GoalStatus::Complete,
                other => GoalStatus::Other(other.to_owned()),
            },
            iterations: None,
            last_reason: goal
                .get("currentWork")
                .and_then(Value::as_str)
                .map(str::to_owned),
            tokens_used: None,
            token_budget: None,
            elapsed_secs: None,
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_muse_never_sent_is_not_an_empty_one() {
        let sent = |text: &str, truncated| {
            Some(BackgroundOutput {
                text: text.to_owned(),
                total_bytes: text.len() as u64,
                truncated,
            })
        };
        assert_eq!(printed(Some(&"".into()), false), sent("", false));
        assert_eq!(printed(Some(&"tail".into()), true), sent("tail", true));
        assert_eq!(printed(Some(&Value::Null), false), None);
        assert_eq!(printed(None, false), None);
    }
}
