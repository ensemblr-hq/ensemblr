//! User activity requests, serialized with the actor's Harness events.

use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, KeptRun};
use ensemblr_harness::{
    BackgroundOutcome, BackgroundOutput, BackgroundStop, GoalCapability, GoalChange, GoalStatus,
    SessionError,
};
use ensemblr_protocol::{Failure, SessionState, StopProblem};
use tokio::time::Instant;

use super::{Actor, Reply};
use crate::sessions::{modes, normalize};

mod output;
pub(in crate::sessions::actor) use output::OutputReads;

/// Maximum wait for the interrupted turn to settle before sending a Clear.
const CLEAR_TIMEOUT: Duration = Duration::from_secs(30);

/// Actor commands issued by the user's activity controls.
#[derive(Debug)]
pub(crate) enum ActivityCommand {
    Stop {
        task: String,
        run: String,
        done: Reply<()>,
    },
    Move {
        call: String,
        done: Reply<()>,
    },
    Output {
        task: String,
        run: String,
        done: Reply<BackgroundOutput>,
    },
    Goal {
        change: GoalChange,
        done: Reply<()>,
    },
    /// Records the ends that still wait for their output, as the daemon stops.
    RecordEnds {
        done: Reply<()>,
    },
}

/// A Clear waiting for the interrupted turn to end and the command to be sent.
pub(in crate::sessions::actor) enum ClearReply {
    Goal(Reply<()>),
    Prompt(
        Option<PromptId>,
        Reply<Disposition>,
        ensemblr_update::daemon::Admitted,
    ),
}

impl ClearReply {
    /// Returns the prompt id for a composer request, when the client supplied one.
    fn prompt_id(&self) -> Option<PromptId> {
        match self {
            Self::Prompt(id, _, _) => *id,
            Self::Goal(_) => None,
        }
    }

    /// Settles this Clear with the dispatch result.
    fn finish(self, result: Result<(), Failure>) {
        match self {
            Self::Goal(done) => {
                let _gone = done.send(result);
            }
            Self::Prompt(_, done, _admitted) => {
                let _gone = done.send(result.map(|()| Disposition::Start));
            }
        }
    }
}

/// The goal actions that have the same mode check as a message.
const fn checks_mode(change: &GoalChange) -> bool {
    matches!(change, GoalChange::Set { .. } | GoalChange::Resume)
}

/// What follows `/goal` when `message` is a plain composer goal command: one
/// with no token and no attachment.
pub(in crate::sessions) fn goal_args(message: &Message) -> Option<&str> {
    if !message.tokens.is_empty() || !message.tray.is_empty() {
        return None;
    }
    ensemblr_core::automation::declaration::goal_args(&message.text)
}

/// Whether `message` is a user activity action exempt from the send mode
/// check for this Harness.
pub(in crate::sessions) fn bypasses_send_check(harness: HarnessId, message: &Message) -> bool {
    matches!(
        (harness, goal_args(message)),
        (
            HarnessId::Codex | HarnessId::Muse,
            Some("" | "pause" | "clear")
        ) | (HarnessId::ClaudeCode, Some("clear"))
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
            ActivityCommand::Stop { task, run, done } => {
                let _gone = done.send(self.stop_background(&task, &run).await);
            }
            ActivityCommand::Move { call, done } => {
                let _gone = done.send(self.move_to_background(&call).await);
            }
            ActivityCommand::Output { task, run, done } => self.request_output(task, run, done),
            ActivityCommand::Goal {
                change: GoalChange::Clear,
                done,
            } if self.should_defer_clear() => {
                self.defer_clear(ClearReply::Goal(done)).await;
            }
            ActivityCommand::Goal { change, done } => {
                let _gone = done.send(self.change_goal(change, None, None).await.map(|_| ()));
            }
            ActivityCommand::RecordEnds { done } => {
                self.record_held_ends().await;
                let _gone = done.send(Ok(()));
            }
        }
    }

    /// Stops `id` once if the visible `run` still owns it. A missing task is already done, and an unknown
    /// outcome remains visible until the Harness confirms a snapshot. Returns
    /// success when the stop is accepted or the run has already gone.
    async fn stop_background(&mut self, id: &str, run: &str) -> Result<(), Failure> {
        let Some(row) = self.activity.live_run(id, run) else {
            return Ok(());
        };
        let harness_run = row.task.run_id.clone();
        self.activity.view.capabilities = self.session.capabilities();
        let Some(previous) = self.activity.begin_stop(id)? else {
            return Ok(());
        };
        self.publish_activity();
        let result = self
            .session
            .stop_background_run(id, harness_run.as_deref())
            .await;
        let caps = self.session.capabilities();
        let outcome = if let Err(error) = &result {
            let problem = match error {
                SessionError::Refused(_) => StopProblem::Refused,
                _ => StopProblem::OutcomeUnknown,
            };
            self.activity
                .stop_failed(id, problem, previous, Instant::now());
            if matches!(error, SessionError::Timeout(_)) && caps.stop_background {
                tracing::warn!(session = %self.out.id, task = id, %error, "background stop outcome is unknown");
                Ok(())
            } else {
                self.activity_failure(error, caps.stop_background)
            }
        } else {
            if matches!(result, Ok(BackgroundStop::RunGone)) {
                self.retire_replaced_background(id, run).await;
            }
            Ok(())
        };
        self.activity.view.capabilities = caps;
        self.publish_activity();
        outcome
    }

    /// Retires the visible task with `id` and daemon run token `run` and records its replacement.
    async fn retire_replaced_background(&mut self, id: &str, run: &str) {
        let Some(index) = self
            .activity
            .view
            .background
            .iter()
            .position(|row| row.task.id == id && row.run == run)
        else {
            return;
        };
        let row = self.activity.view.background.remove(index);
        self.activity.uncertain_stops.remove(id);
        let redactor = self.redactor();
        let entry = EntryKind::Background {
            id: row.task.id.clone(),
            kind: row.task.kind.clone(),
            description: normalize::masked(row.task.title().unwrap_or_default(), &redactor),
            run: Some(row.run.clone()),
            phase: BackgroundPhase::Ended {
                outcome: BackgroundOutcome::Other("replaced".to_owned()),
                summary: String::new(),
                kept: Some(Box::new(KeptRun {
                    command: self.activity.command_of(&row.task, &redactor),
                    duration_ms: self.ran_for(&row.task),
                    ..KeptRun::default()
                })),
            },
        };
        self.activity.remember_removed(row, true);
        self.out.record(entry, None).await;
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
            SessionError::BackgroundRunGone => Err(Failure::BackgroundRunGone),
            SessionError::Timeout(_) => Err(self.out.request_failed(error)),
            _ if !supported => Err(Failure::Unsupported),
            SessionError::Exited | SessionError::Write(_) | SessionError::Wait(_) => {
                self.activity.set_stale(true);
                Err(self.live_request_failed(error))
            }
            _ => Err(self.out.request_failed(error)),
        }
    }

    /// Distinguishes a failed write or wait from a process that has exited.
    pub(in crate::sessions) fn live_request_failed(&mut self, error: &SessionError) -> Failure {
        if matches!(error, SessionError::Write(_) | SessionError::Wait(_))
            && self.session.has_exited()
        {
            return Failure::SessionNotRunning {
                session: self.out.id,
            };
        }
        self.out.request_failed(error)
    }

    /// Reports the `error` of a request about the running turn, an interrupt or
    /// a move, marking activity stale if contact was lost. Returns the failure.
    pub(in crate::sessions) fn turn_request_failed(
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
        admission: Option<&ensemblr_update::daemon::Admitted>,
    ) -> Result<Disposition, Failure> {
        match self.session.capabilities().goal {
            GoalCapability::None => Err(Failure::Unsupported),
            GoalCapability::SlashCommand => {
                self.check_goal_change(&change)?;
                self.slash_goal(change, prompt_id, admission).await
            }
            GoalCapability::Native => self.native_goal(change, None).await,
        }
    }

    /// Validates `change` before sending it or preparing a composer entry.
    fn check_goal_change(&self, change: &GoalChange) -> Result<(), Failure> {
        if checks_mode(change) {
            modes::check_send(&self.out.shared, self.out.id)?;
            self.out.shared.state.refuse_if_held(self.out.workspace)?;
        }
        if let GoalChange::Set {
            objective,
            token_budget,
        } = change
            && (objective.trim().is_empty() || *token_budget == Some(0))
        {
            return Err(Failure::InvalidRequest {
                field: "goal".to_owned(),
            });
        }
        Ok(())
    }

    /// Applies a native `change` and settles its optional prepared composer entry.
    async fn native_goal(
        &mut self,
        change: GoalChange,
        pending: Option<(ensemblr_core::timeline::TimelineEntry, usize)>,
    ) -> Result<Disposition, Failure> {
        if let Err(error) = self.check_goal_change(&change) {
            if let Some(entry) = pending {
                self.out.discard_prepared(entry).await?;
            }
            return Err(error);
        }
        let speaks = checks_mode(&change);
        let result = self.session.change_goal(change).await;
        if speaks && result.is_ok() {
            self.stop_hold.release();
        }
        self.out
            .settle_prompt(pending, result.as_ref().err())
            .await?;
        let caps = self.session.capabilities();
        let changed = self.activity.view.capabilities != caps;
        self.activity.view.capabilities = caps;
        let outcome = match result {
            Ok(()) => Ok(Disposition::Start),
            Err(error) => self.activity_failure(&error, caps.goal == GoalCapability::Native),
        };
        if changed || self.activity.view.stale {
            self.publish_activity();
        }
        outcome
    }

    /// Sends a Claude goal `change` through the normal turn path.
    async fn slash_goal(
        &mut self,
        change: GoalChange,
        prompt_id: Option<PromptId>,
        admission: Option<&ensemblr_update::daemon::Admitted>,
    ) -> Result<Disposition, Failure> {
        match change {
            GoalChange::Set {
                objective,
                token_budget: None,
            } if objective.trim() != "clear" => {
                let message = Message::text(format!("/goal {objective}"));
                self.follow_up(message, SendHow::Queue, prompt_id, None, admission)
                    .await
            }
            GoalChange::Clear => {
                self.start_clear(prompt_id, admission).await?;
                Ok(Disposition::Start)
            }
            _ => Err(Failure::Unsupported),
        }
    }

    /// Whether a Claude Clear needs the active turn interrupted before dispatch.
    pub(in crate::sessions::actor) fn should_defer_clear(&self) -> bool {
        self.session.capabilities().goal == GoalCapability::SlashCommand && self.turn_running()
    }

    /// Whether a Clear has the Session: it waits for the turn before it to
    /// stop, or its own turn is open. Nothing joins either turn, so a message
    /// waits and starts its own.
    pub(in crate::sessions::actor) fn clear_holds(&self) -> bool {
        !self.activity.clear_pending.is_empty() || (self.out.turn_open && self.activity.clear_turn)
    }

    /// Holds a Clear's reply until dispatch, interrupting only for the first request.
    pub(in crate::sessions::actor) async fn defer_clear(&mut self, reply: ClearReply) {
        if self.activity.clear_pending.is_empty() {
            if let Err(error) = self.interrupt_turn().await {
                reply.finish(Err(error));
                return;
            }
            self.activity.clear_deadline = Some(Instant::now() + CLEAR_TIMEOUT);
        }
        self.activity.clear_pending.push(reply);
    }

    /// Dispatches one Clear ahead of the queue and settles every waiting request.
    /// Returns whether the Clear started successfully. One that didn't holds the
    /// queue, as a failed turn does.
    pub(in crate::sessions) async fn start_pending_clear(&mut self) -> bool {
        if self
            .activity
            .clear_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.expire_pending_clear();
            return false;
        }
        self.activity.clear_deadline = None;
        let pending = std::mem::take(&mut self.activity.clear_pending);
        if pending.is_empty() {
            return false;
        }
        let prompt_id = pending.iter().find_map(ClearReply::prompt_id);
        let admission = pending.iter().find_map(|reply| match reply {
            ClearReply::Prompt(_, _, admitted) => Some(admitted),
            ClearReply::Goal(_) => None,
        });
        let message = Message::text("/goal clear");
        let result = if self.session.capabilities().goal == GoalCapability::SlashCommand {
            self.start_clear(prompt_id, admission).await
        } else {
            Err(Failure::Unsupported)
        };
        let mut recorded: std::collections::HashSet<_> = prompt_id.into_iter().collect();
        for reply in pending {
            let outcome = match (&result, reply.prompt_id()) {
                (Ok(()), Some(id)) if !recorded.contains(&id) => {
                    let saved = self.out.command_prompt(message.clone(), Some(id)).await;
                    if saved.is_ok() {
                        recorded.insert(id);
                    }
                    saved
                }
                _ => result.clone(),
            };
            reply.finish(outcome);
        }
        if result.is_err() {
            self.hold_queue();
        }
        result.is_ok()
    }

    /// Fails any Clear still waiting when the actor releases its Harness.
    pub(in crate::sessions::actor) fn fail_pending_clear(&mut self) {
        self.finish_pending_clear(&Failure::SessionNotRunning {
            session: self.out.id,
        });
    }

    /// Fails Clears when the interrupted Harness never settles its turn, and
    /// holds the queue, so that what waited behind them isn't sent by itself.
    pub(in crate::sessions::actor) fn expire_pending_clear(&mut self) {
        self.finish_pending_clear(&Failure::GoalClearTimedOut);
        self.hold_queue();
    }

    /// Settles every pending Clear with the supplied `failure` and disarms the deadline.
    fn finish_pending_clear(&mut self, failure: &Failure) {
        self.activity.clear_deadline = None;
        for reply in std::mem::take(&mut self.activity.clear_pending) {
            reply.finish(Err(failure.clone()));
        }
    }

    /// Intercepts a composer goal `message` with its `prompt_id` and `admission`.
    /// A goal that can start work checks plan review before recording its prompt.
    pub(in crate::sessions) async fn composer_goal(
        &mut self,
        message: &Message,
        prompt_id: Option<PromptId>,
        admission: &ensemblr_update::daemon::Admitted,
    ) -> Option<Result<Disposition, Failure>> {
        let args = goal_args(message)?;
        match self.out.harness {
            HarnessId::Codex | HarnessId::Muse => {
                if self.session.capabilities().goal != GoalCapability::Native {
                    return Some(Err(Failure::Unsupported));
                }
                if !args.is_empty() {
                    let change = native_change(args);
                    if let Err(error) = self.check_goal_change(&change) {
                        return Some(Err(error));
                    }
                    let pending = match self
                        .out
                        .prepare_command_prompt(message.clone(), prompt_id)
                        .await
                    {
                        Ok(pending) => pending,
                        Err(error) => return Some(Err(error)),
                    };
                    return Some(self.native_goal(change, Some(pending)).await);
                }
                if let Err(error) = self.out.command_prompt(message.clone(), prompt_id).await {
                    return Some(Err(error));
                }
                let markdown = goal_output(self.activity.view.goal.as_ref());
                self.out
                    .record(
                        normalize::command_output(Some("goal".to_owned()), markdown),
                        None,
                    )
                    .await;
                if self.out.state == SessionState::Starting && !self.turn_running() {
                    self.apply(normalize::Change::State(SessionState::Idle))
                        .await;
                }
                Some(Ok(Disposition::Start))
            }
            HarnessId::ClaudeCode if args == "clear" => Some(
                self.change_goal(GoalChange::Clear, prompt_id, Some(admission))
                    .await,
            ),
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
