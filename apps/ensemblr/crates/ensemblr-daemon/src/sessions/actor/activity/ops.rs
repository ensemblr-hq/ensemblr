//! User activity requests, serialized with the actor's Harness events.

use ensemblr_core::HarnessId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_harness::{
    BackgroundOutput, GoalCapability, GoalChange, GoalStatus, Session, SessionError,
};
use ensemblr_protocol::{Failure, StopProblem};

use super::{Actor, PendingClear, Reply};
use crate::sessions::{modes, normalize};

/// Actor commands issued by the user's activity controls.
#[derive(Debug)]
pub(crate) enum ActivityCommand {
    Stop {
        task: String,
        done: Reply<()>,
    },
    Output {
        task: String,
        done: Reply<BackgroundOutput>,
    },
    Goal {
        change: GoalChange,
        done: Reply<()>,
    },
}

/// The goal actions that have the same mode check as a message.
const fn checks_mode(change: &GoalChange) -> bool {
    matches!(change, GoalChange::Set { .. } | GoalChange::Resume)
}

/// A plain composer goal command, if the message names the exact slash word.
pub(in crate::sessions) fn goal_args(message: &Message) -> Option<&str> {
    if !message.tokens.is_empty() || !message.tray.is_empty() {
        return None;
    }
    let args = message.text.strip_prefix("/goal")?;
    (args.is_empty() || args.starts_with(char::is_whitespace)).then(|| args.trim())
}

/// Whether `message` is a user activity action exempt from the send mode
/// check for this Harness.
pub(in crate::sessions) fn bypasses_send_check(harness: HarnessId, message: &Message) -> bool {
    matches!(
        (harness, goal_args(message)),
        (HarnessId::Codex, Some("" | "pause" | "clear")) | (HarnessId::ClaudeCode, Some("clear"))
    )
}

/// The typed mutation requested by `args` of a native goal command.
fn native_change(args: &str) -> GoalChange {
    match args {
        "clear" => GoalChange::Clear,
        "pause" => GoalChange::Pause,
        "resume" => GoalChange::Resume,
        objective => GoalChange::Set {
            objective: objective.to_owned(),
            token_budget: None,
        },
    }
}

/// The current confirmed goal rendered in a local command's answer.
fn goal_output(goal: Option<&ensemblr_harness::Goal>) -> String {
    let Some(goal) = goal else {
        return "No goal is set.".to_owned();
    };
    let status = match &goal.status {
        GoalStatus::Active => "Active",
        GoalStatus::Paused => "Paused",
        GoalStatus::Blocked => "Blocked",
        GoalStatus::UsageLimited => "Usage limited",
        GoalStatus::BudgetLimited => "Budget limited",
        GoalStatus::Complete => "Complete",
        GoalStatus::Other(status) => status,
    };
    format!("{}\n\n{status}", goal.objective)
}

impl Actor {
    /// Answers the user's activity `command` on the live Session.
    pub(in crate::sessions) async fn activity_command(&mut self, command: ActivityCommand) {
        match command {
            ActivityCommand::Stop { task, done } => {
                let _gone = done.send(self.stop_background(&task).await);
            }
            ActivityCommand::Output { task, done } => {
                let _gone = done.send(self.background_output(&task).await);
            }
            ActivityCommand::Goal { change, done } => {
                let _gone = done.send(self.change_goal(change, None).await.map(|_| ()));
            }
        }
    }

    /// Stops `id` once. A missing task is already done, and an unknown
    /// outcome remains visible until the Harness confirms a snapshot.
    async fn stop_background(&mut self, id: &str) -> Result<(), Failure> {
        self.activity.view.capabilities = self.session.capabilities();
        let Some(previous) = self.activity.begin_stop(id)? else {
            return Ok(());
        };
        self.publish_activity();
        let result = self.session.stop_background(id).await;
        let caps = self.session.capabilities();
        let outcome = if let Err(error) = &result {
            let problem = match error {
                SessionError::Refused(_) => StopProblem::Refused,
                _ => StopProblem::OutcomeUnknown,
            };
            self.activity.stop_failed(id, problem, previous);
            if matches!(error, SessionError::Timeout(_)) && caps.stop_background {
                tracing::warn!(session = %self.out.id, task = id, %error, "background stop outcome is unknown");
                Ok(())
            } else {
                self.activity_failure(error, caps.stop_background)
            }
        } else {
            Ok(())
        };
        self.activity.view.capabilities = caps;
        self.publish_activity();
        outcome
    }

    /// Reads the tail of `id`, allowing a final read after the task ends.
    async fn background_output(&mut self, id: &str) -> Result<BackgroundOutput, Failure> {
        if !self.session.capabilities().read_output
            || self
                .activity
                .view
                .background
                .iter()
                .any(|row| row.task.id == id && !row.task.has_output)
        {
            return Err(Failure::Unsupported);
        }
        let result = self.session.background_output(id).await;
        let caps = self.session.capabilities();
        let changed = self.activity.view.capabilities != caps;
        self.activity.view.capabilities = caps;
        let output = match result {
            Ok(output) => Ok(output),
            Err(error) => self.activity_failure(&error, caps.read_output),
        };
        if changed || self.activity.view.stale {
            self.publish_activity();
        }
        output
    }

    /// Translates an activity `error` and marks the registry stale on a
    /// transport failure. `supported` is the capability after the reply.
    pub(in crate::sessions) fn activity_failure<T>(
        &mut self,
        error: &SessionError,
        supported: bool,
    ) -> Result<T, Failure> {
        tracing::warn!(session = %self.out.id, %error, "a Harness activity request failed");
        match error {
            _ if !supported => Err(Failure::Unsupported),
            SessionError::Refused(_) => Err(Failure::Refused),
            SessionError::Exited | SessionError::Write(_) | SessionError::Wait(_) => {
                self.activity.set_stale(true);
                Err(Failure::SessionNotRunning {
                    session: self.out.id,
                })
            }
            _ => Err(Failure::Internal),
        }
    }

    /// Reports an interrupt transport error, marking activity stale if needed.
    pub(in crate::sessions) fn interrupt_failed(
        &mut self,
        error: &SessionError,
    ) -> Result<(), Failure> {
        let result = self.activity_failure(error, true);
        if self.activity.view.stale {
            self.publish_activity();
        }
        result
    }

    /// Applies the user's goal `change`, with the composer prompt id when supplied.
    async fn change_goal(
        &mut self,
        change: GoalChange,
        prompt_id: Option<PromptId>,
    ) -> Result<Disposition, Failure> {
        let capability = self.session.capabilities().goal;
        if capability == GoalCapability::None {
            return Err(Failure::Unsupported);
        }
        if checks_mode(&change) {
            modes::check_send(&self.out.shared, self.out.id)?;
            self.out.shared.state.refuse_if_held(self.out.workspace)?;
        }
        if let GoalChange::Set {
            objective,
            token_budget,
        } = &change
            && (objective.trim().is_empty() || *token_budget == Some(0))
        {
            return Err(Failure::InvalidRequest {
                field: "goal".to_owned(),
            });
        }
        match capability {
            GoalCapability::None => Err(Failure::Unsupported),
            GoalCapability::SlashCommand => self.slash_goal(change, prompt_id).await,
            GoalCapability::Native => {
                let result = self.session.change_goal(change).await;
                let caps = self.session.capabilities();
                let changed = self.activity.view.capabilities != caps;
                self.activity.view.capabilities = caps;
                let outcome = match result {
                    Ok(()) => Ok(Disposition::Start),
                    Err(error) => {
                        self.activity_failure(&error, caps.goal == GoalCapability::Native)
                    }
                };
                if changed || self.activity.view.stale {
                    self.publish_activity();
                }
                outcome
            }
        }
    }

    /// Sends a Claude goal `change` through the normal turn path.
    async fn slash_goal(
        &mut self,
        change: GoalChange,
        prompt_id: Option<PromptId>,
    ) -> Result<Disposition, Failure> {
        match change {
            GoalChange::Set {
                objective,
                token_budget: None,
            } if objective.trim() != "clear" => {
                let message = Message::text(format!("/goal {objective}"));
                self.follow_up(message, SendHow::Queue, prompt_id).await
            }
            GoalChange::Clear => {
                if self.turn_running() {
                    if self.activity.clear_pending.is_none() {
                        self.interrupt_turn().await?;
                        self.activity.clear_pending = Some(PendingClear { prompt_id });
                    }
                    Ok(Disposition::Queue)
                } else {
                    self.start_turn(Message::text("/goal clear"), prompt_id)
                        .await?;
                    Ok(Disposition::Start)
                }
            }
            _ => Err(Failure::Unsupported),
        }
    }

    /// Sends the admitted clear ahead of normal queued messages after the
    /// interrupted turn ends. Returns true if a clear was pending.
    pub(in crate::sessions) async fn start_pending_clear(&mut self) -> bool {
        let Some(PendingClear { prompt_id }) = self.activity.clear_pending.take() else {
            return false;
        };
        if let Err(error) = self
            .start_turn(Message::text("/goal clear"), prompt_id)
            .await
        {
            tracing::warn!(session = %self.out.id, %error, "couldn't send the admitted goal clear");
        }
        true
    }

    /// Intercepts a composer goal command. Other `message`s use normal follow-ups.
    pub(in crate::sessions) async fn composer_goal(
        &mut self,
        message: &Message,
        prompt_id: Option<PromptId>,
    ) -> Option<Result<Disposition, Failure>> {
        let args = goal_args(message)?;
        match self.out.harness {
            HarnessId::Codex => {
                let result = if args.is_empty() {
                    if self.session.capabilities().goal != GoalCapability::Native {
                        return Some(Err(Failure::Unsupported));
                    }
                    Ok(Disposition::Start)
                } else {
                    self.change_goal(native_change(args), prompt_id).await
                };
                if result.is_ok() {
                    self.out.command_prompt(message.clone(), prompt_id).await;
                    if args.is_empty() {
                        let markdown = goal_output(self.activity.view.goal.as_ref());
                        self.out
                            .record(
                                normalize::command_output(Some("goal".to_owned()), markdown),
                                None,
                            )
                            .await;
                    }
                }
                Some(result)
            }
            HarnessId::ClaudeCode if args == "clear" => {
                Some(self.change_goal(GoalChange::Clear, prompt_id).await)
            }
            _ => None,
        }
    }

    /// Determines whether `message` must reach the Harness as a literal
    /// goal slash command, without a preamble hiding the slash word.
    pub(in crate::sessions) fn slash_message(&self, message: &Message) -> Option<bool> {
        (self.session.capabilities().goal == GoalCapability::SlashCommand)
            .then(|| goal_args(message))
            .flatten()
            .map(|args| args == "clear")
    }
}
