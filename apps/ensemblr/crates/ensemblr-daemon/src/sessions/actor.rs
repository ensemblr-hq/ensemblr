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
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_core::message::Message;
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_harness::{
    Background, Delta, Event, PartialMessage, Session, SessionError, StreamEvent,
};
use ensemblr_protocol::{Failure, QuestionAnswer, SessionState, SlashCommandInfo};
use tokio::sync::{mpsc, oneshot};

use super::approvals::Gate;
use super::harness::HarnessSession;
use super::normalize::{Change, Normalizer};
use super::{Position, Running, followup};
use crate::hub::sessions::SessionFeed;
use crate::metrics::add;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;
use crate::workspaces;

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
        done: Reply<Disposition>,
    },
    /// Stop the turn it runs, and hold its queue.
    Interrupt { done: Reply<()> },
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
    let gate = Gate::load(shared, spawn.id, &spawn.worktree);
    let state = feed.summary().state;
    let out = Publisher {
        shared: Arc::clone(shared),
        id: spawn.id,
        workspace: spawn.workspace,
        harness: spawn.harness,
        feed,
        normalizer: Normalizer::default(),
        changes: Vec::new(),
        seq: spawn.position.seq,
        turn: spawn.position.turn,
        turn_open: false,
        state,
        resumable: spawn.resumable,
        unkept: Vec::new(),
        costed: false,
    };
    let actor = Actor { session, out, gate };
    actor.detail(spawn.can_branch);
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
    pub(super) session: HarnessSession,
    pub(super) out: Publisher,
    pub(super) gate: Gate,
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
    seq: u64,
    /// The turn entries belong to now.
    turn: u32,
    /// A turn was started and hasn't ended.
    pub(super) turn_open: bool,
    /// The state the Harness's events put the Session in; a pending
    /// request shows over it.
    pub(super) state: SessionState,
    /// `SessionResumable` is recorded.
    resumable: bool,
    /// The prompts sent since the Harness last replayed one, oldest first:
    /// a branch at the first of them forks at the replay's point.
    unkept: Vec<u64>,
    /// This Harness process has reported a cost.
    costed: bool,
}

/// What a prompt's turn started with (phase 11).
struct Started {
    /// The Session's linked directories.
    linked: Vec<PathBuf>,
    /// The turn's checkpoint, if one was taken.
    checkpoint: Option<TurnId>,
}

/// Why the actor's loop ended.
enum Ending {
    /// The Harness exited.
    Exited,
    /// The daemon closed the Session.
    Closed(oneshot::Sender<()>),
    /// The daemon let go of it.
    Dropped,
}

impl Actor {
    async fn run(mut self, mut commands: mpsc::Receiver<Command>) {
        let ending = loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Close { done }) => break Ending::Closed(done),
                    Some(command) => self.command(command).await,
                    None => break Ending::Dropped,
                },
                // Cancel safe: an event leaves the session only when it is
                // returned.
                event = self.session.next_event() => match event {
                    Some(event) => self.event(event).await,
                    None => break Ending::Exited,
                },
            }
        };
        let Self {
            session, mut out, ..
        } = self;
        let stopped = session.stop().await;
        match ending {
            Ending::Exited => {
                let exit = match stopped {
                    Ok(exit) => {
                        tracing::warn!(session = %out.id, code = ?exit.code, stderr = %exit.stderr, "a Harness exited");
                        exit.code
                    }
                    Err(error) => {
                        tracing::warn!(session = %out.id, %error, "a Harness exited, and stopping it failed");
                        None
                    }
                };
                out.exited(exit).await;
            }
            Ending::Closed(done) => {
                out.ended();
                let _gone = done.send(());
            }
            Ending::Dropped => out.ended(),
        }
    }

    async fn command(&mut self, command: Command) {
        match command {
            Command::Send { message, how, done } => {
                let _gone = done.send(self.message(message, how).await);
            }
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
                let _gone = done.send(self.out.changed(set));
            }
            Command::Thinking { level, done } => {
                let set = self.session.set_thinking_level(level).await;
                let _gone = done.send(self.out.changed(set));
            }
            Command::MarkRead { done } => {
                let _gone = done.send(self.out.mark_read());
            }
            Command::Drain => self.drain().await,
            Command::Record { entries, done } => {
                self.record_entries(entries).await;
                let _gone = done.send(Ok(()));
            }
            // `run` takes it.
            Command::Close { done } => {
                let _gone = done.send(());
            }
        }
    }

    /// The user's message, as the follow-up behaviour says, unless `how`
    /// asks otherwise.
    async fn message(&mut self, message: Message, how: SendHow) -> Result<Disposition, Failure> {
        let mode = self.out.shared.state.user_config().follow_up;
        match on_message(self.out.turn_open, mode, how) {
            Disposition::Start => {
                self.start_turn(message).await?;
                Ok(Disposition::Start)
            }
            Disposition::Steer => self.steer(message).await,
            Disposition::Queue => {
                self.out.enqueue(&message)?;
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
    async fn start_turn(&mut self, message: Message) -> Result<(), Failure> {
        self.out.turn += 1;
        self.out.turn_open = true;
        let turn = TurnId::from_uuid(uuid::Uuid::now_v7());
        let (shared, workspace, id) = (
            Arc::clone(&self.out.shared),
            self.out.workspace,
            self.out.id,
        );
        let checkpoint = crate::checkpoints::capture(&shared, workspace, id, turn).await;
        let preamble = super::modes::preamble(&shared, id);
        let text = ensemblr_policy::brief::compose_turn(preamble.as_deref(), &message.compose());
        let sent = self.session.send_user_message(&text).await;
        let started = Started {
            linked: crate::links::dirs(&shared, id),
            checkpoint: checkpoint.as_ref().ok().copied().flatten(),
        };
        self.out.prompt(message, false, started).await;
        if let Err(problem) = checkpoint {
            let notice = SessionNotice::CheckpointFailed { problem };
            self.out.record(EntryKind::Notice { notice }, None).await;
        }
        if let Err(error) = sent {
            tracing::warn!(session = %self.out.id, %error, "couldn't send a Session a message");
            self.out.turn_open = false;
            self.out.park();
            return Err(Failure::SessionNotRunning {
                session: self.out.id,
            });
        }
        Ok(())
    }

    /// Sends `message` into the turn that runs. A Harness that can't take
    /// it now (Codex in a turn it can't steer) gets it as the next turn,
    /// with a notice that says so.
    async fn steer(&mut self, message: Message) -> Result<Disposition, Failure> {
        match self.session.steer(&message.compose()).await {
            Ok(()) => {
                let started = Started {
                    linked: crate::links::dirs(&self.out.shared, self.out.id),
                    checkpoint: None,
                };
                self.out.prompt(message, true, started).await;
                Ok(Disposition::Steer)
            }
            Err(SessionError::Refused(reason)) => {
                tracing::info!(session = %self.out.id, %reason, "a Steer went into the queue");
                self.out.enqueue(&message)?;
                let notice = SessionNotice::SteerQueued;
                self.out.record(EntryKind::Notice { notice }, None).await;
                Ok(Disposition::Queue)
            }
            Err(error) => {
                tracing::warn!(session = %self.out.id, %error, "couldn't steer a Session");
                Err(Failure::SessionNotRunning {
                    session: self.out.id,
                })
            }
        }
    }

    /// Stops the turn that runs, if one does, and holds the queue.
    async fn interrupt(&mut self) -> Result<(), Failure> {
        self.out.park();
        if !self.out.turn_open {
            return Ok(());
        }
        self.out.normalizer.interrupting();
        self.session.interrupt().await.map_err(|error| {
            tracing::warn!(session = %self.out.id, %error, "couldn't interrupt a Session");
            Failure::SessionNotRunning {
                session: self.out.id,
            }
        })
    }

    /// Starts the next queued message, if no turn runs and the queue isn't
    /// held.
    async fn drain(&mut self) {
        let waiting = self
            .out
            .feed
            .detail()
            .queue
            .first()
            .is_some_and(|next| !next.parked);
        if self.out.turn_open || !waiting {
            return;
        }
        match followup::take_next(&self.out.shared, self.out.id) {
            Ok(Some(message)) => {
                self.out.publish_queue();
                let _failed = self.start_turn(message).await;
            }
            Ok(None) => {}
            Err(failure) => {
                tracing::warn!(session = %self.out.id, ?failure, "couldn't read a Session's queue");
            }
        }
    }

    async fn event(&mut self, event: Event) {
        let metrics = &self.out.shared.metrics;
        add(&metrics.events_in, 1);
        if is_delta(&event) {
            add(&metrics.deltas_in, 1);
        }
        match event {
            Event::PermissionRequest(request) => self.permission(request).await,
            Event::ToolGate(request) => self.tool_gate(request).await,
            Event::Question(question) => self.question(question).await,
            Event::PermissionCancelled(request) => self.withdrawn(&request).await,
            event => {
                if let Event::Background(Background::Started(started)) = &event {
                    self.gate.subagent(started);
                }
                let ends_turn = matches!(event, Event::Result(_));
                let mut changes = std::mem::take(&mut self.out.changes);
                self.out.normalizer.normalize(event, &mut changes);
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
            } => self.out.entry(kind, parent_call, completes).await,
            Change::Kept { branch_point } => self.out.kept(branch_point),
            Change::Tail { point } => self.out.tail(&point),
            Change::Usage {
                context,
                cost_micros,
                plan,
            } => {
                let first = cost_micros.is_some() && !std::mem::replace(&mut self.out.costed, true);
                self.out.feed.update_summary(hub, |summary| {
                    if context.is_some() {
                        summary.context = context;
                    }
                    if let Some(cost) = cost_micros {
                        summary.cost_micros = Some(cost_after(summary.cost_micros, cost, first));
                    }
                    if plan.is_some() {
                        summary.plan = plan;
                    }
                });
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
        &self,
        tools: Option<Vec<String>>,
        mcp_servers: Option<Vec<ensemblr_protocol::McpServerInfo>>,
    ) {
        let harnesses = &self.out.shared.sessions.harnesses;
        let options = self.session.options();
        harnesses.offered(self.out.harness, options);
        let models = harnesses.models(self.out.harness);
        let commands: Vec<_> = options
            .commands
            .iter()
            .map(|command| SlashCommandInfo {
                name: command.name.clone(),
                description: command.description.clone(),
            })
            .collect();
        self.out.feed.update_detail(|detail| {
            detail.models = models;
            detail.commands = commands;
            if tools.is_some() {
                detail.tools = tools;
            }
            if mcp_servers.is_some() {
                detail.mcp_servers = mcp_servers;
            }
        });
    }

    /// The turn ended: requests that died with it go, and the queue's next
    /// message starts, unless the turn failed, which holds the queue.
    async fn turn_ended(&mut self) {
        self.out.turn_open = false;
        self.out.feed.end_turn();
        self.turn_over().await;
        if matches!(self.out.feed.summary().state, SessionState::Failed { .. }) {
            self.out.park();
        } else {
            self.drain().await;
        }
    }

    /// The Session's detail as it starts: what its Harness offers, its
    /// Workspace's mode, its queue.
    fn detail(&self, can_branch: bool) {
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
        };
        self.record(kind, None).await;
        self.unkept.push(self.seq);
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
    /// counted unread unless it is the user's own prompt.
    async fn add(&mut self, kind: EntryKind, parent_call: Option<String>, completes: Option<u32>) {
        self.seq += 1;
        let entry = TimelineEntry {
            seq: TimelineSeq(self.seq),
            turn: self.turn,
            at: chrono::Utc::now().timestamp_millis(),
            parent_call,
            kind,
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

    /// The Harness kept a prompt it replayed: the Session resumes from now
    /// on, and a branch at the first prompt since the last replay forks at
    /// `branch_point`.
    fn kept(&mut self, branch_point: Option<String>) {
        let branch_point = branch_point.or_else(|| self.last_tail());
        let prompts = std::mem::take(&mut self.unkept);
        let point = prompts.first().copied().zip(branch_point);
        let first = !std::mem::replace(&mut self.resumable, true);
        let id = self.id;
        let stored = if !first && point.is_none() {
            Ok(())
        } else if first {
            let event = WorkspaceEvent::SessionResumable { session: id };
            workspaces::record(&self.shared, self.workspace, &event, |sql| {
                super::branch::put_point(sql, id, point.as_ref())
            })
        } else {
            self.shared
                .state
                .store()
                .local(|sql| super::branch::put_point(sql, id, point.as_ref()))
                .map_err(|error| workspaces::internal(&error))
        };
        if let Err(failure) = stored {
            tracing::warn!(session = %id, ?failure, "couldn't record that a Harness kept a prompt");
        }
    }

    /// Keeps where the conversation stood when a turn ended.
    fn tail(&self, point: &str) {
        let tail = (super::branch::TAIL, point.to_owned());
        let stored = self
            .shared
            .state
            .store()
            .local(|sql| super::branch::put_point(sql, self.id, Some(&tail)));
        if let Err(error) = stored {
            tracing::warn!(session = %self.id, %error, "couldn't keep where a turn ended");
        }
    }

    /// Where the conversation stood when the last turn ended, as kept.
    fn last_tail(&self) -> Option<String> {
        let read = self
            .shared
            .state
            .store()
            .read(|sql| super::branch::tail(sql, self.id));
        read.unwrap_or_else(|error| {
            tracing::warn!(session = %self.id, %error, "couldn't read where a turn ended");
            None
        })
    }

    /// Puts `message` at the end of the queue.
    fn enqueue(&self, message: &Message) -> Result<(), Failure> {
        followup::push(&self.shared, self.id, message)?;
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

    /// What the Harness said to a model or level change.
    fn changed(&self, set: Result<(), SessionError>) -> Result<(), Failure> {
        set.map_err(|error| {
            tracing::warn!(session = %self.id, %error, "a Harness refused a change");
            Failure::SessionNotRunning { session: self.id }
        })
    }

    /// The Harness exited, with `exit` if it said: the turn fails as a
    /// crash, and the queue is held.
    async fn exited(&mut self, exit: Option<i32>) {
        let failure = TurnFailure::Crash { exit };
        self.record(EntryKind::Failure { failure }, None).await;
        self.feed.end_turn();
        self.feed
            .set_state(&self.shared.live.hub, SessionState::Failed { failure });
        self.park();
        self.ended();
    }

    /// The actor is done: it isn't running any more, and its timeline's
    /// end is kept for the next start.
    fn ended(&self) {
        let position = Position {
            seq: self.seq,
            turn: self.turn,
        };
        self.shared.sessions.ended(self.id, position, &self.shared);
    }
}

/// A Session's cost after its Harness reported `reported` more, given it
/// had `known`. A Harness process starts counting from nothing, so the
/// first cost a new process reports (`first`) is its whole total: for
/// Claude Code, whose total survives a resume, that holds what the
/// Session cost before, which counts once. A first report below what is
/// known is a process that counts only itself, and adds.
fn cost_after(known: Option<u64>, reported: u64, first: bool) -> u64 {
    let known = known.unwrap_or(0);
    if first && reported >= known {
        reported
    } else {
        known.saturating_add(reported)
    }
}

/// Whether `event` is a text, thinking or tool-input delta.
const fn is_delta(event: &Event) -> bool {
    matches!(
        event,
        Event::Partial(PartialMessage {
            event: StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. } | Delta::Thinking { .. } | Delta::InputJson { .. },
                ..
            },
            ..
        })
    )
}

#[cfg(test)]
mod tests {
    use super::cost_after;

    #[test]
    fn a_new_processs_first_cost_counts_what_it_holds_once() {
        // Claude Code resumed: its first total holds the 300 the Session cost.
        assert_eq!(cost_after(Some(300), 450, true), 450);
        // Then each turn adds.
        assert_eq!(cost_after(Some(450), 20, false), 470);
        // A process that counts only itself adds from the start.
        assert_eq!(cost_after(Some(300), 40, true), 340);
        assert_eq!(cost_after(None, 40, true), 40);
    }
}
