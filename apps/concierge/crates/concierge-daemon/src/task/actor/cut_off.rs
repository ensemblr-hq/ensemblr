//! What the history keeps of work a crash cuts off: the calls a dying
//! `claude` left open, and the mark that tells the next daemon this Task
//! was at work (see [`crate::task::cut_off`]).

use std::mem;

use concierge_event::{Event, Recorded, TaskActivity};

use super::Actor;
use crate::task::cut_off::mark_key;

/// A tool call that has no result yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OpenCall {
    call: String,
    /// The Subagent that made it, by the call that started the Subagent.
    subagent: Option<String>,
}

impl Actor {
    /// The call that started the Subagent which made the call `call`, one that
    /// has no result yet. `None` for a call of Claude's own, or an unknown one.
    pub(super) fn maker_of(&self, call: Option<&str>) -> Option<&str> {
        let call = call?;
        let open = self.open_calls.iter().find(|open| open.call == call)?;
        open.subagent.as_deref()
    }

    /// Follows the calls `recorded` opens and closes, and the reading of the
    /// history's clock it ends at.
    pub(super) fn note_recorded(&mut self, recorded: &Recorded) {
        self.last_at = self.last_at.max(recorded.at);
        let Event::Activity(activity) = &recorded.event else {
            return;
        };
        match activity {
            TaskActivity::ToolCalled { call, subagent, .. } => self.open_calls.push(OpenCall {
                call: call.clone(),
                subagent: subagent.clone(),
            }),
            TaskActivity::ToolFinished { call, .. }
            | TaskActivity::QuestionsAnswered {
                call: Some(call), ..
            } => self.open_calls.retain(|open| open.call != *call),
            _ => {}
        }
    }

    /// Records a failed result, `reason`, for every call the Task's
    /// `claude` left open when it ended: none will come.
    pub(super) async fn close_open_calls(&mut self, reason: &str) {
        let task = self.task.id();
        let results = self
            .open_calls
            .drain(..)
            .map(|open| TaskActivity::ToolFinished {
                task,
                call: open.call,
                output: reason.to_owned(),
                failed: true,
                refused: false,
                subagent: open.subagent,
                cause: None,
            })
            .collect();
        self.record_activities(results).await;
    }

    /// The agent that ran under `call` ended, so no result comes for what it
    /// left open. Records a failed one, `reason`, for each of its calls, or
    /// nothing without a reason: they then read as stopped, as `call` does
    /// until its own result is recorded.
    pub(super) async fn close_calls_under(&mut self, call: &str, reason: Option<&str>) {
        let (ended, open): (Vec<OpenCall>, Vec<OpenCall>) = mem::take(&mut self.open_calls)
            .into_iter()
            .partition(|open| open.call == call || open.subagent.as_deref() == Some(call));
        self.open_calls = open;
        let Some(reason) = reason else {
            return;
        };
        let task = self.task.id();
        let results = ended
            .into_iter()
            .filter(|open| open.call != call)
            .map(|open| TaskActivity::ToolFinished {
                task,
                call: open.call,
                output: reason.to_owned(),
                failed: true,
                refused: false,
                subagent: open.subagent,
                cause: None,
            })
            .collect();
        self.record_activities(results).await;
    }

    /// Keeps the store's mark of the Task at work in step with its status,
    /// so a daemon that dies while it works leaves the mark behind. It
    /// says when the work began: after the last event recorded so far.
    pub(super) async fn mark_work(&mut self) {
        let busy = self.status.is_busy();
        if busy == self.marked {
            return;
        }
        let value = if busy {
            self.last_at.to_packed().to_string()
        } else {
            String::new()
        };
        let key = mark_key(self.task.id());
        match self
            .shared
            .store
            .append_with_meta(Vec::new(), vec![(key, value)])
            .await
        {
            Ok(_) => self.marked = busy,
            Err(error) => {
                tracing::warn!(task = %self.task.id(), %error, "couldn't mark the Task at work");
            }
        }
    }
}
