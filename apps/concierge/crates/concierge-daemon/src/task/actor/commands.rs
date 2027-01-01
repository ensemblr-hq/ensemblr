//! What clients ask a Task to do.

use std::path::PathBuf;

use concierge_core::{AccessLevel, ApprovalMode, Grants};
use concierge_protocol::{
    Failure, FailureKind, PermissionAnswer, QuestionAnswer, QuestionResolution, Resolution,
    TurnOutcome,
};
use ensemblr_harness::{PermissionDecision, Reply, SessionError};
use tokio::time::{Instant, timeout};

mod access;
mod ensemblr;
mod lifecycle;

use super::approving::By;
use super::ending::WIND_DOWN;
use super::{Actor, Slot, Turn, describe};
use crate::task::record;

/// What `agent` is told when a client refuses a tool without saying why.
fn default_refusal(agent: &str) -> String {
    format!("The user refused to let {agent} use this tool.")
}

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
pub(super) fn describe_first(text: &str, attachments: &[PathBuf]) -> String {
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
    /// Writes a message to the running `claude`, or keeps it for the next
    /// one to start. A `claude` on the wrong model, with other settings for
    /// agents than the user has now, or without a change that widened what the
    /// Task can do, would merge it into its next turn; it waits for the one that
    /// starts once the running turn ends.
    pub(super) async fn deliver(&mut self, text: String) {
        self.note_agent_settings();
        if matches!(self.session, Slot::Running(_)) && !self.stale.holds_messages() {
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

    /// Stops what the Task is doing, and keeps the Stop in force until the
    /// next message (ADR 0247). Answers `Ok`, also when there is nothing to
    /// stop.
    ///
    /// A live Bridge attachment is dropped before interrupting the Harness; its release is asynchronous.
    /// A Stop doesn't start the next turn with a message from Ensemblr
    /// (ADR 0124). A turn still being prepared never starts, and its
    /// messages aren't sent. Stopping a Task that only waits for another
    /// Machine's turn drops what it holds (ADR 0077). A consent question or
    /// a Computer use session ends now, not when Claude's turn finally does.
    /// What the turn waits on the user for is refused once Claude takes the
    /// interrupt. Subagents go on after Claude's turn ends, so they are
    /// stopped one by one, whether a turn runs or not, is being prepared or
    /// waits for another Machine's, and only after the turn's own interrupt,
    /// which a slow answer about one of them mustn't delay. The agents the
    /// Task's agent started on any Harness are processes of their own, so
    /// they go first, in the background.
    ///
    /// A `claude` that takes the interrupt and doesn't end its turn by the
    /// deadline is stopped: Claude Code takes an interrupt even when it runs
    /// no turn, as after a local slash command, and then no result follows.
    /// While the Harness is still starting nothing has reached it, so what
    /// waited for it is dropped.
    pub(super) async fn interrupt(&mut self) -> Result<(), Failure> {
        if (self.is_working() || self.preparing.is_some()) && self.ensemblr.is_some() {
            self.stale.ensemblr = true;
            drop(self.ensemblr.take());
        }
        self.drop_held_bridge().await;
        if self.preparing.is_some() {
            self.stop_hold.arm(false);
            self.cancel_preparing(Failure::new(
                FailureKind::Internal,
                "The message wasn't sent: the turn was stopped before it started.",
            ))
            .await;
        }
        if !self.has_turn() && !self.held_remote.is_empty() {
            self.drop_held().await;
        }
        if !self.is_working() {
            return Ok(());
        }
        self.shared.computer_use.interrupted(self.task.id());
        self.agents.forget_hand_over();
        self.stop_agents().await;
        if !self.has_turn() {
            self.stop_hold.arm(false);
            self.stop_subagents().await;
            return Ok(());
        }
        match &mut self.session {
            Slot::Running(session) => {
                self.stop_hold.arm(true);
                self.turn.interrupting = true;
                match timeout(WIND_DOWN, session.interrupt()).await {
                    Ok(Ok(())) => {
                        let deadline = Instant::now() + WIND_DOWN;
                        self.turn.stop_by.get_or_insert(deadline);
                        self.refuse_waiting().await;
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
                self.queued.clear();
                self.turn = Turn::default();
                self.finish_turn(TurnOutcome::Interrupted).await;
                self.settle_status();
            }
        }
        self.stop_subagents().await;
        Ok(())
    }

    /// Answers the prompt `request` with `answer`. Allowing a delete for the
    /// rest of the Task lets the same delete waiting in another prompt go
    /// ahead too.
    ///
    /// # Errors
    ///
    /// Fails for a request that doesn't wait, an answer it doesn't offer, a
    /// `claude` that can't be told, or while another Task's Computer use
    /// session runs, whose pointer could answer this Task's prompt in the app
    /// (ADR 0022).
    pub(super) async fn answer(
        &mut self,
        request: &str,
        answer: PermissionAnswer,
    ) -> Result<(), Failure> {
        self.shared
            .computer_use
            .refuse_permission_answer(self.task.id())?;
        self.refuse_unanswered().await;
        let (decision, resolution) = match answer {
            PermissionAnswer::Allow => (PermissionDecision::allow(), Resolution::Allowed),
            PermissionAnswer::AllowForTask => {
                self.offers_allow_for_task(request)?;
                (PermissionDecision::allow(), Resolution::AllowedForTask)
            }
            PermissionAnswer::Deny { message } => (
                PermissionDecision::deny(
                    message.unwrap_or_else(|| default_refusal(self.asker_of(request))),
                ),
                Resolution::Denied,
            ),
        };
        self.conclude(request, decision, resolution, By::User)
            .await?;
        if resolution == Resolution::AllowedForTask {
            self.decide_waiting_again().await;
        }
        Ok(())
    }

    /// What the agent that asks with the prompt `request` is called: the
    /// Task's own, unless an agent it started on another Harness asks.
    fn asker_of(&self, request: &str) -> &'static str {
        let agent = self
            .prompts
            .iter()
            .find(|waiting| waiting.prompt.request == request)
            .and_then(|waiting| waiting.agent.as_deref());
        self.caller(agent).harness.agent()
    }

    /// Fails unless the prompt `request` waits and offers "Allow for the
    /// rest of this Task", which only the Approval mode Auto does.
    /// A request that isn't waiting passes: it fails as unknown once it is
    /// concluded.
    fn offers_allow_for_task(&self, request: &str) -> Result<(), Failure> {
        let waiting = self
            .prompts
            .iter()
            .find(|waiting| waiting.prompt.request == request);
        let auto = self.task.approval_mode() == ApprovalMode::Auto;
        match waiting {
            Some(waiting) if !auto || waiting.prompt.allow_for_task.is_none() => Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "Permission request {request} doesn't offer to allow it for the rest of \
                     the Task; only a permanent delete in Auto does."
                ),
            )),
            _ => Ok(()),
        }
    }

    /// Answers, or with a declining `answer` declines, the Questions
    /// `request` of Claude's. History keeps what the user answered once
    /// Claude has it, and a declined call counts as refused, like a tool
    /// the user said no to.
    ///
    /// # Errors
    ///
    /// Fails for Questions that don't wait, an answer that doesn't fit them,
    /// a prompt Computer use keeps to itself, or a `claude` that can't be
    /// told.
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
        let (index, asking) = self
            .questions
            .iter()
            .enumerate()
            .find(|(_, asking)| asking.prompt.request == request)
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
        let (id, agent) = (asking.request.id.clone(), asking.agent.clone());
        let asks = self.caller(agent.as_deref()).harness.agent();
        let Some(session) = self.session_of(agent.as_deref()) else {
            return Err(unknown());
        };
        let answered = session.answer_permission(&id, decision).await;
        let asking = self.questions.remove(index);
        if let Err(error) = answered {
            self.question_resolved(asking.prompt.request, QuestionResolution::Withdrawn);
            return Err(match error {
                SessionError::UnknownPermissionRequest(_) => unknown(),
                other => Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't pass the answer to {asks}. ({})", describe(&other)),
                ),
            });
        }
        if matches!(resolution, QuestionResolution::Declined) {
            self.refused.extend(asking.request.tool_use_id.clone());
        }
        self.question_resolved(asking.prompt.request, resolution);
        self.record_activities(vec![activity]).await;
        Ok(())
    }
}
