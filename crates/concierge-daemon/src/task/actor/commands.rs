//! What clients ask a Task to do.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use concierge_claude::{PermissionDecision, Reply, Session, SessionError};
use concierge_core::{
    AccessLevel, AccessLevelChange, ApprovalMode, ConnectorChange, Grant, Grants, Task,
};
use concierge_protocol::{
    Failure, FailureKind, PermissionAnswer, QuestionAnswer, QuestionResolution, Resolution,
    TaskStatus, TurnOutcome, Update,
};
use concierge_store::{Author, Event, TaskActivity, TaskEvent};
use tokio::time::{Instant, timeout};

use super::filing::Titling;
use super::session::WIND_DOWN;
use super::{Actor, Slot, Turn, describe};
use crate::connectors;
use crate::files;
use crate::grants;
use crate::registry::internal;
use crate::task::{approval, attachments as task_attachments, record};

/// What Claude is told when a client refuses a tool without saying why.
const DEFAULT_REFUSAL: &str = "The user refused to let Claude use this tool.";

/// What the Task's history says when lowering its Access level switched
/// `grants` off.
fn switched_off_notice(grants: Grants, level: AccessLevel) -> String {
    let names: Vec<String> = grants.iter().map(|grant| grant.to_string()).collect();
    format!(
        "{} switched off: {level} doesn't permit {}.",
        names.join(" and "),
        if names.len() == 1 { "it" } else { "them" },
    )
}

/// What the Task's first message is about, for its title: the text, or
/// the names of its Attachments when it has none.
fn describe_first(text: &str, attachments: &[PathBuf]) -> String {
    if !text.is_empty() {
        return text.to_owned();
    }
    attachments
        .iter()
        .filter_map(|attachment| attachment.file_name()?.to_str())
        .collect::<Vec<_>>()
        .join(", ")
}

impl Actor {
    /// Sends the user's message with `attachments`, the copies in the
    /// Scratch. A message that isn't sent removes them.
    pub(super) async fn send(
        &mut self,
        text: String,
        attachments: Vec<PathBuf>,
    ) -> Result<(), Failure> {
        let sent = self.send_message(text, &attachments).await;
        if sent.is_err() {
            task_attachments::remove(&attachments).await;
        }
        sent
    }

    async fn send_message(&mut self, text: String, attachments: &[PathBuf]) -> Result<(), Failure> {
        if self.archived {
            return Err(Failure::new(
                FailureKind::Archived,
                "This Task is archived. Unarchive it to send it a message.",
            ));
        }
        let text = text.trim().to_owned();
        if text.is_empty() && attachments.is_empty() {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "A message can't be empty.",
            ));
        }
        // Held until the status below says the Task works, so a restart
        // that waits for idle Tasks can't stop in between (ADR 0025).
        let shared = Arc::clone(&self.shared);
        let _admitted = shared.admit()?;
        // A `claude` that ended and nothing noticed yet fails the turn it
        // was on now, before this message starts the next one. What it
        // said before it ended reaches history first.
        if let Slot::Running(session) = &mut self.session
            && session.has_exited()
        {
            self.drain_exited().await;
        }
        // What this `claude` starts with changed since it started, or it
        // may be on another model than the Task's; the next one starts
        // right. For the former, a turn still running keeps the one it has.
        if self.stale.any() && !self.is_working() {
            self.stop_session().await;
        }
        let task = self.task.id();
        let mentions = files::mentioned(&self.shared, task, &text).await;
        let mut events: Vec<Event> = vec![
            TaskActivity::Message {
                task,
                author: Author::User,
                text: text.clone(),
                attachments: attachments.to_vec(),
                mentions,
                subagent: None,
            }
            .into(),
        ];
        // The first line titles the Task until Claude Code's own title for
        // it arrives (ADR 0028).
        let wants_title = self.title.is_none() && matches!(self.titling, Titling::Settled);
        let description = wants_title
            .then(|| describe_first(&text, attachments))
            .filter(|description| !description.is_empty());
        if let Some(title) = description.as_deref().and_then(record::title_from) {
            events.push(TaskEvent::Renamed { task, title }.into());
        }
        self.record(events).await?;
        if let Some(description) = description {
            self.titling = Titling::Wanted(description);
        }

        self.outputs.begin().await;
        let text = task_attachments::message_for_claude(&text, attachments);
        // Written now, it would end with the interrupted turn, or with the
        // `claude` stopped for not ending it or for Subagents that don't
        // stop.
        if self.turn.stop_by.is_some() || self.subagents.stop_by.is_some() {
            self.turn.held.push(text);
            self.settle_status();
            return Ok(());
        }
        self.deliver(text).await;
        self.settle_status();
        if matches!(self.session, Slot::Stopped) {
            self.start_session().await;
        }
        Ok(())
    }

    /// Writes a message to the running `claude`, or keeps it for the next
    /// one to start.
    pub(super) async fn deliver(&mut self, text: String) {
        // A `claude` on the wrong model would merge it into its next turn;
        // it waits for the one that starts once the running turn ends.
        if matches!(self.session, Slot::Running(_)) && !self.stale.model {
            self.write_message(&text).await;
        } else {
            self.queued.push(text);
        }
    }

    /// Delivers the messages held while a turn was interrupted, now that
    /// it ended or its `claude` was stopped, and starts one for them if
    /// none runs.
    pub(super) async fn deliver_held(&mut self, held: Vec<String>) {
        if held.is_empty() {
            return;
        }
        for text in held {
            self.deliver(text).await;
        }
        self.settle_status();
        if matches!(self.session, Slot::Stopped) {
            self.start_session().await;
        }
    }

    pub(super) async fn interrupt(&mut self) -> Result<(), Failure> {
        if !self.is_working() {
            return Ok(());
        }
        // A consent question or a session ends now, not when Claude's turn
        // finally does.
        self.shared.computer_use.interrupted(self.task.id());
        // Subagents go on after Claude's turn ends, so they are stopped
        // one by one, whether a turn runs or not.
        self.stop_subagents().await;
        if !self.has_turn() {
            return Ok(());
        }
        match &mut self.session {
            Slot::Running(session) => {
                self.turn.interrupting = true;
                match timeout(WIND_DOWN, session.interrupt()).await {
                    // Claude took it; if the turn hasn't ended by the
                    // deadline, `claude` is stopped. Claude Code takes an
                    // interrupt even when it runs no turn, as after a local
                    // slash command, and then no result follows.
                    Ok(Ok(())) => {
                        let deadline = Instant::now() + WIND_DOWN;
                        self.turn.stop_by.get_or_insert(deadline);
                    }
                    Ok(Err(error)) => {
                        tracing::info!(task = %self.task.id(), error = %describe(&error), "couldn't interrupt claude");
                        self.force_stop().await;
                    }
                    Err(_) => {
                        tracing::info!(task = %self.task.id(), "claude didn't acknowledge the interrupt in time");
                        self.force_stop().await;
                    }
                }
            }
            Slot::Starting(_) | Slot::Stopped => {
                // Nothing reached Claude yet; drop what was waiting for it.
                self.queued.clear();
                self.turn = Turn::default();
                self.finish_turn(TurnOutcome::Interrupted).await;
                self.settle_status();
            }
        }
        Ok(())
    }

    pub(super) async fn answer(
        &mut self,
        request: &str,
        answer: PermissionAnswer,
    ) -> Result<(), Failure> {
        // While another Task's Computer use session runs, Claude's pointer
        // could answer this Task's prompt in the app (ADR 0022).
        self.shared
            .computer_use
            .refuse_permission_answer(self.task.id())?;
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
        if resolution == Resolution::Denied {
            self.refused.extend(waiting.call);
        }
        self.resolved(waiting.prompt.request, resolution);
        Ok(())
    }

    /// Answers, or declines, Claude's Questions. History keeps what the
    /// user answered once Claude has it.
    pub(super) async fn answer_question(
        &mut self,
        request: &str,
        answer: QuestionAnswer,
    ) -> Result<(), Failure> {
        self.shared
            .computer_use
            .refuse_permission_answer(self.task.id())?;
        let unknown = || {
            Failure::new(
                FailureKind::UnknownQuestion,
                format!("No questions {request} are waiting; they were answered or withdrawn."),
            )
        };
        let asking = self
            .questions
            .iter()
            .find(|asking| asking.prompt.request == request)
            .ok_or_else(unknown)?;
        let (decision, activity, resolution) = match answer {
            QuestionAnswer::Answered { replies } => {
                let replies: Vec<Reply> =
                    replies.into_iter().map(record::questions::reply).collect();
                let answers = asking.request.answer(&replies).map_err(|error| {
                    Failure::new(FailureKind::InvalidRequest, error.to_string())
                })?;
                let activity = record::questions::answered(
                    self.task.id(),
                    &asking.request,
                    answers.answers,
                    &replies,
                );
                (answers.decision, activity, QuestionResolution::Answered)
            }
            QuestionAnswer::Declined => (
                asking.request.decline(),
                record::questions::declined(self.task.id(), &asking.request),
                QuestionResolution::Declined,
            ),
        };
        let Slot::Running(session) = &mut self.session else {
            return Err(unknown());
        };
        let Some(index) = self
            .questions
            .iter()
            .position(|asking| asking.prompt.request == request)
        else {
            return Err(unknown());
        };
        let asking = self.questions.remove(index);
        if let Err(error) = session
            .answer_permission(&asking.request.id, decision)
            .await
        {
            self.question_resolved(asking.prompt.request, QuestionResolution::Withdrawn);
            return Err(match error {
                SessionError::UnknownPermissionRequest(_) => unknown(),
                other => Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't pass the answer to Claude: {}", describe(&other)),
                ),
            });
        }
        // Declined, the call is refused like a tool the user said no to.
        if matches!(resolution, QuestionResolution::Declined) {
            self.refused.extend(asking.request.tool_use_id.clone());
        }
        self.question_resolved(asking.prompt.request, resolution);
        self.record_activities(vec![activity]).await;
        Ok(())
    }

    /// The kill switch stopped the Task's Computer use: the history says
    /// so, and the turn stops.
    pub(super) async fn computer_use_stopped(&mut self, notice: String) -> Result<(), Failure> {
        self.notice(notice).await;
        self.interrupt().await
    }

    /// Switches the Task to `level`. A running `claude` stops, and the next
    /// message starts it again inside the new level, resuming the session.
    pub(super) async fn set_access_level(&mut self, level: AccessLevel) -> Result<(), Failure> {
        if level > self.task.access().level() {
            self.shared.computer_use.refuse_widening()?;
        }
        let AccessLevelChange::Restart(restart) = self.task.change_access_level(level) else {
            return Ok(());
        };
        self.shared.require_sandbox(level)?;
        // The old `claude` winds down at the old level, so what it says
        // until it ends is recorded before the change.
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        let switched_off = restart.switched_off();
        let task = restart.into_task();
        self.record_access(&task).await?;
        self.task = task;
        self.changed();
        if !switched_off.is_empty() {
            self.notice(switched_off_notice(switched_off, level)).await;
        }
        Ok(())
    }

    /// Switches `grant` on or off for the Task. Like an Access level change
    /// it stops a running `claude`, which gets its flags and MCP servers
    /// when it starts, and the next message starts it again with the new
    /// Grants.
    pub(super) async fn set_grant(&mut self, grant: Grant, enabled: bool) -> Result<(), Failure> {
        if self.task.access().grants().contains(grant) == enabled {
            return Ok(());
        }
        if enabled {
            self.shared.computer_use.refuse_widening()?;
        }
        let task = if enabled {
            self.task.with_grant(grant).map_err(grants::refused)?
        } else {
            self.task.without_grant(grant)
        };
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        self.record_access(&task).await?;
        self.task = task;
        self.changed();
        Ok(())
    }

    /// Changes what the Task says about Connectors. Like a Grant change it
    /// stops a running `claude`, which gets its MCP servers when it starts,
    /// and the next message starts it again with the new Connectors.
    pub(super) async fn set_connectors(
        &mut self,
        replace: bool,
        changes: &[ConnectorChange],
    ) -> Result<(), Failure> {
        let task = self.task.id();
        let current = self
            .shared
            .store
            .read(move |reader| reader.task_connectors(task))
            .await
            .map_err(|error| internal(&error))?
            .unwrap_or_default();
        let choices = connectors::changed(current.clone(), replace, changes);
        if choices == current {
            return Ok(());
        }
        if !matches!(self.session, Slot::Stopped) {
            self.stop_session().await;
        }
        self.record(vec![TaskEvent::ConnectorsChanged { task, choices }.into()])
            .await?;
        self.changed();
        self.shared.publish_connectors();
        Ok(())
    }

    /// Records the Access level and Grants of `task` as they now are.
    async fn record_access(&mut self, task: &Task) -> Result<(), Failure> {
        self.record(vec![
            TaskEvent::AccessChanged {
                task: task.id(),
                access: task.access(),
            }
            .into(),
        ])
        .await
    }

    pub(super) async fn set_approval_mode(&mut self, mode: ApprovalMode) -> Result<(), Failure> {
        if mode == self.task.approval_mode() {
            return Ok(());
        }
        if mode == ApprovalMode::Auto {
            self.shared.computer_use.refuse_widening()?;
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
        // Its system prompt names the mode (ADR 0036).
        self.mark_stale();
        self.changed();
        // What the new mode doesn't ask about goes ahead now.
        let level = self.task.access().level();
        let allowed: Vec<String> = self
            .prompts
            .iter()
            .filter(|waiting| {
                !waiting.ask_first && !mode.asks_before(approval::action(waiting.kind, level))
            })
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
        if self.mark_archived(true).await? {
            // What Claude says while it stops lands after the archive.
            self.stop_session().await;
            self.set_status(TaskStatus::Idle);
        }
        Ok(())
    }

    pub(super) async fn unarchive(&mut self) -> Result<(), Failure> {
        self.mark_archived(false).await.map(drop)
    }

    /// Deletes the Task: its `claude` stops, winding down a turn in
    /// progress, and then the deletion is recorded, so nothing Claude says
    /// lands after it. Its subscribers and the Task list hear it's gone;
    /// the actor ends once this returns `Ok`.
    pub(super) async fn delete(&mut self) -> Result<(), Failure> {
        self.stop_session().await;
        // A Run whose Task goes before its first turn ended is over: it
        // stays in history, interrupted, without its conversation.
        self.end_run(&TurnOutcome::Interrupted).await;
        let task = self.task.id();
        self.shared
            .store
            .append(vec![TaskEvent::Deleted { task }.into()])
            .await
            .map_err(|error| {
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't save to the history store: {}", describe(&error)),
                )
            })?;
        self.deleted.store(true, Ordering::Release);
        self.broadcast(&Update::TaskDeleted { task });
        self.subscribers.clear();
        self.shared.publish_deleted(task);
        tracing::info!(task = %task, "deleted a task");
        Ok(())
    }

    /// Records that the Task is `archived` now. Returns whether that's a
    /// change.
    async fn mark_archived(&mut self, archived: bool) -> Result<bool, Failure> {
        if self.archived == archived {
            return Ok(false);
        }
        let task = self.task.id();
        let event = if archived {
            TaskEvent::Archived { task }
        } else {
            TaskEvent::Unarchived { task }
        };
        self.record(vec![event.into()]).await?;
        self.archived = archived;
        self.changed();
        Ok(true)
    }
}
