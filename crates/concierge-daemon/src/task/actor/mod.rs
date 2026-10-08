//! The actor behind one Task.
//!
//! [`Actor::run`] takes commands and what `claude` says, one at a time. The
//! methods live by what they handle: `commands` answers clients, `folders`
//! changes the Folders, `session` starts and stops `claude`, `events` reads
//! what it says, and `state` records it and tells subscribers.

mod commands;
mod events;
mod folders;
mod session;
mod state;

use std::error::Error;
use std::future::pending;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use concierge_claude::{CliSession, Event as ClaudeEvent, PermissionRequestId, Session};
use concierge_core::{ActionKind, RunId, Task};
use concierge_protocol::{EntryId, PermissionPrompt, TaskStatus};
use concierge_sandbox::Prepared;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use super::outputs::Outputs;
use super::{Command, TaskHandle};
use crate::computer_use::launch::Registration;
use crate::connection::Subscriber;
use crate::registry::Shared;

/// Where a Task stands when its actor starts.
#[derive(Debug)]
pub(crate) struct Initial {
    pub(crate) task: Task,
    pub(crate) title: Option<String>,
    pub(crate) archived: bool,
    pub(crate) created: u64,
    pub(crate) last_activity: u64,
    /// The newest entry in its history.
    pub(crate) last_entry: Option<EntryId>,
    /// Whether its Claude Code session has had a message, so the next
    /// `claude` resumes it instead of starting it.
    pub(crate) resume: bool,
    /// The Run the Task is, until its first turn ends.
    pub(crate) run: Option<RunId>,
    /// A `claude` that was already running when the Task was created, in
    /// place of the one its first message would start (ADR 0023).
    pub(crate) warm: Option<Warm>,
}

/// A `claude` started ahead of its Task: the Task's session and where it
/// runs, and nothing else, because only a Chat at Full access without
/// Grants gets one.
#[derive(Debug)]
pub(crate) struct Warm {
    pub(crate) session: CliSession,
    pub(crate) working_directory: PathBuf,
    /// How long the Task keeps the `claude` without a message. A Chat
    /// opened and abandoned would otherwise hold a process until the
    /// daemon stops.
    pub(crate) unused_after: Duration,
}

/// Starts the actor for a Task.
pub(crate) fn spawn(shared: Arc<Shared>, initial: Initial) -> TaskHandle {
    let (commands, received) = mpsc::unbounded_channel();
    let outputs = Outputs::new(shared.layout.scratch(initial.task.id()));
    let (session, working_directory, unused_until) = match initial.warm {
        Some(warm) => (
            Slot::Running(Box::new(warm.session)),
            Some(warm.working_directory),
            Some(Instant::now() + warm.unused_after),
        ),
        None => (Slot::Stopped, None, None),
    };
    let actor = Actor {
        shared,
        task: initial.task,
        title: initial.title,
        archived: initial.archived,
        created: initial.created,
        last_activity: initial.last_activity,
        last_entry: initial.last_entry,
        resume: initial.resume,
        run: initial.run,
        status: TaskStatus::Idle,
        session,
        working_directory,
        unused_until,
        sandbox: None,
        computer_use: None,
        failed_servers: Vec::new(),
        stale: false,
        outputs,
        queued: Vec::new(),
        turn: Turn::default(),
        partial: String::new(),
        prompts: Vec::new(),
        subscribers: Vec::new(),
    };
    tokio::spawn(actor.run(received));
    TaskHandle { commands }
}

/// The Task's `claude`.
#[derive(Debug)]
enum Slot {
    /// None runs.
    Stopped,
    /// One is starting; its session, or why it couldn't start, arrives here.
    Starting(Starting),
    /// One runs. Boxed: a session is large and a Task spends most of its
    /// life without one.
    Running(Box<CliSession>),
}

/// A `claude` that is starting in the background.
#[derive(Debug)]
struct Starting {
    receiver: oneshot::Receiver<Result<Started, String>>,
    task: JoinHandle<()>,
}

impl Drop for Starting {
    /// A start nobody waits for any more ends here, so it can't leave a
    /// second `claude` on the same session. Dropping its future drops the
    /// session and the sandbox it was preparing.
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// What the session has to say next.
enum Signal {
    Started(Result<Started, String>),
    Event(Option<ClaudeEvent>),
}

/// A `claude` that started, where it runs, and the sandbox it runs in
/// below Full access.
#[derive(Debug)]
struct Started {
    /// Boxed, as [`Slot::Running`] keeps it.
    session: Box<CliSession>,
    working_directory: PathBuf,
    sandbox: Option<Prepared>,
    computer_use: Option<Registration>,
    notices: Vec<String>,
}

/// The turn Claude is on, and the messages it hasn't taken yet.
///
/// Claude merges messages written while a turn runs into its next turn and
/// answers them with one result, so results can't be counted against
/// messages. Instead `claude` replays what it takes from stdin, and a
/// replay acknowledges every message written before it.
#[derive(Debug, Default)]
struct Turn {
    /// Messages written to `claude` that no replay has acknowledged yet.
    waiting: u32,
    /// Claude took a message, by its turn's `Init` or a replay, and the
    /// turn's result hasn't arrived yet.
    started: bool,
    /// A client interrupted it, so its end is an interruption.
    interrupting: bool,
}

impl Turn {
    /// Whether Claude is working on a turn, or has messages to start one.
    const fn is_running(&self) -> bool {
        self.waiting > 0 || self.started
    }
}

/// A permission request waiting for a client.
#[derive(Debug)]
struct Waiting {
    id: PermissionRequestId,
    /// What the call does, for when the Approval mode changes.
    kind: ActionKind,
    prompt: PermissionPrompt,
}

#[derive(Debug)]
struct Actor {
    shared: Arc<Shared>,
    task: Task,
    title: Option<String>,
    archived: bool,
    created: u64,
    last_activity: u64,
    last_entry: Option<EntryId>,
    resume: bool,
    /// The Run this Task is, until its first turn ends and the Run's
    /// outcome is recorded.
    run: Option<RunId>,
    status: TaskStatus,
    session: Slot,
    /// Where the running `claude` runs, for a file tool's relative path.
    working_directory: Option<PathBuf>,
    /// When a `claude` taken from the warm spare is let go if the Task has
    /// had no message by then.
    unused_until: Option<Instant>,
    /// The sandbox the running `claude` is in, and the proxy it reaches
    /// the network through. Dropped once that `claude` has stopped.
    sandbox: Option<Prepared>,
    /// The token of the running `claude`'s Computer use server. Dropped
    /// once that `claude` has stopped, which ends its session.
    computer_use: Option<Registration>,
    /// The MCP servers the running `claude` reported failed, each told to
    /// the user once.
    failed_servers: Vec<String>,
    /// The Folders changed since `claude` started, so it starts again
    /// before the next message.
    stale: bool,
    outputs: Outputs,
    /// Messages for a `claude` that is still starting.
    queued: Vec<String>,
    turn: Turn,
    /// The text of the answer being streamed.
    partial: String,
    prompts: Vec<Waiting>,
    subscribers: Vec<Subscriber>,
}
impl Actor {
    async fn run(mut self, mut commands: mpsc::UnboundedReceiver<Command>) {
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Stop { reply }) => {
                        self.stop_session().await;
                        // The caller may have given up waiting.
                        let _gone = reply.send(());
                        return;
                    }
                    Some(command) => self.handle(command).await,
                    None => break,
                },
                () = unused(self.unused_until) => self.release_unused().await,
                signal = next_signal(&mut self.session) => match signal {
                    Signal::Started(started) => self.started(started).await,
                    Signal::Event(Some(event)) => self.on_event(event).await,
                    Signal::Event(None) => self.exited().await,
                },
            }
        }
        self.stop_session().await;
    }

    async fn handle(&mut self, command: Command) {
        // A client that hung up before its answer doesn't need it.
        match command {
            Command::Send { text, reply } => {
                let _gone = reply.send(self.send(text).await);
            }
            Command::Interrupt { reply } => {
                let _gone = reply.send(self.interrupt().await);
            }
            Command::Answer {
                request,
                answer,
                reply,
            } => {
                let _gone = reply.send(self.answer(&request, answer).await);
            }
            Command::SetApprovalMode { mode, reply } => {
                let _gone = reply.send(self.set_approval_mode(mode).await);
            }
            Command::SetAccessLevel { level, reply } => {
                let _gone = reply.send(self.set_access_level(level).await);
            }
            Command::SetGrant {
                grant,
                enabled,
                reply,
            } => {
                let _gone = reply.send(self.set_grant(grant, enabled).await);
            }
            Command::Archive { reply } => {
                let _gone = reply.send(self.archive().await);
            }
            Command::Unarchive { reply } => {
                let _gone = reply.send(self.unarchive().await);
            }
            Command::AttachFolder { folder, reply } => {
                let _gone = reply.send(self.attach_folder(folder).await);
            }
            Command::DetachFolder { candidates, reply } => {
                let _gone = reply.send(self.detach_folder(&candidates).await);
            }
            Command::ComputerUseStopped { notice, reply } => {
                let _gone = reply.send(self.computer_use_stopped(notice).await);
            }
            Command::ProjectChanged { project } => self.project_changed(project),
            Command::Subscribe { subscriber, reply } => {
                self.subscribers.push(subscriber);
                let _gone = reply.send(Ok(self.state()));
            }
            Command::Unsubscribe {
                connection,
                subscription,
            } => self.unsubscribe(connection, subscription),
            // `run` handles it before it gets here.
            Command::Stop { reply } => {
                let _gone = reply.send(());
            }
        }
    }
}

/// Resolves at `deadline`, never without one. Cancel safe.
async fn unused(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => pending().await,
    }
}

/// What the session says next. Cancel safe, so the actor can wait on it
/// beside its commands.
async fn next_signal(slot: &mut Slot) -> Signal {
    match slot {
        Slot::Stopped => pending().await,
        Slot::Starting(starting) => Signal::Started(
            (&mut starting.receiver)
                .await
                .unwrap_or_else(|_| Err("Claude's start was abandoned.".to_owned())),
        ),
        Slot::Running(session) => Signal::Event(session.next_event().await),
    }
}

/// An error and its sources, one after the other.
fn describe(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}
