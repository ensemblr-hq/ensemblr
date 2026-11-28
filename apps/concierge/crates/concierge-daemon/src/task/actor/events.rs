//! What the Task's `claude` says.

use std::mem;

use concierge_event::TaskActivity;
use concierge_protocol::{QuestionResolution, Resolution, TurnOutcome, Update};
use ensemblr_harness::{
    AssistantMessage, Background, ContentBlock, Delta, Event as ClaudeEvent, PartialMessage,
    PermissionRequest, QuestionRequest, ResultSubtype, StreamEvent, TurnResult, UserMessage,
};

use super::{Actor, Asking, Conversation};
use crate::task::record;

impl Actor {
    /// Folds a Harness event into the current Task and records its visible activity.
    /// The initial event settles readiness and acquires a lease when needed.
    pub(super) async fn on_event(&mut self, event: ClaudeEvent) {
        let task = self.task.id();
        match event {
            ClaudeEvent::Init(init) => {
                self.turn.started = true;
                self.subagents.turn_started();
                self.settle_status();
                self.ensure_lease();
                self.on_init(init.mcp_servers).await;
            }
            ClaudeEvent::Partial(partial) => self.on_partial(partial),
            ClaudeEvent::Assistant(message) => self.on_assistant(&message).await,
            ClaudeEvent::User(message) => self.on_user(message).await,
            ClaudeEvent::Background(Background::Started(started)) => {
                self.background_started(&started);
            }
            ClaudeEvent::Background(Background::Ended(ended)) => {
                self.background_ended(ended).await;
            }
            ClaudeEvent::CommandOutput(output) => {
                let activities = record::command_output(task, &output).into_iter().collect();
                self.record_activities(activities).await;
            }
            ClaudeEvent::Result(result) => self.on_turn_result(&result).await,
            ClaudeEvent::System(message) if message.is_compact_boundary() => {
                self.measure_compaction(&message);
            }
            ClaudeEvent::PermissionRequest(request) => self.on_permission(request).await,
            ClaudeEvent::Question(request) => self.on_question(request),
            ClaudeEvent::PermissionCancelled(id) => {
                if let Some(index) = self.prompts.iter().position(|waiting| waiting.id == id) {
                    let waiting = self.prompts.remove(index);
                    self.prompt_ended(waiting, Resolution::Withdrawn).await;
                } else if let Some(index) = self
                    .questions
                    .iter()
                    .position(|asking| asking.request.id == id)
                {
                    let asking = self.questions.remove(index);
                    self.question_resolved(asking.prompt.request, QuestionResolution::Withdrawn);
                }
            }
            ClaudeEvent::Failure(_)
            | ClaudeEvent::Retry(_)
            | ClaudeEvent::Compaction(_)
            | ClaudeEvent::Warning(_) => {}
            other => tracing::trace!(task = %task, event = ?other, "not recorded"),
        }
    }

    /// A complete assistant message, Claude's or a Subagent's. A
    /// Subagent's goes into history under the call that started it, and
    /// the files it writes are the Task's Outputs all the same; only
    /// Claude's own answer says how full the context window is and
    /// replaces what streamed in.
    async fn on_assistant(&mut self, message: &AssistantMessage) {
        let own = message.parent_tool_use_id.is_none();
        let wrote_text = message
            .message
            .content
            .iter()
            .any(|block| matches!(block, ContentBlock::Text { .. }));
        self.measure_answer(message);
        self.track_file_tools(message).await;
        self.subagents_called(message);
        let activities = record::assistant_activities(self.task.id(), message);
        self.record_activities(activities).await;
        if own && wrote_text {
            self.partial.clear();
        }
    }

    async fn on_user(&mut self, message: UserMessage) {
        let task = self.task.id();
        if message.is_replay() {
            // The send recorded the user's message already; its replay only
            // says Claude took it, with everything written before it.
            if message.parent_tool_use_id.is_none() {
                self.turn.replayed(&text_of(&message));
                self.turn.started = true;
                // Taken, so the next start resumes the session; unless
                // the Harness refused it, and may keep no session yet.
                if message.was_kept() {
                    self.conversation_reached(Conversation::Resumable);
                }
                self.settle_status();
            }
            return;
        }
        let activities = self.without_launches(&message, record::user_activities(task, &message));
        let mut activities = self.with_refusals(activities);
        activities.extend(self.file_tool_outputs(&message).await);
        let cache = self.shared.layout.media_cache(self.task.id());
        keep_read_pictures(&cache, &message).await;
        self.record_activities(activities).await;
        self.subagents_answered(&message).await;
    }

    /// `activities` with the results of the calls refused in answer to their
    /// permission request marked refused. Each refusal is forgotten once
    /// its call's result came.
    fn with_refusals(&mut self, activities: Vec<TaskActivity>) -> Vec<TaskActivity> {
        activities
            .into_iter()
            .map(|activity| match activity {
                TaskActivity::ToolFinished {
                    task,
                    call,
                    output,
                    failed,
                    refused,
                    subagent,
                } => {
                    let answered_no = self.refused.remove(&call);
                    TaskActivity::ToolFinished {
                        task,
                        refused: refused || (failed && answered_no),
                        call,
                        output,
                        failed,
                        subagent,
                    }
                }
                other => other,
            })
            .collect()
    }

    /// A turn's result. One that names a local slash command such as
    /// `/mcp` means Claude Code ran it itself: it took one message without
    /// replaying it, and no model answered, so the result says nothing
    /// about the context window.
    async fn on_turn_result(&mut self, result: &TurnResult) {
        if result.local_command.is_some() {
            if !self.turn.unread.is_empty() {
                self.turn.unread.remove(0);
            }
            if self.turn.unread.is_empty() {
                self.turn.resent = false;
            }
        } else {
            self.measure_result(result);
        }
        self.on_result(result).await;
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

    /// Notes the file tool calls in `message`, so their results can say
    /// which files they wrote.
    async fn track_file_tools(&mut self, message: &AssistantMessage) {
        let working_directory = self
            .working_directory
            .clone()
            .unwrap_or_else(|| self.shared.layout.home().to_owned());
        for block in &message.message.content {
            if let ContentBlock::ToolUse {
                id, name, input, ..
            } = block
            {
                self.outputs
                    .call_started(id, name, input, &working_directory)
                    .await;
            }
        }
    }

    /// The Outputs of the file tool calls whose results are in `message`.
    async fn file_tool_outputs(&mut self, message: &UserMessage) -> Vec<TaskActivity> {
        let task = self.task.id();
        let mut outputs = Vec::new();
        for block in &message.message.content {
            if let ContentBlock::ToolResult {
                tool_use_id,
                is_error,
                ..
            } = block
                && let Some(output) = self.outputs.call_finished(tool_use_id, *is_error).await
            {
                outputs.push(TaskActivity::OutputRecorded { task, output });
            }
        }
        outputs
    }

    /// A turn ended. The Task stays at work if messages wait for Claude to
    /// take them, except that an interrupted turn ends whatever it had
    /// queued too; what was sent after the interrupt goes to Claude once it
    /// ended. The files the turn made in the Scratch are recorded before
    /// clients hear it ended.
    pub(super) async fn on_result(&mut self, result: &TurnResult) {
        // Messages held while the user stops Subagents wait for them too.
        let held = if self.subagents.stop_by.is_some() {
            Vec::new()
        } else {
            mem::take(&mut self.turn.held)
        };
        self.settle_outputs().await;
        let interrupted = self.turn.interrupting;
        // An error subtype fails the turn even when `is_error` is false; one
        // `ensemblr-claude` doesn't know ends it as completed.
        let outcome = if interrupted {
            TurnOutcome::Interrupted
        } else if result.is_error || result.subtype.is_error() {
            TurnOutcome::Failed {
                message: describe_result(result, self.task.harness().agent()),
            }
        } else {
            TurnOutcome::Completed
        };
        self.turn.started = false;
        self.turn.interrupting = false;
        self.turn.stop_by = None;
        if interrupted && result.is_error {
            self.turn.all_read();
        }
        // Messages held for a `claude` on the Task's model wait behind this
        // turn, so an interrupt ends them with it.
        if interrupted {
            self.queued.clear();
        }
        // A request still waiting belongs to the turn that just ended,
        // unless a Subagent that still runs asked it.
        self.withdraw_turn_prompts().await;
        self.subagents.turn_ended(interrupted);
        self.finish_turn(outcome).await;
        self.deliver_held(held).await;
        self.settle_status();
        self.restart_if_stale().await;
    }

    pub(super) async fn on_permission(&mut self, request: PermissionRequest) {
        // A Connector new to this `claude` that is Off for the Task loaded
        // all the same; its calls are refused whatever the Approval mode
        // (ADR 0056).
        if let Some(name) = self.connectors.turned_off(&request.tool_name) {
            let message = format!(
                "The Connector \"{}\" is off for this Task, so its tools can't be used here.",
                name.title()
            );
            self.refuse_unasked(&request.id, request.tool_use_id, &message)
                .await;
            return;
        }
        self.decide_permission(request).await;
    }

    /// Claude asks the user Questions. Unlike a tool call they wait for the
    /// user whatever the Approval mode: only the user can answer them
    /// (ADR 0038).
    pub(super) fn on_question(&mut self, request: QuestionRequest) {
        let watched = self.has_subscribers();
        let prompt = record::questions::prompt(&request);
        self.questions.push(Asking {
            request,
            prompt: prompt.clone(),
        });
        self.broadcast(&Update::QuestionAsked {
            prompt: prompt.clone(),
        });
        self.settle_status();
        if !watched {
            self.notify_question(&prompt);
        }
    }
}

/// The text of a user message, its text blocks one per line.
fn text_of(message: &UserMessage) -> String {
    let texts: Vec<&str> = message
        .message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.join("\n")
}

/// Why `agent`'s turn failed, as its result says.
fn describe_result(result: &TurnResult, agent: &str) -> String {
    if !result.errors.is_empty() {
        return record::sanitize(&result.errors.join("; "));
    }
    match (result.result.as_deref(), &result.subtype) {
        (Some(text), _) if !text.trim().is_empty() => record::sanitize(text),
        (_, ResultSubtype::ErrorMaxTurns) => format!("{agent} took as many steps as it may."),
        (_, ResultSubtype::ErrorMaxBudgetUsd) => format!("{agent} reached its spending limit."),
        _ => format!("{agent} stopped with an error. Send a message to try again."),
    }
}

/// Keeps the pictures the calls whose results are in `message` returned,
/// such as a `Read` of a photo, in the picture cache `cache`, so the
/// timeline shows what Claude saw.
async fn keep_read_pictures(cache: &std::path::Path, message: &UserMessage) {
    for block in &message.message.content {
        if let ContentBlock::ToolResult {
            tool_use_id,
            content,
            is_error: false,
            ..
        } = block
        {
            crate::media::reads::keep(cache, tool_use_id, content).await;
        }
    }
}
