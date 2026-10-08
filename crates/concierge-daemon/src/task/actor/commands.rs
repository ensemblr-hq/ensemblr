//! What clients ask a Task to do.

use concierge_claude::{PermissionDecision, Session, SessionError};
use concierge_core::ApprovalMode;
use concierge_protocol::{
    Failure, FailureKind, PermissionAnswer, RequestId, Resolution, TaskStatus, TurnOutcome,
};
use concierge_store::{Author, Event, TaskActivity, TaskEvent};

use super::{Actor, Slot, describe};
use crate::connection::ConnectionId;
use crate::task::{approval, record};

/// What Claude is told when a client refuses a tool without saying why.
const DEFAULT_REFUSAL: &str = "The user refused to let Claude use this tool.";

impl Actor {
    pub(super) async fn send(&mut self, text: String) -> Result<(), Failure> {
        if self.archived {
            return Err(Failure::new(
                FailureKind::Archived,
                "This Task is archived. Unarchive it to send it a message.",
            ));
        }
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "A message can't be empty.",
            ));
        }
        let task = self.task.id();
        let mut events: Vec<Event> = vec![
            TaskActivity::Message {
                task,
                author: Author::User,
                text: text.clone(),
            }
            .into(),
        ];
        if self.title.is_none()
            && let Some(title) = record::title_from(&text)
        {
            events.push(TaskEvent::Renamed { task, title }.into());
        }
        self.record(events).await?;

        self.turn.running = true;
        if self.prompts.is_empty() {
            self.set_status(TaskStatus::Working);
        }
        let running = match &mut self.session {
            Slot::Running(session) => !session.has_exited(),
            Slot::Starting(_) | Slot::Stopped => false,
        };
        if running {
            self.write_message(&text).await;
        } else {
            if matches!(self.session, Slot::Running(_)) {
                // It ended and nothing has noticed yet.
                self.exited().await;
                self.turn.running = true;
                self.set_status(TaskStatus::Working);
            }
            self.queued.push(text);
            if matches!(self.session, Slot::Stopped) {
                self.start_session();
            }
        }
        Ok(())
    }

    pub(super) async fn interrupt(&mut self) -> Result<(), Failure> {
        if !self.turn.running {
            return Ok(());
        }
        match &mut self.session {
            Slot::Running(session) => {
                self.turn.interrupting = true;
                if let Err(error) = session.interrupt().await {
                    self.turn.interrupting = false;
                    return Err(Failure::new(
                        FailureKind::Internal,
                        format!("Couldn't interrupt Claude: {}", describe(&error)),
                    ));
                }
            }
            Slot::Starting(_) => {
                // Nothing reached Claude yet; drop what was waiting for it.
                self.queued.clear();
                self.finish_turn(TurnOutcome::Interrupted);
            }
            Slot::Stopped => self.finish_turn(TurnOutcome::Interrupted),
        }
        Ok(())
    }

    pub(super) async fn answer(
        &mut self,
        request: &str,
        answer: PermissionAnswer,
    ) -> Result<(), Failure> {
        let unknown = || {
            Failure::new(
                FailureKind::UnknownPermissionRequest,
                format!(
                    "No permission request {request} is waiting; it was answered or withdrawn."
                ),
            )
        };
        let index = self
            .prompts
            .iter()
            .position(|waiting| waiting.prompt.request == request)
            .ok_or_else(unknown)?;
        let Slot::Running(session) = &mut self.session else {
            return Err(unknown());
        };
        let (decision, resolution) = match answer {
            PermissionAnswer::Allow => (PermissionDecision::allow(), Resolution::Allowed),
            PermissionAnswer::Deny { message } => (
                PermissionDecision::deny(message.unwrap_or_else(|| DEFAULT_REFUSAL.to_owned())),
                Resolution::Denied,
            ),
        };
        let waiting = self.prompts.remove(index);
        if let Err(error) = session.answer_permission(&waiting.id, decision).await {
            self.resolved(waiting.prompt.request, Resolution::Withdrawn);
            return Err(match error {
                SessionError::UnknownPermissionRequest(_) => unknown(),
                other => Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't pass the answer to Claude: {}", describe(&other)),
                ),
            });
        }
        self.resolved(waiting.prompt.request, resolution);
        Ok(())
    }

    pub(super) async fn set_approval_mode(&mut self, mode: ApprovalMode) -> Result<(), Failure> {
        if mode == self.task.approval_mode() {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![
            TaskEvent::ApprovalModeChanged {
                task,
                approval_mode: mode,
            }
            .into(),
        ])
        .await?;
        self.task = self.task.clone().with_approval_mode(mode);
        self.changed();
        // What the new mode doesn't ask about goes ahead now.
        let level = self.task.access().level();
        let allowed: Vec<String> = self
            .prompts
            .iter()
            .filter(|waiting| !mode.asks_before(approval::action(&waiting.prompt.tool, level)))
            .map(|waiting| waiting.prompt.request.clone())
            .collect();
        for request in allowed {
            if let Err(failure) = self.answer(&request, PermissionAnswer::Allow).await {
                tracing::warn!(%failure, "couldn't allow a waiting request after the mode changed");
            }
        }
        Ok(())
    }

    pub(super) async fn archive(&mut self) -> Result<(), Failure> {
        if self.archived {
            return Ok(());
        }
        self.stop_session().await;
        let task = self.task.id();
        self.record(vec![TaskEvent::Archived { task }.into()])
            .await?;
        self.archived = true;
        self.status = TaskStatus::Idle;
        self.changed();
        Ok(())
    }

    pub(super) async fn unarchive(&mut self) -> Result<(), Failure> {
        if !self.archived {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![TaskEvent::Unarchived { task }.into()])
            .await?;
        self.archived = false;
        self.changed();
        Ok(())
    }

    pub(super) fn unsubscribe(&mut self, connection: ConnectionId, subscription: RequestId) {
        self.subscribers
            .retain(|subscriber| !subscriber.is(connection, subscription));
    }
}
