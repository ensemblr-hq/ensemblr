//! What the Task's `claude` says.

use std::mem;

use concierge_core::{FailureCause, TurnFailure};
use concierge_event::TaskActivity;
use concierge_protocol::{QuestionPrompt, QuestionResolution, Resolution, TurnOutcome, Update};
use ensemblr_harness::{
    AssistantMessage, Background, ContentBlock, Delta, Event as ClaudeEvent, PartialMessage,
    PermissionRequest, PermissionRequestId, QuestionRequest, ResultSubtype, StreamEvent,
    TurnResult, UserMessage, plain_text,
};
use tokio::time::Instant;

use super::agents::ONE_LEVEL;
use super::{Actor, Asking, Conversation};
use crate::task::record;

impl Actor {
    /// Folds a Harness event into the current Task and records its visible activity.
    /// The initial event settles readiness and acquires a lease when needed.
    pub(super) async fn on_event(&mut self, event: ClaudeEvent) {
        if self.held_by_stop(&event).await {
            return;
        }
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
            ClaudeEvent::PermissionRequest(request) => self.on_permission(request, None).await,
            ClaudeEvent::ToolGate(request) => self.on_tool_gate(request).await,
            ClaudeEvent::Question(request) => self.on_question(request, None),
            ClaudeEvent::PermissionCancelled(id) => self.permission_cancelled(&id, None).await,
            ClaudeEvent::Failure(failure) => self.turn.heard.failure(failure),
            ClaudeEvent::Retry(_) | ClaudeEvent::Compaction(_) | ClaudeEvent::Warning(_) => {}
            other => tracing::trace!(task = %task, event = ?other, "not recorded"),
        }
    }

    /// The Harness of `agent`, one the Task's agent started, or the Task's
    /// own when that is `None`, no longer waits for an answer to its request
    /// or Questions `id`.
    pub(super) async fn permission_cancelled(
        &mut self,
        id: &PermissionRequestId,
        agent: Option<&str>,
    ) {
        let asked = self.prompt_id(id, agent);
        if let Some(index) = self
            .prompts
            .iter()
            .position(|waiting| waiting.prompt.request == asked)
        {
            let waiting = self.prompts.remove(index);
            self.prompt_ended(waiting, Resolution::Withdrawn).await;
        } else if let Some(index) = self
            .questions
            .iter()
            .position(|asking| asking.prompt.request == asked)
        {
            let asking = self.questions.remove(index);
            self.question_resolved(asking.prompt.request, QuestionResolution::Withdrawn);
        }
    }

    /// Records `message`, a complete one, Claude's or a Subagent's. A
    /// Subagent's goes into history under the call that started it, and
    /// the files it writes are the Task's Outputs all the same; only
    /// Claude's own answer says how full the context window is and
    /// replaces what streamed in. One that says what went wrong in an answer's
    /// place waits for the turn's result, whose failure says the same.
    async fn on_assistant(&mut self, message: &AssistantMessage) {
        self.ensemblr_calls(message);
        let own = message.parent_tool_use_id.is_none();
        let wrote_text = message
            .message
            .content
            .iter()
            .any(|block| matches!(block, ContentBlock::Text { .. }));
        self.measure_answer(message);
        self.track_file_tools(message).await;
        self.subagents_called(message);
        self.agents_called(message);
        let activities = record::assistant_activities(self.task.id(), message);
        if own && message.error.is_some() {
            self.turn.heard.instead_of_answer(activities);
        } else {
            self.record_activities(activities).await;
        }
        if own && wrote_text {
            self.answers.end();
        }
    }

    /// Takes in `message`: a replay of one the user sent, or the results of
    /// Claude's tool calls, which use up their allowances and say whether a
    /// call to Ensemblr failed.
    ///
    /// A replay records nothing, since the send recorded the message already.
    /// It only says Claude took it, with everything written before it, so the
    /// next start resumes the session, unless the Harness refused it and may
    /// keep none yet.
    async fn on_user(&mut self, message: UserMessage) {
        self.ensemblr_results(&message);
        let task = self.task.id();
        if message.is_replay() {
            if message.parent_tool_use_id.is_none() {
                self.turn.replayed(&text_of(&message));
                self.turn.started = true;
                if message.was_kept() {
                    self.conversation_reached(Conversation::Resumable);
                }
                self.settle_status();
            }
            return;
        }
        for block in &message.message.content {
            if let ContentBlock::ToolResult { tool_use_id, .. } = block {
                self.allowances.remove(tool_use_id);
            }
        }
        let launches = self.agent_launches(&message);
        let activities = self
            .without_launches(&message, record::user_activities(task, &message))
            .into_iter()
            .filter(|activity| {
                !matches!(activity, TaskActivity::ToolFinished { call, .. }
                    if launches.contains(call))
            })
            .collect();
        let mut activities = self.with_refusals(activities);
        activities.extend(self.file_tool_outputs(&message).await);
        let cache = self.shared.layout.media_cache(self.task.id());
        keep_read_pictures(&cache, &message).await;
        self.record_activities(activities).await;
        self.subagents_answered(&message).await;
        self.tell_ensemblr_restart().await;
    }

    /// `activities` with the results of the calls refused in answer to their
    /// permission request marked refused, and with why the agents that couldn't
    /// start failed. Both are forgotten once their call's result came.
    pub(super) fn with_refusals(&mut self, activities: Vec<TaskActivity>) -> Vec<TaskActivity> {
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
                    cause,
                } => {
                    let answered_no = self.refused.remove(&call);
                    let unstarted = self.agents.why_unstarted(&call).filter(|_| failed);
                    TaskActivity::ToolFinished {
                        task,
                        refused: refused || (failed && answered_no),
                        call,
                        output,
                        failed,
                        subagent,
                        cause: cause.or(unstarted),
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

    /// Streams the text `partial` adds to Claude's own answer to subscribers,
    /// saying first when it starts another answer. A Subagent's is left out.
    pub(super) fn on_partial(&mut self, partial: PartialMessage) {
        if partial.parent_tool_use_id.is_some() {
            return;
        }
        let delta = match partial.event {
            StreamEvent::MessageStart { .. } => {
                self.answers.end();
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
            if let Some(answer) = self.answers.write(&delta) {
                self.broadcast(&Update::AnswerStarted { answer });
            }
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

    /// Settles the turn from its Harness `result` and publishes its outcome.
    /// An error subtype fails the turn even when `is_error` is false.
    /// An interrupt drops what was written before it, however the turn ends,
    /// so none of it is sent again. Messages held for the next turn
    /// go out after the Result and Scratch files are recorded, once Subagents
    /// the user stopped have ended. Prompts from running Subagents stay open.
    pub(super) async fn on_result(&mut self, result: &TurnResult) {
        let held = if self.subagents.stop_by.is_some() {
            Vec::new()
        } else {
            mem::take(&mut self.turn.held)
        };
        self.settle_outputs().await;
        let interrupted = self.turn.interrupting;
        let failed = (!interrupted && (result.is_error || result.subtype.is_error())).then(|| {
            let message = describe_result(result, self.task.harness().agent());
            let otherwise = FailureCause::said(TurnFailure::Other, &message);
            self.turn.heard.settle(message, otherwise)
        });
        let instead = self.turn.heard.recovered();
        self.turn.started = false;
        self.turn.interrupting = false;
        self.turn.stop_by = None;
        if interrupted {
            self.turn.all_read();
            self.queued.clear();
        }
        self.withdraw_turn_prompts().await;
        self.end_turn_allowances();
        self.subagents.turn_ended(interrupted);
        let did_fail = failed.is_some();
        if let Some(failed) = failed {
            self.fail_turn(failed).await;
        } else {
            self.record_activities(instead).await;
            self.finish_turn(if interrupted {
                TurnOutcome::Interrupted
            } else {
                TurnOutcome::Completed
            })
            .await;
        }
        self.turn.failed_result_at = did_fail.then(Instant::now);
        self.deliver_held(held).await;
        self.agents.turn_over(&self.subagents);
        self.note_hand_over();
        self.hand_over().await;
        self.settle_status();
        self.restart_if_stale().await;
    }

    /// Decides about `request`, from the hook when `held_until` says until
    /// when it may be held, or else the Harness's own permission request. A
    /// call to a Connector that is Off is refused either way: one new to this
    /// `claude` loaded all the same, so its calls are refused whatever the
    /// Approval mode (ADR 0056). A Subagent of the Harness's own starts and
    /// steers no agents (ADR 0326).
    pub(super) async fn on_permission(
        &mut self,
        request: PermissionRequest,
        held_until: Option<Instant>,
    ) {
        let asks = request.agent_id.as_deref();
        if self.steers_agents(asks, &request.tool_name) && self.asked_by_subagent(&request) {
            self.refuse_unasked(&request, ONE_LEVEL).await;
            return;
        }
        if let Some(name) = self
            .caller(request.agent_id.as_deref())
            .connectors
            .turned_off(&request.tool_name)
        {
            let message = format!(
                "The Connector \"{}\" is off for this Task, so its tools can't be used here.",
                name.title()
            );
            self.refuse_unasked(&request, &message).await;
            return;
        }
        self.decide_permission(request, held_until).await;
    }

    /// Claude asks the user Questions, or `agent` does, one it started on any
    /// Harness. Unlike a tool call they wait for the user whatever the
    /// Approval mode: only the user can answer them (ADR 0038).
    pub(super) fn on_question(&mut self, request: QuestionRequest, agent: Option<&str>) {
        let watched = self.has_subscribers();
        let prompt = QuestionPrompt {
            request: self.prompt_id(&request.id, agent),
            agent: self.prompt_agent(agent, self.maker_of(request.tool_use_id.as_deref())),
            ..record::questions::prompt(&request)
        };
        self.questions.push(Asking {
            request,
            prompt: prompt.clone(),
            agent: agent.map(str::to_owned),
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
    text_in(&message.message.content)
}

/// The text blocks of `content`, one per line.
pub(super) fn text_in(content: &[ContentBlock]) -> String {
    let texts: Vec<&str> = content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.join("\n")
}

/// Why `agent`'s turn failed, as its result says.
pub(super) fn describe_result(result: &TurnResult, agent: &str) -> String {
    if !result.errors.is_empty() {
        return plain_text(&result.errors.join("; "));
    }
    match (result.result.as_deref(), &result.subtype) {
        (Some(text), _) if !text.trim().is_empty() => plain_text(text),
        (_, ResultSubtype::ErrorMaxTurns) => format!("{agent} took as many steps as it may."),
        (_, ResultSubtype::ErrorMaxBudgetUsd) => format!("{agent} reached its spending limit."),
        _ => format!("{agent} stopped with an error. Send a message to try again."),
    }
}

/// Keeps the pictures the calls whose results are in `message` returned,
/// such as a `Read` of a photo, in the picture cache `cache`, so the
/// timeline shows what Claude saw.
pub(super) async fn keep_read_pictures(cache: &std::path::Path, message: &UserMessage) {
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
