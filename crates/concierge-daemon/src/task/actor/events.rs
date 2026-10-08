//! What the Task's `claude` says.

use concierge_claude::{
    ContentBlock, Delta, Event as ClaudeEvent, PartialMessage, PermissionDecision,
    PermissionRequest, Session, StreamEvent, TurnResult,
};
use concierge_protocol::{Resolution, TaskStatus, TurnOutcome, Update};

use super::{Actor, Slot, Waiting, describe};
use crate::notify::Notice;
use crate::task::{approval, record};

impl Actor {
    pub(super) async fn on_event(&mut self, event: ClaudeEvent) {
        let task = self.task.id();
        match event {
            ClaudeEvent::Init(_) => {
                self.turn.running = true;
                if self.prompts.is_empty() {
                    self.set_status(TaskStatus::Working);
                }
            }
            ClaudeEvent::Partial(partial) => self.on_partial(partial),
            ClaudeEvent::Assistant(message) if message.parent_tool_use_id.is_none() => {
                let wrote_text = message
                    .message
                    .content
                    .iter()
                    .any(|block| matches!(block, ContentBlock::Text { .. }));
                let activities = record::assistant_activities(task, &message);
                self.record_activities(activities).await;
                if wrote_text {
                    self.partial.clear();
                }
            }
            ClaudeEvent::User(message) if message.parent_tool_use_id.is_none() => {
                let activities = record::user_activities(task, &message);
                self.record_activities(activities).await;
            }
            ClaudeEvent::Result(result) => self.on_result(&result),
            ClaudeEvent::PermissionRequest(request) => self.on_permission(request).await,
            ClaudeEvent::PermissionCancelled(id) => {
                if let Some(index) = self.prompts.iter().position(|waiting| waiting.id == id) {
                    let waiting = self.prompts.remove(index);
                    self.resolved(waiting.prompt.request, Resolution::Withdrawn);
                }
            }
            // A subagent's messages, status changes and the rest stay out
            // of the Task's history.
            other => tracing::trace!(task = %task, event = ?other, "not recorded"),
        }
    }

    pub(super) fn on_partial(&mut self, partial: PartialMessage) {
        if partial.parent_tool_use_id.is_some() {
            return;
        }
        let delta = match partial.event {
            StreamEvent::MessageStart { .. } => {
                self.partial.clear();
                return;
            }
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::Text { text, .. },
                ..
            }
            | StreamEvent::ContentBlockDelta {
                delta: Delta::Text { text, .. },
                ..
            } => text,
            _ => return,
        };
        if !delta.is_empty() {
            self.partial.push_str(&delta);
            self.broadcast(&Update::Text { delta });
        }
    }

    pub(super) fn on_result(&mut self, result: &TurnResult) {
        let outcome = if self.turn.interrupting {
            TurnOutcome::Interrupted
        } else if result.is_error {
            TurnOutcome::Failed {
                message: describe_result(result),
            }
        } else {
            TurnOutcome::Completed
        };
        self.finish_turn(outcome);
    }

    pub(super) async fn on_permission(&mut self, request: PermissionRequest) {
        let level = self.task.access().level();
        let action = approval::action(&request.tool_name, level);
        if !self.task.approval_mode().asks_before(action) {
            if let Slot::Running(session) = &mut self.session
                && let Err(error) = session
                    .answer_permission(&request.id, PermissionDecision::allow())
                    .await
            {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't allow a tool call");
            }
            return;
        }
        let prompt = record::prompt(&request);
        self.prompts.push(Waiting {
            id: request.id,
            prompt: prompt.clone(),
        });
        self.broadcast(&Update::PermissionRequested {
            prompt: prompt.clone(),
        });
        self.set_status(TaskStatus::AwaitingApproval);
        if !self.has_subscribers() {
            self.shared.notifier.permission_needed(Notice {
                task: self.task.id(),
                title: self.title.clone(),
                action: record::prompt_summary(&prompt),
            });
        }
    }
}

fn describe_result(result: &TurnResult) -> String {
    if !result.errors.is_empty() {
        return record::sanitize(&result.errors.join("; "));
    }
    match result.result.as_deref() {
        Some(text) if !text.trim().is_empty() => record::sanitize(text),
        _ => "Claude's turn ended in an error.".to_owned(),
    }
}
