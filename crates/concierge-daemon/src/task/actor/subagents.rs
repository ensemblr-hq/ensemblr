//! The Subagents Claude starts in the Task (ADR 0052).
//!
//! A Subagent runs from the `Agent` call that starts it until its result,
//! which comes one of two ways: as the call's own result, or, since Claude
//! Code 2.1.29x starts every Subagent in the background, as the
//! notification that it ended, often after Claude's turn did. The Task
//! stays at work until every Subagent has ended, and Stop stops them.

use std::mem;
use std::time::Duration;

use concierge_claude::{
    AssistantMessage, BackgroundEnded, BackgroundOutcome, BackgroundStarted, ContentBlock, Session,
    UserMessage, starts_subagent,
};
use concierge_protocol::Update;
use concierge_store::TaskActivity;
use tokio::time::{Instant, timeout};

use super::session::WIND_DOWN;
use super::{Actor, Slot, describe};

/// What a failed Subagent's call reads as when Claude Code gave no reason.
const FAILED_WITHOUT_REASON: &str = "The Subagent failed without saying why.";

/// A Subagent that is running.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    /// The `Agent` call that started it.
    call: String,
    /// The Subagent that made that call, for one a Subagent started.
    parent: Option<String>,
    /// Claude Code's id for it, once Claude Code said it started: what
    /// stopping it takes.
    id: Option<String>,
}

/// The Subagents running in the Task's `claude`, in the order they
/// started.
#[derive(Debug, Default)]
pub(super) struct Subagents {
    running: Vec<Running>,
    /// When the Task's `claude` is stopped if the Subagents the user
    /// stopped haven't all ended by then.
    pub(super) stop_by: Option<Instant>,
}

impl Subagents {
    /// Whether none runs.
    pub(super) fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    /// The calls of those running, in the order they started.
    pub(super) fn calls(&self) -> Vec<String> {
        self.running
            .iter()
            .map(|running| running.call.clone())
            .collect()
    }

    fn get(&self, call: &str) -> Option<&Running> {
        self.running.iter().find(|running| running.call == call)
    }

    /// `call` starts a Subagent, made by the Subagent `parent` or by Claude
    /// when that is `None`. Whether that is news.
    fn called(&mut self, call: &str, parent: Option<&str>) -> bool {
        if self.get(call).is_some() {
            return false;
        }
        self.running.push(Running {
            call: call.to_owned(),
            parent: parent.map(str::to_owned),
            id: None,
        });
        true
    }

    /// Claude Code started `started`, which is a Subagent's work if its
    /// call is one, or it says so. Whether that is news.
    fn started(&mut self, started: &BackgroundStarted) -> bool {
        if let Some(running) = self
            .running
            .iter_mut()
            .find(|running| running.call == started.call)
        {
            running.id = Some(started.id.clone());
            return false;
        }
        if !started.is_subagent() {
            return false;
        }
        self.running.push(Running {
            call: started.call.clone(),
            parent: None,
            id: Some(started.id.clone()),
        });
        true
    }

    /// The Subagent `call` ended: it comes off the list, if it was on it.
    fn ended(&mut self, call: &str) -> Option<Running> {
        let index = self
            .running
            .iter()
            .position(|running| running.call == call)?;
        Some(self.running.remove(index))
    }

    /// The ids Claude Code gave the running Subagents, for stopping them.
    fn ids(&self) -> Vec<String> {
        self.running
            .iter()
            .filter_map(|running| running.id.clone())
            .collect()
    }

    /// Forgets them all, as when their `claude` stopped. Whether any ran.
    fn clear(&mut self) -> bool {
        self.stop_by = None;
        !mem::take(&mut self.running).is_empty()
    }
}

impl Actor {
    /// Notes the Subagents the `Agent` calls in `message` start. Called
    /// before the calls are recorded, so a client sees each one running as
    /// it sees the call.
    pub(super) fn subagents_called(&mut self, message: &AssistantMessage) {
        let parent = message.parent_tool_use_id.as_deref();
        let mut news = false;
        for block in &message.message.content {
            if let ContentBlock::ToolUse { id, name, .. } = block
                && starts_subagent(name)
            {
                news |= self.subagents.called(id, parent);
            }
        }
        if news {
            self.subagents_changed();
        }
    }

    /// Claude Code started work beside the conversation; a Subagent's
    /// gives the id that stops it.
    pub(super) fn background_started(&mut self, started: &BackgroundStarted) {
        if self.subagents.started(started) {
            self.subagents_changed();
        }
    }

    /// Keeps out of `activities`, the results in `message`, the result of
    /// an `Agent` call whose Subagent went on in the background: it only
    /// says so, and Claude Code says not to show it. The Subagent's end
    /// records the call's real result. Any other result of an `Agent`
    /// call ends its Subagent, which the caller hears about from
    /// [`Actor::subagents_answered`] once the result is recorded.
    pub(super) fn without_launches(
        &self,
        message: &UserMessage,
        activities: Vec<TaskActivity>,
    ) -> Vec<TaskActivity> {
        if !message.launched_in_background() {
            return activities;
        }
        activities
            .into_iter()
            .filter(|activity| {
                !matches!(activity, TaskActivity::ToolFinished { call, .. }
                    if self.subagents.get(call).is_some())
            })
            .collect()
    }

    /// The results in `message` were recorded; the Subagents whose calls
    /// they answer ended, unless they went on in the background.
    pub(super) async fn subagents_answered(&mut self, message: &UserMessage) {
        if message.launched_in_background() {
            return;
        }
        let mut news = false;
        for block in &message.message.content {
            if let ContentBlock::ToolResult { tool_use_id, .. } = block {
                news |= self.subagents.ended(tool_use_id).is_some();
            }
        }
        if news {
            self.subagents_ended().await;
        }
    }

    /// Work beside the conversation ended. A Subagent's end is its call's
    /// result: its final answer once it completed, and what went wrong if
    /// it failed. One that was stopped gets none, so it reads as stopped.
    pub(super) async fn background_ended(&mut self, ended: BackgroundEnded) {
        let Some(running) = self.subagents.get(&ended.call).cloned() else {
            return;
        };
        let finished = match ended.outcome {
            BackgroundOutcome::Completed => Some((ended.summary, false)),
            BackgroundOutcome::Stopped => None,
            BackgroundOutcome::Failed | BackgroundOutcome::Other(_) => {
                let reason = if ended.summary.trim().is_empty() {
                    FAILED_WITHOUT_REASON.to_owned()
                } else {
                    ended.summary
                };
                Some((reason, true))
            }
        };
        if let Some((output, failed)) = finished {
            let task = self.task.id();
            self.record_activities(vec![TaskActivity::ToolFinished {
                task,
                call: running.call.clone(),
                output,
                failed,
                subagent: running.parent,
            }])
            .await;
        }
        self.subagents.ended(&running.call);
        self.subagents_ended().await;
    }

    /// Stops every running Subagent the user asked to stop. Claude Code
    /// reports each one stopped; those that haven't ended within
    /// [`WIND_DOWN`] stop with the Task's `claude`.
    pub(super) async fn stop_subagents(&mut self) {
        if self.subagents.is_empty() {
            return;
        }
        let ids = self.subagents.ids();
        if let Slot::Running(session) = &mut self.session {
            for id in ids {
                match timeout(WIND_DOWN, session.stop_background(&id)).await {
                    Ok(Ok(())) => {}
                    // It may have ended on its own a moment ago.
                    Ok(Err(error)) => {
                        tracing::info!(task = %self.task.id(), error = %describe(&error), "couldn't stop a Subagent");
                    }
                    Err(_) => {
                        tracing::info!(task = %self.task.id(), "claude didn't take stopping a Subagent in time");
                    }
                }
            }
        }
        let deadline = Instant::now() + WIND_DOWN;
        self.subagents.stop_by.get_or_insert(deadline);
    }

    /// The Subagents the user stopped haven't all ended by the deadline.
    /// What `claude` already said is read first, since they may have ended
    /// in it; if they haven't, `claude` is stopped.
    pub(super) async fn subagents_overdue(&mut self) {
        while self.subagents.stop_by.is_some() {
            let Slot::Running(session) = &mut self.session else {
                break;
            };
            // Only what's there already: a zero timeout polls the event
            // once, and reading events is cancel safe.
            match timeout(Duration::ZERO, session.next_event()).await {
                Ok(Some(event)) => self.on_session_event(event).await,
                Ok(None) | Err(_) => break,
            }
        }
        if self.subagents.stop_by.take().is_some() && !self.subagents.is_empty() {
            tracing::warn!(task = %self.task.id(), "Subagents didn't stop; stopping claude");
            self.force_stop().await;
        }
    }

    /// Forgets the Subagents, whose `claude` stopped with them, and tells
    /// clients. The caller settles the status.
    pub(super) fn forget_subagents(&mut self) {
        if self.subagents.clear() {
            self.broadcast_subagents();
        }
    }

    /// A Subagent ended. Once none runs, a `claude` waiting to move to the
    /// Task's model can, if no turn holds it.
    async fn subagents_ended(&mut self) {
        if self.subagents.is_empty() {
            self.subagents.stop_by = None;
        }
        self.subagents_changed();
        self.restart_for_model().await;
    }

    /// Tells clients which Subagents run, and settles the status.
    fn subagents_changed(&mut self) {
        self.broadcast_subagents();
        self.settle_status();
    }

    fn broadcast_subagents(&mut self) {
        self.broadcast(&Update::SubagentsChanged {
            running: self.subagents.calls(),
        });
    }
}

#[cfg(test)]
mod tests {
    use concierge_claude::BackgroundStarted;
    use serde_json::json;

    use super::Subagents;

    fn started(id: &str, call: &str, kind: &str) -> BackgroundStarted {
        serde_json::from_value(json!({
            "task_id": id,
            "tool_use_id": call,
            "task_type": kind,
            "description": "Read alpha",
        }))
        .unwrap()
    }

    #[test]
    fn a_subagent_runs_from_its_call_until_it_ends_and_keeps_its_place() {
        let mut subagents = Subagents::default();

        assert!(subagents.called("toolu_a", None));
        assert!(subagents.called("toolu_b", None));
        assert!(!subagents.called("toolu_a", None));
        assert!(!subagents.started(&started("a1", "toolu_a", "local_agent")));

        assert_eq!(subagents.calls(), ["toolu_a", "toolu_b"]);
        assert_eq!(subagents.ids(), ["a1"]);
        assert_eq!(
            subagents.ended("toolu_a").unwrap().id.as_deref(),
            Some("a1")
        );
        assert!(subagents.ended("toolu_a").is_none());
        assert_eq!(subagents.calls(), ["toolu_b"]);
    }

    #[test]
    fn work_claude_code_says_is_a_subagent_runs_even_without_its_call() {
        let mut subagents = Subagents::default();

        assert!(!subagents.started(&started("b1", "toolu_bash", "local_bash")));
        assert!(subagents.started(&started("a1", "toolu_a", "local_agent")));

        assert_eq!(subagents.calls(), ["toolu_a"]);
    }

    #[test]
    fn forgetting_them_says_whether_any_ran_and_drops_the_deadline() {
        let mut subagents = Subagents {
            stop_by: Some(tokio::time::Instant::now()),
            ..Subagents::default()
        };

        assert!(!subagents.clear());
        assert!(subagents.called("toolu_a", Some("toolu_outer")));
        assert!(subagents.clear());
        assert!(subagents.is_empty() && subagents.stop_by.is_none());
    }
}
