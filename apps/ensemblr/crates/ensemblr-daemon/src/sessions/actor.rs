//! One task per running Session, as Concierge's Task actor: it takes the
//! daemon's commands and the Harness's events in turn. Permission
//! requests, Questions and their withdrawals it answers or holds itself
//! (`approvals`); every other event goes through the normalizer, whose
//! entries it writes through the batched writer and publishes to the
//! Session's feed. A message sent while a turn runs Steers, waits in the
//! queue (`followup`) or is refused. It never awaits a client.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{
    Background, Event, QuestionRequest, Session, SessionError, StopHold, wait_until,
};
use ensemblr_protocol::{Failure, QuestionAnswer, Response, SessionSetting, SessionState};
use tokio::sync::{mpsc, oneshot};

use super::approvals::Gate;
use super::normalize::{Change, Normalizer};
use super::{Position, Running, followup};
use crate::control::bridge::{self, Claim, TurnEnd};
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
#[cfg(test)]
mod memory_tests;
mod planning;
mod points;
mod prompts;
#[cfg(test)]
mod quiet_tests;
pub(crate) mod status;
mod stop;
mod usage;

use self::usage::is_delta;

/// How many commands may wait for an actor.
const COMMANDS: usize = 64;

/// Where an answer to a command goes.
pub(crate) type Reply<T> = oneshot::Sender<Result<T, Failure>>;

/// What the daemon asks of a running Session.
#[derive(Debug)]
pub(crate) enum Command {
    /// Checks the live Harness's connection to Ensemblr's plan tool.
    CheckPlanTool { done: Reply<()> },
    /// A message from the user: a turn, a Steer, the queue, or refused.
    Send {
        message: Message,
        how: SendHow,
        /// The id its client picked, for its `UserPrompt` (r12).
        prompt_id: Option<PromptId>,
        armed: Option<continue_at::Armed>,
        /// A Concierge Task's follow-up to this root: committed when the
        /// message is accepted, and never when it is refused.
        claim: Option<Claim>,
        done: Reply<Disposition>,
    },
    /// Delivers a stored follow-up without removing it before admission.
    SendQueued {
        prompt_id: PromptId,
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent launch capabilities and memory snapshot"
)]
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
    /// This launch gave Pi Ensemblr's extension and tools file
    /// ([`crate::control::launch::pi_wired`]).
    pub(crate) pi_wired: bool,
    /// Whether this launch retains the Harness native memory.
    pub(crate) native_memory: bool,
    /// When its process was started, which says how old the list of models it
    /// knows is.
    pub(crate) since: Instant,
}

/// Starts the actor of a Session on `session`, registered as running.
/// Answers where its commands go. It registers under the running lock, so an
/// actor that ends at once finds itself there.
pub(crate) fn spawn(
    shared: &Arc<Shared>,
    spawn: &Spawn,
    session: Box<dyn Session>,
    feed: Arc<SessionFeed>,
) -> mpsc::Sender<Command> {
    let (commands, received) = mpsc::channel(COMMANDS);
    let gate = Gate::load(
        shared,
        spawn.id,
        spawn.harness,
        spawn.native_memory,
        &spawn.worktree,
    );
    feed.update_summary(&shared.live.hub, |summary| summary.problem = None);
    let state = feed.summary().state;
    let out = Publisher {
        shared: Arc::clone(shared),
        id: spawn.id,
        workspace: spawn.workspace,
        harness: spawn.harness,
        pi_wired: spawn.pi_wired,
        since: spawn.since,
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
        outdated: false,
        handing_over: None,
        stop_hold: StopHold::default(),
        after_stop: VecDeque::new(),
        drain_on_update: false,
        delivering: None,
        memory: crate::memory::prompt::Index::new(spawn.native_memory),
    };
    actor.detail(spawn.can_branch);
    crate::connectors::starting(shared, spawn.id, spawn.harness, &spawn.worktree);
    let id = spawn.id;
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
    pub(super) session: Box<dyn Session>,
    pub(super) out: Publisher,
    pub(super) gate: Gate,
    /// It lets its Harness go once no turn runs (`Command::Retire`).
    retiring: bool,
    /// Its process doesn't know the model the Session was moved to (ADR 0327):
    /// the next message goes to a new one.
    outdated: bool,
    /// The queued message a new process starts with, once this one has ended.
    handing_over: Option<PromptId>,
    /// What the user's last Stop still refuses (ADR 0247).
    pub(super) stop_hold: StopHold,
    /// The queued prompts sent while a run the Stop ends was under way,
    /// which go once it has ended.
    after_stop: VecDeque<(PromptId, Option<ContinueBy>)>,
    /// A queued message is waiting for update admission to reopen.
    drain_on_update: bool,
    /// The prompt id of the claimed message or queued row being delivered;
    /// only it may brief and commit its Concierge claim.
    delivering: Option<PromptId>,
    /// Whether this process still has to be told the shared memory's index.
    pub(super) memory: crate::memory::prompt::Index,
}

/// Everything the actor keeps but its Harness session and its gate.
pub(super) struct Publisher {
    pub(super) shared: Arc<Shared>,
    pub(super) id: SessionId,
    pub(super) workspace: WorkspaceId,
    pub(super) harness: HarnessId,
    /// The launch of this process gave Pi its tools ([`Spawn::pi_wired`]).
    pi_wired: bool,
    /// When this process was started ([`Spawn::since`]).
    since: Instant,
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
    /// A newer process takes the next message ([`Actor::outdated`]).
    Outdated,
    /// Its tab was closed (phase 12's `close_tab`): at once, answered
    /// through `done`, or once its turn ended.
    Finished(Option<oneshot::Sender<bool>>),
}

impl Actor {
    /// Runs the Session until its commands or Harness end, then reaps the process.
    /// The select can cancel a read safely: the Harness only yields an event when it is ready.
    /// A grace-settled Codex Result ends the stream before another command can start a turn.
    /// A message an outdated process turns away is let go of only after the
    /// actor has: its sender then starts the new process and sends it again
    /// (`open::deliver`).
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        let (shared, id) = (Arc::clone(&self.out.shared), self.out.id);
        let mut updates = self.out.shared.updates.subscribe();
        let mut turned_away = None;
        let ending = loop {
            let mut grace_result = false;
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Close { done }) => break Ending::Closed(done),
                    Some(Command::Restart { done }) => break Ending::Restarted(done),
                    Some(Command::CloseWhenIdle { done }) if !self.out.turn_open => {
                        break Ending::Finished(Some(done));
                    }
                    Some(message @ (Command::Send { .. } | Command::SendQueued { .. }))
                        if self.outdated && !self.turn_running() =>
                    {
                        turned_away = Some(message);
                        break Ending::Outdated;
                    }
                    Some(command) => self.command(command).await,
                    None => break Ending::Dropped,
                },
                event = self.session.next_event() => match event {
                    Some(event) => {
                        grace_result = matches!(&event, Event::Result(_))
                            && self.session.retired();
                        self.event(event).await;
                    }
                    None => break Ending::Exited { after_grace: false },
                },
                Ok(()) = updates.changed(), if self.drain_on_update => self.drain().await,
                () = wait_until(self.status.deadline()) => self.silence_expired(),
                () = wait_until(self.activity.deadline) => self.publish_activity(),
                () = wait_until(self.activity.clear_deadline) => self.expire_pending_clear(),
                () = wait_until(self.activity.stop_deadline()) => self.settle_background_stops(),
                () = wait_until(self.gate.next_deadline()) => self.refuse_unanswered().await,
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
            if self.handing_over.is_some() {
                break Ending::Outdated;
            }
        };
        let next = self.handing_over;
        self.finish(ending).await;
        drop(commands);
        drop(turned_away);
        if let Some(next) = next {
            hand_over(&shared, id, next);
        }
    }
}

/// Sends the message queued as `next` in `session` to a new process, now that
/// the outdated one has ended. One that can't be sent holds the queue, as a
/// failed message does.
fn hand_over(shared: &Arc<Shared>, session: SessionId, next: PromptId) {
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let Err(failure) = followup::send_now(&shared, session, next).await else {
            return;
        };
        tracing::warn!(%session, ?failure, "couldn't send a queued message to a new process");
        if let Err(failure) = followup::set_parked(&shared, Some(session), true) {
            tracing::warn!(%session, ?failure, "couldn't hold a Session's queue");
        }
        if let Some(feed) = shared.live.hub.session(session) {
            followup::publish(&shared, &feed);
        }
    });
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
                claim,
                done,
            } => {
                self.send_command(message, (how, prompt_id), (armed, claim), done)
                    .await;
            }
            Command::CheckPlanTool { done } => {
                let _gone = done.send(self.check_plan_tool().await);
            }
            Command::SendQueued { prompt_id, done } => {
                let _gone = done.send(self.queued_message(prompt_id).await);
            }
            Command::ContinueAt { action, done } => {
                let _gone = done.send(self.change_reset(action));
            }
            Command::Activity(command) => self.activity_command(command).await,
            Command::Interrupt { done } => {
                let _gone = done.send(self.stop().await);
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
            command @ (Command::Model { .. }
            | Command::Thinking { .. }
            | Command::MarkRead { .. }
            | Command::Drain
            | Command::RefreshConnectors { .. }
            | Command::Record { .. }
            | Command::Brief { .. }
            | Command::Retire { .. }
            | Command::CloseWhenIdle { .. }
            | Command::Ask { .. }
            | Command::Unask { .. }
            | Command::Confirming
            | Command::Close { .. }
            | Command::Restart { .. }) => self.session_command(command).await,
        }
    }

    /// Dispatches a Session command after the prompt and turn replies are routed.
    /// The caller handles termination and turn commands.
    async fn session_command(&mut self, command: Command) {
        match command {
            Command::Model { model, done } => {
                let set = self.session.set_model(model.as_deref()).await;
                self.outdated = self.refused_as_unknown(model.as_deref(), &set);
                let set = if self.outdated { Ok(()) } else { set };
                let _gone = done.send(self.out.changed(SessionSetting::Model, set));
            }
            Command::Thinking { level, done } => {
                let set = if self.outdated {
                    Ok(())
                } else {
                    self.session.set_thinking_level(level).await
                };
                let _gone = done.send(self.out.changed(SessionSetting::ThinkingLevel, set));
            }
            Command::MarkRead { done } => {
                let _gone = done.send(self.out.mark_read());
            }
            Command::Drain => {
                let waiting = self
                    .first_queued_id()
                    .filter(|_| self.stop_hold.winding_down());
                match waiting {
                    Some(id) => self.send_queued_after_run(id, None),
                    None => self.drain().await,
                }
            }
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
            _ => {}
        }
    }

    /// Handles a prompt command and replies to its sender, deferring a goal
    /// clear with its prompt id while a turn is active. One sent again under
    /// its id is answered before that ([`Actor::sent_before`]), so it neither
    /// interrupts nor runs twice. A `claim` is committed when the message
    /// reaches the Harness, whether or not its sender still waits.
    async fn send_command(
        &mut self,
        message: Message,
        (how, prompt_id): (SendHow, Option<PromptId>),
        (armed, claim): (Option<continue_at::Armed>, Option<Claim>),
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
        let before = prompt_id.and_then(|id| self.sent_before(id).transpose());
        if let Some(result) = before {
            let _gone = done.send(result);
        } else if activity::goal_args(&message) == Some("clear") && self.should_defer_clear() {
            let Some(admitted) = self.out.shared.updates.admit() else {
                let _gone = done.send(Err(Failure::UpdateInProgress));
                return;
            };
            self.defer_clear(activity::ClearReply::Prompt(prompt_id, done, admitted))
                .await;
        } else {
            let result = self.claimed_message(message, how, prompt_id, claim).await;
            let _gone = done.send(result);
        }
    }

    /// Sends `message` as [`Actor::message`] does, holding a Concierge
    /// Task's `claim`, when there is one, under the message's prompt id
    /// until it reaches the Harness: at once, or when the queue delivers its
    /// row. A refused one changes nothing.
    async fn claimed_message(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        claim: Option<Claim>,
    ) -> Result<Disposition, Failure> {
        let Some(claim) = claim else {
            self.delivering = None;
            return self.message(message, how, prompt_id, None).await;
        };
        let prompt_id = prompt_id.unwrap_or_else(|| PromptId::from_uuid(uuid::Uuid::now_v7()));
        let shared = Arc::clone(&self.out.shared);
        let session = self.out.id;
        shared
            .control
            .bridge
            .started
            .hold(session, prompt_id, claim);
        self.delivering = Some(prompt_id);
        let accepted = self.message(message, how, Some(prompt_id), None).await;
        if accepted.is_err() {
            shared.control.bridge.started.release(session, prompt_id);
        }
        accepted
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
        if self.held_by_stop(&event).await {
            if matches!(event, Event::Result(_)) {
                self.send_deferred().await;
            }
            return;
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
    /// A state that ends a turn settles its reset before it is published. A
    /// main thread's tool result marks a Steer delivered, since the Harness
    /// hands it to the model with one (phase 12's §3.10).
    async fn apply(&mut self, change: Change) {
        let hub = &self.out.shared.live.hub;
        match change {
            Change::Begin { block, kind } => self.out.feed.begin(hub, block, kind),
            Change::Append { block, text } => self.out.feed.append(hub, block, &text),
            Change::State(state) => {
                self.out.state = state;
                if state != SessionState::Running && !self.gate.closing {
                    self.out.reset_after_turn();
                }
                self.out.feed.set_state(hub, self.gate.state(state));
            }
            Change::Entry {
                kind,
                parent_call,
                completes,
            } => {
                if parent_call.is_none() && matches!(kind, EntryKind::ToolResult { .. }) {
                    conversation::delivered(&self.out.shared, self.out.id);
                }
                self.out.add(kind, parent_call, completes).await;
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

    /// Whether the Harness refused `model` in `set` only because its process is
    /// older than the model: the process never listed it, and the Harness
    /// offers it now.
    fn refused_as_unknown(&self, model: Option<&str>, set: &Result<(), SessionError>) -> bool {
        let Some(model) = model.filter(|_| matches!(set, Err(SessionError::Refused(_)))) else {
            return false;
        };
        let known = &self.session.options().models;
        let offered = self.out.shared.sessions.harnesses.models(self.out.harness);
        known.iter().all(|known| known.value != model)
            && offered.iter().any(|offered| offered.id == model)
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
        if harnesses.offered(self.out.harness, options, self.out.since) {
            self.out.shared.live.hub.models_changed();
        }
        let models = harnesses.models(self.out.harness);
        let commands = super::factory::merge(super::harnesses::commands(options));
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
    /// message starts, unless the turn failed, which holds the queue, or the
    /// user stopped it and has sent nothing since. What the user sent while
    /// a stopped run was ending goes first.
    /// Records the failed turn so an immediately following EOF preserves it.
    /// Conversation waits and the Child worktree row see the finish before
    /// the next queued turn. Closing or retiring stops before taking any work.
    async fn turn_ended(&mut self) {
        self.out.turn_open = false;
        self.out.failed_turn =
            matches!(self.out.state, SessionState::Failed { .. }).then_some(self.out.turn);
        let end = self.turn_end();
        self.out.close_turn(end);
        conversation::delivered(&self.out.shared, self.out.id);
        self.out.feed.end_turn();
        crate::workspaces::children::turn_ended(&self.out.shared, self.out.id);
        self.turn_over().await;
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
            || self.session.retired()
            || self.start_pending_clear().await
        {
            return;
        }
        if matches!(self.out.state, SessionState::Failed { .. }) {
            self.hold_queue();
        } else {
            self.send_deferred().await;
            if !self.stop_hold.holds() {
                self.drain().await;
            }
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
    /// Captures this Publisher's exact turn boundary, once, and tells the
    /// Concierge Task behind the Session how the turn ended: `end`.
    pub(super) fn close_turn(&self, end: TurnEnd) {
        self.shared.control.policy.clear_root_calls(self.id);
        let closed = conversation::turn_closed(&self.shared, self.id, self.turn, self.seq);
        if let Some(closed) = closed {
            bridge::ended(&self.shared, self.workspace, self.id, &closed, end);
        }
    }

    /// The Workspace's Permission mode now.
    pub(super) fn mode(&self) -> PermissionMode {
        let records = self.shared.state.records();
        records
            .workspaces
            .get(&self.workspace)
            .map(|entry| super::mode_of(&self.shared, &records, entry))
            .unwrap_or_default()
    }

    /// An entry of the turn that runs, ending no live block.
    pub(super) async fn record(&mut self, kind: EntryKind, parent_call: Option<String>) {
        self.add(kind, parent_call, None).await;
    }

    /// Adds an entry of the turn that runs, `kind` under `parent_call`,
    /// ending live block `completes`: encoded once, queued for the store,
    /// published, and counted unread unless it is the user's own prompt;
    /// nothing when the Session doesn't record `kind` (`sessions::records`).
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
