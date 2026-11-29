//! One task per running Session, as Concierge's Task actor: it takes the
//! daemon's commands and the Harness's events in turn. Permission
//! requests, Questions and their withdrawals it answers or holds itself
//! (`approvals`); every other event goes through the normalizer, whose
//! entries it writes through the batched writer and publishes to the
//! Session's feed. A message sent while a turn runs Steers, waits in the
//! queue (`followup`) or is refused. It never awaits a client.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{Background, Event, QuestionRequest, Session, SessionError};
use ensemblr_protocol::{Failure, QuestionAnswer, Response, SessionSetting, SessionState};
use tokio::sync::{mpsc, oneshot};

use super::approvals::Gate;
use super::harness::HarnessSession;
use super::normalize::{Change, Normalizer};
use super::{Position, Running, followup};
use crate::control::ops::conversation;
use crate::hub::sessions::SessionFeed;
use crate::metrics::add;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;

pub(super) mod activity;
pub(crate) mod continue_at;
pub(super) mod ending;
pub(super) mod errors;
mod points;
#[cfg(test)]
mod quiet_tests;
pub(crate) mod status;
mod usage;

use self::usage::is_delta;

/// How many commands may wait for an actor.
const COMMANDS: usize = 64;

/// Where an answer to a command goes.
pub(crate) type Reply<T> = oneshot::Sender<Result<T, Failure>>;

/// What the daemon asks of a running Session.
#[derive(Debug)]
pub(crate) enum Command {
    /// A message from the user: a turn, a Steer, the queue, or refused.
    Send {
        message: Message,
        how: SendHow,
        /// The id its client picked, for its `UserPrompt` (r12).
        prompt_id: Option<PromptId>,
        armed: Option<continue_at::Armed>,
        done: Reply<Disposition>,
    },
    /// An action on live background work or the goal.
    Activity(activity::ActivityCommand),
    /// Stop the turn it runs, and hold its queue.
    Interrupt { done: Reply<()> },
    /// End the process group and leave the Session open.
    Restart { done: Reply<()> },
    /// Change the Continue at reset switch or apply an AFK transition.
    ContinueAt {
        action: continue_at::Action,
        done: Reply<Response>,
    },
    /// Stop its Harness for good.
    Close { done: oneshot::Sender<()> },
    /// The user answered a permission request.
    Approval {
        request: String,
        answer: ApprovalAnswer,
        done: Reply<()>,
    },
    /// The user answered Questions, or declined to.
    Question {
        request: String,
        answer: QuestionAnswer,
        done: Reply<()>,
    },
    /// Move to another model of its Harness.
    Model {
        model: Option<String>,
        done: Reply<()>,
    },
    /// Change its thinking level.
    Thinking {
        level: ThinkingLevel,
        done: Reply<()>,
    },
    /// The user has read it up to its latest entry.
    MarkRead { done: Reply<()> },
    /// Its queue was let go: start the next message if no turn runs.
    Drain,
    /// Phase 11: what a request decided about the Session (a mode change,
    /// a plan's decision), for its timeline (`modes::note`).
    Record {
        entries: Vec<EntryKind>,
        done: Reply<()>,
    },
    /// Phase 11: the blocks of a mode the user switched on mid-turn
    /// (`ensemblr_policy::brief::switched_block`), for the turn that runs.
    Brief { text: String, done: Reply<()> },
    /// Phase 12's `close_tab`: stop now if no turn runs (`true`), else
    /// show closed, let the turn finish and stop then (`false`).
    CloseWhenIdle { done: oneshot::Sender<bool> },
    /// A promotion: stop the turn that runs and hold the queue, then let
    /// the Harness go once the turn has ended, so the next message starts
    /// it again with the Session's lineage as it is now.
    Retire { done: Reply<()> },
    /// Phase 12's `ask_user_question`: Questions in the question slot,
    /// answered through `reply`.
    Ask {
        request: QuestionRequest,
        reply: oneshot::Sender<super::approvals::Answered>,
        done: oneshot::Sender<super::approvals::Asked>,
    },
    /// The control call that asked `request` went away: withdraw it.
    Unask { request: String },
    /// Phase 12: a control confirmation for one of its calls came or went;
    /// show again whether it waits for the user.
    Confirming,
    /// A Connector was still starting: ask the Harness for its MCP status
    /// again, `tries` more times at most (ADR 0145).
    RefreshConnectors { tries: u32 },
}

/// What an actor starts from.
#[derive(Debug, Clone)]
pub(crate) struct Spawn {
    /// The Session.
    pub(crate) id: SessionId,
    /// Its Workspace.
    pub(crate) workspace: WorkspaceId,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// The Workspace's worktree, its Harness's cwd.
    pub(crate) worktree: PathBuf,
    /// Where its timeline ends.
    pub(crate) position: Position,
    /// `SessionResumable` is recorded already.
    pub(crate) resumable: bool,
    /// Its Harness can branch it.
    pub(crate) can_branch: bool,
}

/// Starts the actor of a Session on `session`, registered as running.
/// Answers where its commands go.
pub(crate) fn spawn(
    shared: &Arc<Shared>,
    spawn: &Spawn,
    session: HarnessSession,
    feed: Arc<SessionFeed>,
) -> mpsc::Sender<Command> {
    let (commands, received) = mpsc::channel(COMMANDS);
    let gate = Gate::load(
        shared,
        spawn.id,
        spawn.workspace,
        spawn.harness,
        &spawn.worktree,
    );
    feed.update_summary(&shared.live.hub, |summary| summary.problem = None);
    let state = feed.summary().state;
    let out = Publisher {
        shared: Arc::clone(shared),
        id: spawn.id,
        workspace: spawn.workspace,
        harness: spawn.harness,
        feed,
        normalizer: Normalizer::new(super::connectors_said(shared, spawn)),
        changes: Vec::new(),
        seq: spawn.position.seq,
        turn: spawn.position.turn,
        turn_open: false,
        failed_turn: None,
        state,
        resumable: spawn.resumable,
        unkept: Vec::new(),
    };
    let activity = activity::Activity::new(spawn.harness, session.capabilities());
    let actor = Actor {
        activity,
        status: status::Status::default(),
        session,
        out,
        gate,
        retiring: false,
    };
    actor.detail(spawn.can_branch);
    crate::connectors::starting(shared, spawn.id, spawn.harness, &spawn.worktree);
    let id = spawn.id;
    // Under the lock, so an actor that ends at once finds itself there.
    let mut running = lock(&shared.sessions.running);
    let task = tokio::spawn(actor.run(received));
    running.insert(
        id,
        Running {
            commands: commands.clone(),
            task: task.abort_handle(),
        },
    );
    add(&shared.metrics.sessions, 1);
    commands
}

/// The Session's Harness and everything the actor keeps.
pub(super) struct Actor {
    activity: activity::Activity,
    status: status::Status,
    pub(super) session: HarnessSession,
    pub(super) out: Publisher,
    pub(super) gate: Gate,
    /// It lets its Harness go once no turn runs (`Command::Retire`).
    retiring: bool,
}

/// Everything the actor keeps but its Harness session and its gate.
pub(super) struct Publisher {
    pub(super) shared: Arc<Shared>,
    pub(super) id: SessionId,
    pub(super) workspace: WorkspaceId,
    pub(super) harness: HarnessId,
    pub(super) feed: Arc<SessionFeed>,
    pub(super) normalizer: Normalizer,
    /// Reused for each event's changes.
    changes: Vec<Change>,
    /// The last entry's place.
    pub(super) seq: u64,
    /// The turn entries belong to now.
    turn: u32,
    /// A turn was started and hasn't ended.
    pub(super) turn_open: bool,
    /// The latest settled turn's number, if that turn failed.
    failed_turn: Option<u32>,
    /// The state the Harness's events put the Session in; a pending
    /// request shows over it.
    pub(super) state: SessionState,
    /// `SessionResumable` is recorded.
    pub(super) resumable: bool,
    /// The prompts sent since the Harness last replayed one, oldest first:
    /// a branch at the first of them forks at the replay's point.
    pub(super) unkept: Vec<u64>,
}

/// Sleeps until `deadline`, or for ever without one.
async fn until(deadline: Option<tokio::time::Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// What a prompt's turn started with (phase 11).
struct Started {
    /// The Session's linked directories.
    linked: Vec<PathBuf>,
    /// The turn's checkpoint, if one was taken.
    checkpoint: Option<TurnId>,
    /// The id the prompt's client picked (r12).
    prompt_id: Option<PromptId>,
    continued_by: Option<ContinueBy>,
}

/// Why the actor's loop ended.
enum Ending {
    /// The Harness exited.
    Exited { after_grace: bool },
    /// The daemon closed the Session.
    Closed(oneshot::Sender<()>),
    /// The user restarted the Harness.
    Restarted(Reply<()>),
    /// The daemon let go of it.
    Dropped,
    /// Its tab was closed (phase 12's `close_tab`): at once, answered
    /// through `done`, or once its turn ended.
    Finished(Option<oneshot::Sender<bool>>),
}

impl Actor {
    /// Runs the Session until its commands or Harness end, then reaps the process.
    /// The select can cancel a read safely: the Harness only yields an event when it is ready.
    /// A grace-settled Codex Result ends the stream before another command can start a turn.
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        let ending = loop {
            let mut grace_result = false;
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Close { done }) => break Ending::Closed(done),
                    Some(Command::Restart { done }) => break Ending::Restarted(done),
                    Some(Command::CloseWhenIdle { done }) if !self.out.turn_open => {
                        break Ending::Finished(Some(done));
                    }
                    Some(command) => self.command(command).await,
                    None => break Ending::Dropped,
                },
                event = self.session.next_event() => match event {
                    Some(event) => {
                        grace_result = matches!(&event, Event::Result(_))
                            && self.retired_after_grace();
                        self.event(event).await;
                    }
                    None => break Ending::Exited { after_grace: false },
                },
                () = until(self.status.deadline()) => self.silence_expired(),
                () = until(self.activity.deadline) => self.publish_activity(),
                () = until(self.activity.clear_deadline) => self.expire_pending_clear(),
                () = until(self.activity.stop_deadline()) => self.settle_background_stops(),
                () = until(self.gate.next_deadline()) => self.refuse_unanswered().await,
                Some(finished) = self.activity.output.jobs.join_next_with_id() => {
                    self.output_finished(finished);
                }
            }
            self.sync_silence();
            if self.gate.closing && !self.out.turn_open {
                break Ending::Finished(None);
            }
            if self.retiring && !self.out.turn_open {
                break Ending::Dropped;
            }
            if grace_result {
                break Ending::Exited { after_grace: true };
            }
        };
        self.finish(ending).await;
    }

    /// Whether the current process must retire after the Codex grace result.
    fn retired_after_grace(&self) -> bool {
        matches!(&self.session, HarnessSession::Codex(session) if session.retired_after_grace())
    }
}

impl Actor {
    /// Dispatches one daemon `command` while the Session is running.
    async fn command(&mut self, command: Command) {
        match command {
            Command::Send {
                message,
                how,
                prompt_id,
                armed,
                done,
            } => {
                self.send_command(message, how, prompt_id, armed, done)
                    .await;
            }
            Command::ContinueAt { action, done } => {
                let _gone = done.send(self.change_reset(action));
            }
            Command::Activity(command) => self.activity_command(command).await,
            Command::Interrupt { done } => {
                let _gone = done.send(self.interrupt().await);
            }
            Command::Approval {
                request,
                answer,
                done,
            } => {
                let _gone = done.send(self.answer_approval(&request, answer).await);
            }
            Command::Question {
                request,
                answer,
                done,
            } => {
                let _gone = done.send(self.answer_question(&request, answer).await);
            }
            Command::Model { model, done } => {
                let set = self.session.set_model(model.as_deref()).await;
                let _gone = done.send(self.out.changed(SessionSetting::Model, set));
            }
            Command::Thinking { level, done } => {
                let set = self.session.set_thinking_level(level).await;
                let _gone = done.send(self.out.changed(SessionSetting::ThinkingLevel, set));
            }
            Command::MarkRead { done } => {
                let _gone = done.send(self.out.mark_read());
            }
            Command::Drain => self.drain().await,
            Command::RefreshConnectors { tries } => self.refresh_connectors(tries),
            Command::Record { entries, done } => {
                self.record_entries(entries).await;
                let _gone = done.send(Ok(()));
            }
            Command::Brief { text, done } => {
                self.brief(&text).await;
                let _gone = done.send(Ok(()));
            }
            command @ (Command::Retire { .. } | Command::CloseWhenIdle { .. }) => {
                self.ending_command(command).await;
            }
            Command::Ask {
                request,
                reply,
                done,
            } => {
                let _gone = done.send(self.ask(request, reply).await);
            }
            Command::Unask { request } => {
                let id = ensemblr_harness::PermissionRequestId::new(request);
                self.withdrawn(&id).await;
            }
            Command::Confirming => self.publish_gate(),
            Command::Close { .. } | Command::Restart { .. } => {}
        }
    }

    /// Handles a prompt command and replies to its sender, deferring a goal
    /// clear with its prompt id while a turn is active.
    async fn send_command(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        armed: Option<continue_at::Armed>,
        done: Reply<Disposition>,
    ) {
        if self.gate.closing {
            let _gone = done.send(Err(Failure::SessionClosed {
                session: self.out.id,
            }));
            return;
        }
        if let Some(armed) = armed {
            let result = self.continue_message(message, armed).await;
            let _gone = done.send(result);
            return;
        }
        self.out.disarm_reset();
        if activity::goal_args(&message) == Some("clear") && self.should_defer_clear() {
            self.defer_clear(activity::ClearReply::Prompt(prompt_id, done))
                .await;
        } else {
            let _gone = done.send(self.message(message, how, prompt_id, None).await);
        }
    }

    /// Delivers `message` with its prompt id and optional reset provenance,
    /// following the user's follow-up behaviour unless `how` asks otherwise.
    async fn message(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        if let Some(result) = self.composer_goal(&message, prompt_id).await {
            return result;
        }
        let how = if self.slash_message(&message).is_some() {
            SendHow::Queue
        } else {
            how
        };
        self.follow_up(message, how, prompt_id, continued_by).await
    }

    /// Sends `message` with its prompt id and reset provenance through
    /// the disposition selected by `how` and the configured follow-up behaviour.
    async fn follow_up(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        let mode = self.out.shared.state.user_config().follow_up;
        match on_message(self.out.turn_open, mode, how) {
            Disposition::Start => {
                self.start_turn(message, prompt_id, continued_by).await?;
                Ok(Disposition::Start)
            }
            Disposition::Steer => self.steer(message, prompt_id).await,
            Disposition::Queue => {
                self.out.enqueue(&message, prompt_id)?;
                Ok(Disposition::Queue)
            }
            Disposition::Refuse => Err(Failure::TurnRunning),
        }
    }

    /// Records `message` as the prompt of a new turn, then sends the
    /// Harness its prompt, attachments in place. A send that fails holds
    /// the queue.
    ///
    /// Phase 11: the turn's checkpoint is taken first, so the agent's first
    /// edit can't race it (a failed one never holds the turn back: a
    /// notice says so), then the preamble the Session's modes, plan,
    /// linked directories and a restore make goes before the prompt.
    async fn start_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<(), Failure> {
        let shared = Arc::clone(&self.out.shared);
        let id = self.out.id;
        if !shared.updates.before_turn(|| {
            let _facts = super::modes::starting_turn(&shared, id);
        }) {
            return Err(Failure::Unsupported);
        }
        self.out.disarm_reset();
        self.out.turn += 1;
        self.out.turn_open = true;
        conversation::turn(&self.out.shared, self.out.id, true);
        let turn = TurnId::from_uuid(uuid::Uuid::now_v7());
        let (shared, workspace, id) = (
            Arc::clone(&self.out.shared),
            self.out.workspace,
            self.out.id,
        );
        let checkpoint = crate::checkpoints::capture(&shared, workspace, id, turn).await;
        let slash = self.slash_message(&message);
        let preamble = if slash.is_some() {
            let _ = super::modes::starting_turn(&shared, id);
            None
        } else {
            super::modes::preamble(&shared, id)
        };
        let prompt = message.compose();
        let text = if slash.is_some() {
            prompt
        } else {
            ensemblr_policy::brief::compose_turn(preamble.as_deref(), &prompt)
        };
        let sent = self.session.send_user_message(&text).await;
        if sent.is_ok()
            && let Some(clear) = slash
        {
            self.activity.clear_sent = clear;
        }
        let started = Started {
            linked: crate::links::dirs(&shared, id),
            checkpoint: checkpoint.as_ref().ok().copied().flatten(),
            prompt_id,
            continued_by,
        };
        self.out.prompt(message, false, started).await;
        if let Err(problem) = checkpoint {
            let notice = SessionNotice::CheckpointFailed { problem };
            self.out
                .record(
                    EntryKind::Notice {
                        notice,
                        detail: None,
                    },
                    None,
                )
                .await;
        }
        if let Err(error) = sent {
            self.out.turn_open = false;
            self.update_power();
            conversation::turn(&self.out.shared, self.out.id, false);
            self.out.park();
            let failure = self.activity_failure::<()>(&error, true);
            if self.activity.view.stale {
                self.publish_activity();
            }
            self.clear_status();
            return failure;
        }
        self.start_silence();
        Ok(())
    }

    /// Sends `message` into the turn that runs. A Harness that can't take
    /// it now (Codex in a turn it can't steer) gets it as the next turn,
    /// with a notice that says so.
    async fn steer(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
    ) -> Result<Disposition, Failure> {
        match self.session.steer(&message.compose()).await {
            Ok(()) => {
                let started = Started {
                    linked: crate::links::dirs(&self.out.shared, self.out.id),
                    checkpoint: None,
                    prompt_id,
                    continued_by: None,
                };
                self.out.prompt(message, true, started).await;
                conversation::steered(&self.out.shared, self.out.id);
                Ok(Disposition::Steer)
            }
            Err(SessionError::Refused(reason)) => {
                tracing::info!(session = %self.out.id, %reason, "a Steer went into the queue");
                self.out.enqueue(&message, prompt_id)?;
                let notice = SessionNotice::SteerQueued;
                self.out
                    .record(
                        EntryKind::Notice {
                            notice,
                            detail: None,
                        },
                        None,
                    )
                    .await;
                Ok(Disposition::Queue)
            }
            Err(error) => {
                tracing::warn!(session = %self.out.id, %error, "couldn't steer a Session");
                Err(self.live_request_failed(&error))
            }
        }
    }

    /// Steers `text`, a mode's blocks, into the turn that runs, set apart as
    /// a preamble; the timeline has the mode change's notice already. With
    /// no turn running nothing is sent: the next turn's preamble has them.
    /// A Harness that can't take it now gets it at the next turn the same
    /// way.
    async fn brief(&mut self, text: &str) {
        if !self.out.turn_open {
            return;
        }
        let text = ensemblr_policy::brief::compose_turn(Some(text), "");
        if let Err(error) = self.session.steer(&text).await {
            tracing::info!(session = %self.out.id, %error, "a mode change waits for the next turn");
        }
    }

    /// Stops the turn that runs, if one does, and holds the queue.
    async fn interrupt(&mut self) -> Result<(), Failure> {
        self.out.park();
        self.interrupt_turn().await
    }

    /// Whether a user turn or a Harness-started turn is active.
    fn turn_running(&self) -> bool {
        self.out.turn_open || self.out.state == SessionState::Running
    }

    /// Interrupts the current turn, leaving the follow-up queue alone.
    async fn interrupt_turn(&mut self) -> Result<(), Failure> {
        if !self.turn_running() {
            return Ok(());
        }
        if let Err(error) = self.session.interrupt().await {
            return self.interrupt_failed(&error);
        }
        self.out.normalizer.interrupting();
        Ok(())
    }

    /// Starts the next queued message, if no turn runs, the queue isn't
    /// held and no plan waits for the user, who answers it first, as a
    /// message sent now would be refused.
    async fn drain(&mut self) {
        let waiting = self
            .out
            .feed
            .detail()
            .queue
            .first()
            .is_some_and(|next| !next.parked);
        if self.out.turn_open
            || !waiting
            || super::modes::check_send(&self.out.shared, self.out.id).is_err()
        {
            return;
        }
        match followup::take_next(&self.out.shared, self.out.id) {
            Ok(Some((message, prompt_id))) => {
                self.out.publish_queue();
                let _failed = self.start_turn(message, prompt_id, None).await;
            }
            Ok(None) => {}
            Err(failure) => {
                tracing::warn!(session = %self.out.id, ?failure, "couldn't read a Session's queue");
            }
        }
    }
}

impl Actor {
    /// Folds a Harness `event` and publishes its live and timeline changes.
    async fn event(&mut self, event: Event) {
        let metrics = &self.out.shared.metrics;
        add(&metrics.events_in, 1);
        if is_delta(&event) {
            add(&metrics.deltas_in, 1);
        }
        self.observe_status(&event);
        self.out.refresh_failure_redactor(&event);
        match event {
            Event::PermissionRequest(request) => self.permission(request).await,
            Event::ToolGate(request) => self.tool_gate(request).await,
            Event::Question(question) => self.question(question).await,
            Event::PermissionCancelled(request) => self.withdrawn(&request).await,
            event => {
                let ended = match &event {
                    Event::Background(Background::Ended(end)) => self.background_end(end.clone()),
                    _ => None,
                };
                self.observe_activity(&event).await;
                if let Event::Background(Background::Started(started)) = &event
                    && started.is_subagent()
                {
                    self.gate.subagent(started);
                }
                let ends_turn = matches!(event, Event::Result(_));
                let mut changes = std::mem::take(&mut self.out.changes);
                match event {
                    Event::Background(Background::Ended(_)) => changes.extend(ended),
                    event => self.out.normalizer.normalize(event, &mut changes),
                }
                for change in changes.drain(..) {
                    self.apply(change).await;
                }
                self.out.changes = changes;
                if ends_turn {
                    self.turn_ended().await;
                }
            }
        }
    }

    /// Applies a normalized Harness `change` to the Session feed or timeline.
    async fn apply(&mut self, change: Change) {
        let hub = &self.out.shared.live.hub;
        match change {
            Change::Begin { block, kind } => self.out.feed.begin(hub, block, kind),
            Change::Append { block, text } => self.out.feed.append(hub, block, &text),
            Change::State(state) => {
                self.out.state = state;
                self.out.feed.set_state(hub, self.gate.state(state));
            }
            Change::Entry {
                kind,
                parent_call,
                completes,
            } => {
                // The Harness hands a Steer to the model with a main
                // thread's tool result (phase 12's §3.10).
                if parent_call.is_none() && matches!(kind, EntryKind::ToolResult { .. }) {
                    conversation::delivered(&self.out.shared, self.out.id);
                }
                self.out.entry(kind, parent_call, completes).await;
            }
            Change::Kept { branch_point } => self.out.kept(branch_point),
            Change::Tail { point } => self.out.tail(&point),
            Change::Usage(context) => {
                self.out
                    .feed
                    .update_summary(hub, |summary| summary.context = Some(context));
            }
            Change::Offered {
                model: _,
                tools,
                mcp_servers,
            } => self.offered(tools, mcp_servers),
        }
    }

    /// What the Harness says it runs and loaded: its catalogue entry, the
    /// models the Session may move to, its commands, tools and servers.
    fn offered(
        &mut self,
        tools: Option<Vec<String>>,
        mcp_servers: Option<Vec<ensemblr_protocol::McpServerInfo>>,
    ) {
        let harnesses = &self.out.shared.sessions.harnesses;
        let options = self.session.options();
        harnesses.offered(self.out.harness, options);
        let models = harnesses.models(self.out.harness);
        let commands = super::harnesses::commands(options);
        harnesses.listed(self.out.workspace, self.out.harness, &commands);
        let (shared, id, harness) = (&self.out.shared, self.out.id, self.out.harness);
        let servers = mcp_servers.map(|servers| {
            let before = self.out.feed.detail().mcp_servers.unwrap_or_default();
            let choices = crate::connectors::choices(shared, id);
            crate::connectors::of_init(harness, &servers, tools.as_deref(), &before, &choices)
        });
        self.out.feed.update_detail(|detail| {
            detail.models = models;
            detail.commands = commands;
            if tools.is_some() {
                detail.tools = tools;
            }
            if servers.is_some() {
                detail.mcp_servers = servers;
            }
        });
        self.refresh_connectors(crate::connectors::SETTLE_TRIES);
    }

    /// Asks the Harness for its MCP servers' full status (ADR 0145), shown
    /// once it answers. A Harness that can't be asked keeps what it said.
    fn refresh_connectors(&mut self, tries: u32) {
        if let Ok(pending) = self.session.request_mcp_status() {
            crate::connectors::after_init(
                &self.out.shared,
                self.out.id,
                self.out.harness,
                pending,
                tries,
            );
        }
    }

    /// The turn ended: requests that died with it go, and the queue's next
    /// message starts, unless the turn failed, which holds the queue.
    /// Records the failed turn so an immediately following EOF preserves it.
    /// Conversation waits and the Child worktree row see the finish before
    /// the next queued turn. Closing or retiring stops before taking any work.
    async fn turn_ended(&mut self) {
        self.out.turn_open = false;
        self.out.failed_turn =
            matches!(self.out.state, SessionState::Failed { .. }).then_some(self.out.turn);
        conversation::turn(&self.out.shared, self.out.id, false);
        conversation::delivered(&self.out.shared, self.out.id);
        self.out.feed.end_turn();
        crate::workspaces::children::refresh_soon(&self.out.shared, self.out.workspace);
        self.turn_over().await;
        if !self.gate.closing {
            self.out.reset_after_turn();
        }
        if matches!(
            self.out.state,
            SessionState::Failed {
                failure: TurnFailure::NotSignedIn | TurnFailure::Crash { .. },
            }
        ) {
            super::harnesses::reprobe(&self.out.shared, self.out.harness);
        }
        if self.gate.closing
            || self.retiring
            || self.retired_after_grace()
            || self.start_pending_clear().await
        {
            return;
        }
        if matches!(self.out.state, SessionState::Failed { .. }) {
            self.out.park();
        } else {
            self.drain().await;
        }
    }

    /// The Session's detail as it starts: what its Harness offers, its
    /// Workspace's mode, its queue.
    fn detail(&self, can_branch: bool) {
        self.out
            .feed
            .update_activity(&self.out.shared.live.hub, self.activity.view.clone());
        let mode = self.out.mode();
        let models = self.out.shared.sessions.harnesses.models(self.out.harness);
        self.out.feed.update_detail(|detail| {
            detail.mode = mode;
            detail.can_branch = can_branch;
            detail.models = models;
        });
        self.out.publish_queue();
    }
}

impl Publisher {
    /// The Workspace's Permission mode now.
    pub(super) fn mode(&self) -> PermissionMode {
        let records = self.shared.state.records();
        records
            .workspaces
            .get(&self.workspace)
            .map(|entry| super::mode_of(&self.shared, &records, entry))
            .unwrap_or_default()
    }

    /// Records the user's prompt in the turn that runs now: as they wrote
    /// it, with its attachments, never the composed prompt. A blank one
    /// isn't recorded: a turn Approve starts (phase 11) shows its decision
    /// instead.
    async fn prompt(&mut self, message: Message, steered: bool, started: Started) {
        if message.is_blank() {
            return;
        }
        let Message { text, tokens, tray } = message;
        let kind = EntryKind::UserPrompt {
            text,
            steered,
            tokens,
            tray,
            linked: started.linked,
            checkpoint: started.checkpoint,
            prompt_id: started.prompt_id,
            continued_by: started.continued_by,
        };
        self.record(kind, None).await;
        self.unkept.push(self.seq);
    }

    /// Records a locally handled composer command and its prompt id without
    /// adding it to the Harness's branch points.
    async fn command_prompt(&mut self, message: Message, prompt_id: Option<PromptId>) {
        self.record(
            EntryKind::UserPrompt {
                text: message.text,
                tokens: message.tokens,
                tray: message.tray,
                steered: false,
                linked: Vec::new(),
                checkpoint: None,
                prompt_id,
                continued_by: None,
            },
            None,
        )
        .await;
    }

    /// An entry of the turn that runs, ending live block `completes`.
    async fn entry(
        &mut self,
        kind: EntryKind,
        parent_call: Option<String>,
        completes: Option<u32>,
    ) {
        self.add(kind, parent_call, completes).await;
    }

    /// An entry of the turn that runs, ending no live block.
    pub(super) async fn record(&mut self, kind: EntryKind, parent_call: Option<String>) {
        self.add(kind, parent_call, None).await;
    }

    /// Adds an entry: encoded once, queued for the store, published, and
    /// counted unread unless it is the user's own prompt; nothing when the
    /// Session doesn't record `kind` (`sessions::records`).
    async fn add(&mut self, kind: EntryKind, parent_call: Option<String>, completes: Option<u32>) {
        if !super::records(&self.shared, self.id, &self.feed, &kind) {
            return;
        }
        self.seq += 1;
        let entry = TimelineEntry {
            seq: TimelineSeq(self.seq),
            turn: self.turn,
            at: chrono::Utc::now().timestamp_millis(),
            parent_call,
            kind: self.redact_entry_detail(kind),
        };
        let bytes = match TimelineRow::new(self.id, &entry) {
            Ok(row) => {
                let bytes = row.bytes();
                self.shared.sessions.writer.push(row).await;
                bytes
            }
            Err(error) => {
                tracing::error!(session = %self.id, %error, "couldn't encode a timeline entry");
                0
            }
        };
        crate::review::entry_seen(&self.shared, self.workspace, &entry.kind);
        let hub = &self.shared.live.hub;
        let read = matches!(entry.kind, EntryKind::UserPrompt { .. });
        self.feed.entry(hub, entry, completes, bytes);
        if !read {
            self.feed.update_summary(hub, |summary| {
                summary.unread = summary.unread.saturating_add(1);
            });
        }
    }

    /// Puts `message`, sent as `prompt_id`, at the end of the queue.
    fn enqueue(&self, message: &Message, prompt_id: Option<PromptId>) -> Result<(), Failure> {
        followup::push(&self.shared, self.id, message, prompt_id)?;
        self.publish_queue();
        Ok(())
    }

    /// Holds the queue.
    fn park(&self) {
        let queue = self.feed.detail().queue;
        if queue.iter().all(|message| message.parked) {
            return;
        }
        if let Err(failure) = followup::set_parked(&self.shared, Some(self.id), true) {
            tracing::warn!(session = %self.id, ?failure, "couldn't hold a Session's queue");
        }
        self.publish_queue();
    }

    /// The queue as the store has it, to the summary and the detail.
    fn publish_queue(&self) {
        followup::publish(&self.shared, &self.feed);
    }

    /// `MarkRead`: records the read marker through the latest entry.
    fn mark_read(&self) -> Result<(), Failure> {
        super::edit::read_through(&self.shared, self.workspace, self.id, self.seq)
    }
}
