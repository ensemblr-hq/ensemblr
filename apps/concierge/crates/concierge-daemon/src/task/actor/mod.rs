//! The actor behind one Task.
//!
//! [`Actor::run`] takes commands and what `claude` says, one at a time. The
//! methods live by what they handle: `commands` answers clients, `folders`
//! changes the Folders, `filing` titles, pins and moves the Task,
//! `widening` decides whether a change to what it can do waits for the turn
//! or stops it, `session` starts `claude`, `ending` stops it, `events` reads
//! what it says, `gate` decides about the calls its hook asks about, `connectors`
//! asks it about its MCP servers, `subagents` follows the Subagents Claude
//! starts, `agents` runs the ones it starts on any Harness, `state` records it and tells subscribers, `cut_off` keeps
//! what a crash would cut off, and `remote` follows what the Account's other
//! Machines do in the Task: their events and their turns. `sending` takes
//! the user's messages in, `begin` prepares the turn one starts, `held` keeps
//! the ones that wait for another Machine's turn, and `lease` keeps this
//! Machine's lease on the turn (ADR 0077).

mod account;
mod agents;
mod answers;
mod approving;
mod begin;
mod bridge;
pub(crate) use bridge::bridge_admission;
pub(crate) use sending::archived;
mod commands;
mod connectors;
mod context_window;
mod cut_off;
mod ending;
mod events;
mod filing;
mod folders;
mod gate;
mod harness;
mod held;
mod lease;
mod model;
mod remote;
mod sealing;
mod sending;
mod session;
mod sharing;
mod state;
mod stop;
mod subagents;
mod thinking;
mod widening;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::future::pending;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use concierge_core::{AccessLevel, RunId, Task, ThinkingLevel};
use concierge_event::Hlc;
use concierge_protocol::{
    ClaudeOptions, EntryId, PermissionPrompt, QuestionPrompt, TaskStatus, WaitingChange,
};
use concierge_store::TaskSharing;
use ensemblr_claude::CliSession;
use ensemblr_harness::{
    Event as ClaudeEvent, PermissionRequestId, QuestionRequest, Session, StopHold, wait_until,
};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::outputs::Outputs;
use super::{AgentLine, Command, Gone, TaskHandle, stopped};
use crate::agents::Launched as AgentsLaunched;
use crate::computer_use::launch::Registration;
use crate::connection::Subscriber;
use crate::connectors::Launched;
use crate::ensemblr::{Attached, Link};
use crate::options;
use crate::registry::{Shared, unknown_task};
use crate::sync::turns::Lease;
use crate::task::Sandboxed;
use crate::task::launch::Given;
use crate::task::record::Senders;
use agents::{Agents, next_agent_signal};
use answers::Answers;
use begin::{Preparing, next_prepared};
use connectors::{McpStatus, next_mcp_status};
use context_window::ContextWindowMeter;
use cut_off::OpenCall;
use ensemblr_base::describe;
use filing::{Titling, next_title};
use gate::Allowance;
use held::Held;
use lease::{Parking, Uploads};
use remote::Reload;
use sending::Outgoing;
use sharing::Company;
use subagents::Subagents;

/// Where a Task stands when its actor starts.
#[derive(Debug)]
pub(crate) struct Initial {
    pub(crate) task: Task,
    pub(crate) title: Option<String>,
    pub(crate) archived: bool,
    /// Where it sits among the pinned Tasks, if it's pinned.
    pub(crate) pinned: Option<i64>,
    /// Where it sits among the unpinned Tasks of its list.
    pub(crate) place: i64,
    pub(crate) created: u64,
    pub(crate) last_activity: u64,
    /// The newest entry in its history.
    pub(crate) last_entry: Option<EntryId>,
    /// The reading of the history's clock at its newest event. Work the
    /// actor marks before it records anything began after it.
    pub(crate) last_at: Hlc,
    /// How far its conversation has got.
    pub(crate) conversation: Conversation,
    /// The Run the Task is, until its first turn ends.
    pub(crate) run: Option<RunId>,
    /// A `claude` that was already running when the Task was created, in
    /// place of the one its first message would start (ADR 0023).
    pub(crate) warm: Option<Warm>,
    /// What the user allowed to delete for the rest of the Task, on any
    /// Machine (ADR 0084).
    pub(crate) allowed_for_task: BTreeSet<String>,
    /// Who shares the Task with whom (ADR 0066).
    pub(crate) sharing: TaskSharing,
    /// Which Machines are another Account's.
    pub(crate) senders: Senders,
}

/// How far a Task's conversation has got, in the order it gets there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Conversation {
    /// Nothing went into it yet, so its Harness can still change
    /// (ADR 0088).
    NotStarted,
    /// A message went into it, or its Harness started a session, which
    /// fixes its Harness. The Harness hasn't kept a session to resume yet.
    Started,
    /// Its Harness kept the session: Claude Code from the first message
    /// written to it, Codex once it takes one (ADR 0087). The next session
    /// resumes it instead of starting it.
    Resumable,
}

/// A `claude` started ahead of its Task: the Task's session and where it
/// runs, and nothing else, because only a Chat at Full access without
/// Grants gets one.
#[derive(Debug)]
pub(crate) struct Warm {
    pub(crate) session: CliSession,
    pub(crate) working_directory: PathBuf,
    /// The model it was started with, `None` for the default.
    pub(crate) model: Option<String>,
    /// The thinking level it was started with, `None` for the default.
    pub(crate) effort: Option<ThinkingLevel>,
    /// What it was started with for its Connectors.
    pub(crate) connectors: Launched,
    /// What it can start agents with (ADR 0325).
    pub(crate) agents: AgentsLaunched,
    /// How long the Task keeps the `claude` without a message. A Chat
    /// opened and abandoned would otherwise hold a process until the
    /// daemon stops.
    pub(crate) unused_after: Duration,
}

/// Starts the actor for a Task.
pub(crate) fn spawn(shared: Arc<Shared>, initial: Initial) -> TaskHandle {
    let (commands, received) = mpsc::unbounded_channel();
    let gone = Gone {
        task: initial.task.id(),
        deleted: Arc::default(),
    };
    let actor = prepare_actor(
        shared,
        initial,
        commands.downgrade(),
        Arc::clone(&gone.deleted),
    );
    tokio::spawn(actor.run(received));
    TaskHandle { commands, gone }
}

/// Builds the actor for `initial` with `shared`, its command sender `me` and deletion flag.
/// A warm spare retains its launch options (ADR 0040). The initial status reflects another Machine's turn.
fn prepare_actor(
    shared: Arc<Shared>,
    initial: Initial,
    me: mpsc::WeakUnboundedSender<Command>,
    deleted: Arc<AtomicBool>,
) -> Actor {
    let outputs = Outputs::new(shared.layout.scratch(initial.task.id()));
    let own_options = initial.warm.as_ref().map(|warm| {
        options::with_defaults(
            options::from_session(warm.session.options()),
            &shared.offered_by(initial.task.harness()).models(),
        )
    });
    let launched_level = initial.warm.as_ref().map(|_| AccessLevel::FullAccess);
    let agents = agents_of(initial.warm.as_ref(), &me);
    let (session, working_directory, unused_until, launched_model, effort, connectors) =
        match initial.warm {
            Some(warm) => (
                Slot::Running(Box::new(warm.session)),
                Some(warm.working_directory),
                Some(Instant::now() + warm.unused_after),
                warm.model,
                warm.effort,
                warm.connectors,
            ),
            None => (Slot::Stopped, None, None, None, None, Launched::default()),
        };
    let offered = shared.offered_by(initial.task.harness()).watch();
    let status = shared
        .elsewhere(initial.task.id())
        .unwrap_or(TaskStatus::Idle);
    let idle_stop = shared.chat_idle;
    Actor {
        me,
        lease: None,
        parking: Arc::default(),
        next_epoch: 0,
        claiming: None,
        preparing: None,
        held_remote: Vec::new(),
        bridge_release_due: false,
        ensemblr_roots: shared.ensemblr.read_only_roots(&shared.ensemblr.link()),
        ensemblr_link: shared.ensemblr.subscribe(),
        ensemblr: None,
        ensemblr_restart: bridge::Restart::default(),
        held_retry: None,
        held_delivery: HeldDelivery::Idle,
        reload_due: None,
        finishing: Vec::new(),
        uploads: Arc::default(),
        deleted,
        offered,
        context_window: ContextWindowMeter::default(),
        options: own_options,
        shared,
        task: initial.task,
        title: initial.title,
        titling: Titling::Settled,
        archived: initial.archived,
        pinned: initial.pinned,
        place: initial.place,
        created: initial.created,
        last_activity: initial.last_activity,
        last_entry: initial.last_entry,
        conversation: initial.conversation,
        run: initial.run,
        status,
        session,
        working_directory,
        unused_until,
        idle_stop,
        launched_level,
        shared_memory: None,
        sandbox: None,
        computer_use: None,
        failed_servers: Vec::new(),
        connectors,
        folders: Vec::new(),
        mcp_status: McpStatus::default(),
        stale: Stale::default(),
        waiting_told: Vec::new(),
        launched_model,
        effort,
        outputs,
        queued: Vec::new(),
        stop_hold: StopHold::default(),
        turn: Turn::default(),
        subagents: Subagents::default(),
        agents: Agents::default(),
        agents_launched: agents,
        answers: Answers::default(),
        prompts: Vec::new(),
        allowances: HashMap::new(),
        allowed_for_task: initial.allowed_for_task,
        company: Company::new(initial.sharing, initial.senders),
        refused: HashSet::new(),
        questions: Vec::new(),
        subscribers: Vec::new(),
        open_calls: Vec::new(),
        last_at: initial.last_at,
        marked: false,
    }
}

/// What a `claude` taken from the `warm` spare starts agents with, its calls
/// sent to `me` from now on; nothing when the Task took none.
fn agents_of(warm: Option<&Warm>, me: &mpsc::WeakUnboundedSender<Command>) -> AgentsLaunched {
    let agents = warm.map(|warm| warm.agents.clone()).unwrap_or_default();
    if let Some(registration) = &agents.registration {
        registration.connect(AgentLine(me.clone()));
    }
    agents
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
    Running(Box<dyn Session>),
}

/// Whether an acknowledged delivery needs another try when admission reopens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldDelivery {
    Idle,
    WaitingForUpdate,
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
    Started(Box<Result<Started, String>>),
    Event(Box<Option<ClaudeEvent>>),
}

/// A `claude` that started, where it runs, and the sandbox it runs in
/// below Full access.
#[derive(Debug)]
struct Started {
    shared_memory: Option<String>,
    /// Boxed, as [`Slot::Running`] keeps it.
    session: Box<dyn Session>,
    working_directory: PathBuf,
    sandbox: Option<Sandboxed>,
    computer_use: Option<Registration>,
    ensemblr: Option<Box<Attached>>,
    /// What it was started with for starting agents.
    agents: AgentsLaunched,
    notices: Vec<String>,
    /// What it was started with for its Connectors.
    connectors: Launched,
    /// The Folders it was started with, as this Machine has them.
    folders: Vec<Given>,
    /// The model it was started with, `None` for the default.
    model: Option<String>,
    /// The thinking level it was started with, `None` for the default.
    effort: Option<ThinkingLevel>,
    /// The Access level it was started at.
    level: AccessLevel,
}

/// The turn Claude is on, and the messages it hasn't taken yet.
///
/// Claude merges messages written while a turn runs into its next turn and
/// answers them with one result, so results can't be counted against
/// messages. Instead `claude` replays what it takes from stdin, and a
/// replay acknowledges the messages it echoes and every one written
/// before them, but none written after. A local slash
/// command such as `/mcp` is the exception: Claude Code takes it without a
/// replay, and its result, which names the command, acknowledges it.
#[derive(Debug, Default)]
struct Turn {
    /// The snapshot prefix to remove from a replay before matching user text.
    memory_prefix: Option<String>,
    /// Messages written to `claude` that no replay has acknowledged yet,
    /// oldest first, as `claude` was given them. A `claude` that exits
    /// before it takes any of them hands them to the next one.
    unread: Vec<String>,
    /// The messages in `unread` went to a `claude` that exited without
    /// reading them already, so they go to no third: another such exit
    /// fails the turn.
    resent: bool,
    /// Claude took a message, by its turn's `Init` or a replay, and the
    /// turn's result hasn't arrived yet.
    started: bool,
    /// When a failed Result last settled, while no later message has been written.
    failed_result_at: Option<Instant>,
    /// A client interrupted it, so its end is an interruption.
    interrupting: bool,
    /// When `claude` is stopped if the interrupted turn hasn't ended by
    /// then. Set once `claude` takes the interrupt.
    stop_by: Option<Instant>,
    /// Messages sent after an interrupt, held until the interrupted turn
    /// ends, or until the `claude` stopped for not ending it is replaced.
    /// Written now, they would end with that turn or with its `claude`.
    held: Vec<String>,
}

impl Turn {
    /// Whether Claude is working on a turn, or has messages to start one.
    const fn is_running(&self) -> bool {
        !self.unread.is_empty() || self.started
    }

    /// Claude took every message written to it so far.
    fn all_read(&mut self) {
        self.unread.clear();
        self.resent = false;
    }

    /// Claude replayed `replayed`: it took the messages that make it up and
    /// every one written before them. A replay that matches none of them
    /// takes them all, as a replay did before the daemon kept their text.
    fn replayed(&mut self, replayed: &str) {
        let replayed = self
            .memory_prefix
            .as_deref()
            .and_then(|prefix| replayed.strip_prefix(prefix))
            .unwrap_or(replayed);
        let taken = taken_by(&self.unread, replayed).unwrap_or(self.unread.len());
        self.unread.drain(..taken);
        if self.unread.is_empty() {
            self.resent = false;
        }
    }
}

/// How many of the oldest `unread` messages a replay of `replayed` takes:
/// up to the oldest one it is, or the run of them it is made of when
/// Claude merged several into one turn. `None` when it matches neither.
fn taken_by(unread: &[String], replayed: &str) -> Option<usize> {
    if let Some(index) = unread.iter().position(|text| text == replayed) {
        return Some(index + 1);
    }
    let mut rest = replayed.trim_start();
    for (index, text) in unread.iter().enumerate() {
        rest = rest.strip_prefix(text.as_str())?.trim_start();
        if rest.is_empty() {
            return Some(index + 1);
        }
    }
    None
}

/// Why the Task's `claude` is out of date and starts again before the next
/// message.
#[derive(Debug, Default, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the independent stale causes can coexist and are cleared independently"
)]
struct Stale {
    /// Ensemblr's endpoint changed or its Task token expired. Messages for
    /// another turn wait for the fresh Harness, even while this one's
    /// current turn finishes.
    ensemblr: bool,
    /// What it starts with changed since it started: its Folders, or what
    /// its system prompt says, such as the Approval mode or its Project's
    /// name. A turn still running keeps what it has, and so does a message
    /// sent while it runs.
    settings: bool,
    /// It runs at another thinking level than the Task's and can't take
    /// the Task's while it runs: the Task went back to the default, or it
    /// didn't take a switch. Cleared when the Task's level is the one it
    /// runs at again before the next message. Otherwise like `settings`.
    effort: bool,
    /// It may be on another model than the Task's: it went back to the
    /// default from `--model`, or didn't take a switch. A message sent
    /// while a turn runs waits in `queued` for the one that starts once
    /// the turn ends.
    model: bool,
    /// The changes that widened what the Task can do since it started,
    /// oldest first: a Project it moved into, a higher Access level, a
    /// Grant switched on, Connectors opened up. The turn at work finishes
    /// without them, and so do its Subagents; like for `model`, a message
    /// sent meanwhile waits in `queued` for the `claude` that starts once
    /// they are over (ADR 0083).
    widened: Vec<WaitingChange>,
}

impl Stale {
    /// Whether it is out of date at all.
    fn any(&self) -> bool {
        self.ensemblr || self.settings || self.effort || self.model || !self.widened.is_empty()
    }

    /// Whether a message sent while a turn runs waits for the next
    /// `claude` instead of going to this one.
    fn holds_messages(&self) -> bool {
        self.ensemblr || self.model || !self.widened.is_empty()
    }

    /// Notes `change`. One of the same kind replaces an earlier one, as
    /// when the Access level goes up twice.
    fn widen(&mut self, change: WaitingChange) {
        self.widened
            .retain(|waiting| !widening::same_kind(*waiting, change));
        self.widened.push(change);
    }
}

/// A permission request waiting for a client.
#[derive(Debug)]
struct Waiting {
    id: PermissionRequestId,
    /// What the call was given, to decide about it again when the Approval
    /// mode changes or the user allows a delete for the rest of the Task.
    input: Value,
    prompt: PermissionPrompt,
    /// The tool call it asks about, when Claude Code named it.
    call: Option<String>,
    /// The Subagent that asks, by Claude Code's id for it, or `None` when
    /// Claude asks. Its request outlives Claude's turn.
    agent: Option<String>,
    /// The same Subagent by the call that started it, as its tool calls
    /// name it in history.
    subagent: Option<String>,
    /// For a permanent delete, what deletes, whether or not the prompt
    /// offers to allow it for the rest of the Task.
    deleter: Option<String>,
    /// For a call the hook holds, when it is refused unanswered. `None` for a
    /// permission request, which waits as long as it takes.
    held_until: Option<Instant>,
}

/// Questions waiting for a client.
#[derive(Debug)]
struct Asking {
    /// What Claude asked, which the answer is built from.
    request: QuestionRequest,
    prompt: QuestionPrompt,
    /// The agent that asks, one of [`Agents`], or `None` when the Task's own
    /// does.
    agent: Option<String>,
}

#[derive(Debug)]
struct Actor {
    shared_memory: Option<String>,
    /// How the actor sends itself a command, from a task of its own. Weak,
    /// so an actor nothing else talks to still ends.
    me: mpsc::WeakUnboundedSender<Command>,
    /// This Machine's lease on the Task's turn, while the Task works here.
    lease: Option<Lease>,
    /// Where the lease of a turn that ended waits for its files to go up,
    /// and for a turn that starts to take it back.
    parking: Arc<Parking>,
    /// The number the next lease the Task claims gets, so a renewal of one
    /// it let go of can't be taken for the one it holds.
    next_epoch: u64,
    /// The number of the lease being claimed for a turn that started without
    /// one.
    claiming: Option<u64>,
    /// The turn a message starts, while it is being prepared.
    preparing: Option<Preparing>,
    /// The messages written while another Machine ran a turn, oldest first.
    held_remote: Vec<Held>,
    /// Whether the actor has queued `ReleaseBridge` for itself.
    bridge_release_due: bool,
    /// Ensemblr's link: a change may leave the running Harness out of date.
    ensemblr_link: watch::Receiver<Link>,
    /// Protected roots last applied, even when the Connector is off.
    ensemblr_roots: Vec<PathBuf>,
    /// The token of the running Harness's Ensemblr server. Dropped once
    /// that Harness has stopped, which releases it.
    ensemblr: Option<Box<Attached>>,
    ensemblr_restart: bridge::Restart,
    /// When the held messages ask the server again whether the turn they
    /// wait for is over.
    held_retry: Option<Instant>,
    held_delivery: HeldDelivery,
    /// Other Machines changed the Task, and the actor reads it again once
    /// no turn runs here.
    reload_due: Option<Reload>,
    /// What happens after a turn ended: its files go up, and once the Task
    /// is idle its lease is released.
    finishing: Vec<JoinHandle<()>>,
    /// The uploads of the turns that ended, which the lease waits for.
    uploads: Arc<Uploads>,
    shared: Arc<Shared>,
    /// Shared with every [`TaskHandle`]: set once the Task is deleted, so
    /// what reaches the actor too late fails as for an unknown Task.
    deleted: Arc<AtomicBool>,
    task: Task,
    title: Option<String>,
    /// The title Claude Code makes for the Task after its first message.
    titling: Titling,
    archived: bool,
    pinned: Option<i64>,
    place: i64,
    created: u64,
    last_activity: u64,
    last_entry: Option<EntryId>,
    /// How far the conversation has got: whether the Harness can still
    /// change, and whether the next session resumes.
    conversation: Conversation,
    /// The Run this Task is, until its first turn ends and the Run's
    /// outcome is recorded.
    run: Option<RunId>,
    status: TaskStatus,
    session: Slot,
    /// Where the running `claude` runs, for a file tool's relative path.
    working_directory: Option<PathBuf>,
    /// When the running Harness stops if the Task has had nothing to do by
    /// then: a `claude` taken from the warm spare that no message came for,
    /// or one whose turn is over (ADR 0168).
    unused_until: Option<Instant>,
    /// How long the running Harness lasts once the Task has nothing to do:
    /// none after a Run's turn, the Chat's idle time after any other.
    idle_stop: Duration,
    /// The Access level the running Harness was started at. A higher one
    /// the Task took since reaches nothing until it starts again.
    launched_level: Option<AccessLevel>,
    /// The sandbox the running `claude` is in, and the proxy it reaches
    /// the network through. Dropped once that `claude` has stopped.
    sandbox: Option<Sandboxed>,
    /// The token of the running `claude`'s Computer use server. Dropped
    /// once that `claude` has stopped, which ends its session.
    computer_use: Option<Registration>,
    /// The MCP servers the running `claude` reported failed, each told to
    /// the user once.
    failed_servers: Vec<String>,
    /// What the running `claude` was started with for its Connectors.
    connectors: Launched,
    /// The Folders it was started with, as this Machine has them (ADR 0297).
    folders: Vec<Given>,
    /// Where the running `claude` stands with the report of its MCP
    /// servers.
    mcp_status: McpStatus,
    /// Why the running or starting `claude` is out of date, so it starts
    /// again before the next message.
    stale: Stale,
    /// The changes that wait for the turn as subscribers last heard them.
    waiting_told: Vec<WaitingChange>,
    /// The model the running `claude` was started with, `None` for the
    /// default.
    launched_model: Option<String>,
    /// The thinking level the running `claude` runs at, `None` for the
    /// default: what it was started with, then what it took since.
    effort: Option<ThinkingLevel>,
    outputs: Outputs,
    /// Messages for a `claude` that is still starting, or for the one that
    /// replaces a `claude` on the wrong model once its turn ends.
    queued: Vec<String>,
    /// What the user's last Stop still refuses (ADR 0247).
    stop_hold: StopHold,
    turn: Turn,
    /// The Subagents running in the Task's `claude`.
    subagents: Subagents,
    /// The agents the Task's agent started on any Harness (ADR 0325).
    agents: Agents,
    /// What the running `claude` was started with for starting them. Dropped
    /// once it has stopped, which takes its token back.
    agents_launched: AgentsLaunched,
    /// The answer being streamed, and those before it.
    answers: Answers,
    prompts: Vec<Waiting>,
    /// The calls the hook let go on, by their id, until the permission
    /// request that may repeat one, its result, or its turn's end.
    allowances: HashMap<String, Allowance>,
    /// What the user allowed to delete for the rest of the Task: deleting
    /// programs and MCP tools, by the names approval gives them.
    allowed_for_task: BTreeSet<String>,
    /// The other Accounts that share the Task, and who of them types.
    company: Company,
    /// The tool calls refused in answer to their permission request, until
    /// their results come: those record as refused, not failed.
    refused: HashSet<String>,
    /// Claude's Questions waiting for a client, oldest first.
    questions: Vec<Asking>,
    subscribers: Vec<Subscriber>,
    /// What the Task's own `claude` offers, once one ran in this daemon.
    options: Option<ClaudeOptions>,
    /// The latest any `claude` offered, for until the Task's own runs.
    offered: watch::Receiver<ClaudeOptions>,
    /// How full the Task's context window is, as far as its `claude` said.
    context_window: ContextWindowMeter,
    /// The tool calls recorded without a result yet, oldest first.
    open_calls: Vec<OpenCall>,
    /// The reading of the history's clock at the last event this actor
    /// recorded.
    last_at: Hlc,
    /// Whether the store holds the mark of the Task at work.
    marked: bool,
}
impl Actor {
    /// Runs this Task until it stops or `commands` closes. Dropping the receiver
    /// drops any remaining commands, whose outstanding replies report `Gone`.
    async fn run(mut self, mut commands: mpsc::UnboundedReceiver<Command>) {
        let mut updates = self.shared.updates.worker.subscribe();
        loop {
            let hold_expires = self.hold_expires();
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => {
                        if self.handle(command).await.is_break() {
                            self.mark_work().await;
                            return;
                        }
                    }
                    None => break,
                },
                () = wait_until(self.held_retry) => self.retry_held().await,
                Ok(()) = updates.changed(), if self.held_delivery == HeldDelivery::WaitingForUpdate => {
                    self.retry_after_update().await;
                }
                () = wait_until(self.company.typing_expires()) => self.typing_expired(),
                prepared = next_prepared(&mut self.preparing) => self.prepared(prepared).await,
                () = wait_until(self.unused_until) => self.release_unused().await,
                () = wait_until(hold_expires) => self.refuse_unanswered().await,
                () = wait_until(self.turn.stop_by) => self.stop_overdue().await,
                () = wait_until(self.subagents.stop_by) => self.subagents_overdue().await,
                () = wait_until(self.subagents.reports_by) => self.reports_overdue().await,
                title = next_title(&mut self.titling) => self.titled(title).await,
                status = next_mcp_status(&mut self.mcp_status) => {
                    self.mcp_status_answered(status).await;
                }
                Ok(()) = self.offered.changed() => self.offered_changed(),
                Ok(()) = self.ensemblr_link.changed() => self.ensemblr_changed().await,
                signal = next_signal(&mut self.session) => match signal {
                    Signal::Started(started) => self.started(*started).await,
                    Signal::Event(event) => match *event {
                        Some(event) => self.on_session_event(event).await,
                        None => self.exited().await,
                    },
                },
                (agent, signal) = next_agent_signal(&mut self.agents) => {
                    self.agent_signal(&agent, signal).await;
                }
            }
            self.mark_work().await;
            self.reload_if_due().await;
            self.release_if_idle();
            self.arm_idle_stop();
        }
        self.cancel_preparing(stopped()).await;
        self.stop_session().await;
        self.drop_held().await;
        self.release_if_idle();
        self.mark_work().await;
    }

    /// Takes in an event from the running `claude`, and what it offers now
    /// when the event reports that.
    async fn on_session_event(&mut self, event: ClaudeEvent) {
        let reports_options = matches!(event, ClaudeEvent::Init(_) | ClaudeEvent::System(_));
        self.on_event(event).await;
        if reports_options {
            self.refresh_options();
        }
    }

    /// Carries out `command`. Breaks when the actor ends: its Task was
    /// deleted.
    async fn handle(&mut self, command: Command) -> ControlFlow<()> {
        match command {
            Command::Remote { recorded, rebuilt } => self.remote(recorded, rebuilt).await,
            ending @ (Command::Delete { .. } | Command::Stop { .. }) => self.end(ending).await,
            continuing => {
                self.handle_continuing(continuing).await;
                ControlFlow::Continue(())
            }
        }
    }

    /// Carries out a command that cannot end the actor.
    async fn handle_continuing(&mut self, command: Command) {
        match command {
            Command::Send {
                text,
                attachments,
                without_unmapped,
                reply,
            } => {
                self.send(Outgoing::new(text, attachments, without_unmapped, reply))
                    .await;
            }
            Command::Interrupt { reply } => {
                let _gone = reply.send(self.interrupt().await);
            }
            Command::StopSubagent { call, reply } => {
                let _gone = reply.send(self.stop_subagent(&call).await);
            }
            Command::Agents { call, answer } => self.agents_asked(call, answer).await,
            Command::ReleaseBridge => self.release_bridge().await,
            Command::Answer {
                request,
                answer,
                reply,
            } => {
                let _gone = reply.send(self.answer(&request, answer).await);
            }
            Command::AnswerQuestion {
                request,
                answer,
                reply,
            } => {
                let _gone = reply.send(self.answer_question(&request, answer).await);
            }
            setting @ (Command::SetApprovalMode { .. }
            | Command::SetModel { .. }
            | Command::SetThinkingLevel { .. }
            | Command::SetHarness { .. }
            | Command::SetAccessLevel { .. }
            | Command::SetGrant { .. }
            | Command::SetConnectors { .. }
            | Command::SetEnsemblrProjects { .. }
            | Command::AttachFolder { .. }
            | Command::SetFolderMode { .. }
            | Command::DetachFolder { .. }) => self.change_setting(setting).await,
            filing @ (Command::File { .. }
            | Command::Archive { .. }
            | Command::Unarchive { .. }) => {
                self.handle_filing(filing).await;
            }
            Command::ComputerUseStopped { notice, reply } => {
                let _gone = reply.send(self.computer_use_stopped(notice).await);
            }
            project @ (Command::ProjectChanged { .. }
            | Command::ProjectFolderModeChanged { .. }
            | Command::ProjectEnsemblrProjectsChanged { .. }) => {
                self.handle_project(project).await;
            }
            Command::MapFolder {
                candidates,
                path,
                reply,
            } => {
                let _gone = reply.send(self.map_folder(&candidates, path).await);
            }
            Command::TurnsChanged => self.turns_changed().await,
            Command::LeaseLost { holder, epoch } => self.lease_lost(holder, epoch).await,
            Command::Leased { epoch, claim } => self.leased(epoch, claim),
            sharing @ (Command::InviteCollaborator { .. }
            | Command::Found { .. }
            | Command::RemoveCollaborator { .. }
            | Command::SetTyping { .. }
            | Command::Typing { .. }) => self.handle_sharing(sharing).await,
            subscription @ (Command::Subscribe { .. } | Command::Unsubscribe { .. }) => {
                self.handle_subscription(subscription);
            }
            Command::Remote { .. } | Command::Delete { .. } | Command::Stop { .. } => {
                tracing::error!("an ending Task command reached the continuing dispatcher");
            }
        }
    }

    /// Carries out a change to the Task's Project.
    async fn handle_project(&mut self, command: Command) {
        match command {
            Command::ProjectChanged { project } => self.project_changed(project),
            change @ Command::ProjectFolderModeChanged { .. } => self.project_mode(change).await,
            Command::ProjectEnsemblrProjectsChanged {
                project,
                before,
                after,
            } => self.project_links_changed(project, &before, &after).await,
            other => {
                tracing::error!(task = %self.task.id(), command = ?other, "not a command about the Project; ignored");
            }
        }
    }

    /// Carries out `command`, which adds or removes a subscriber.
    fn handle_subscription(&mut self, command: Command) {
        match command {
            Command::Subscribe {
                subscriber,
                showing,
                reply,
            } => {
                self.subscribers.push(subscriber);
                let _gone = reply.send(Ok(self.state(showing)));
            }
            Command::Unsubscribe {
                connection,
                subscription,
            } => self.unsubscribe(connection, subscription),
            _ => tracing::error!(
                "a non-subscription Task command reached the subscription dispatcher"
            ),
        }
    }

    /// Answers a command that changes what the Task's `claude` runs with:
    /// its Approval mode, model, thinking level, Access level, Grants or
    /// Folders.
    async fn change_setting(&mut self, command: Command) {
        // A client that hung up before its answer doesn't need it.
        match command {
            Command::SetApprovalMode { mode, reply } => {
                let _gone = reply.send(self.set_approval_mode(mode).await);
            }
            Command::SetModel { model, reply } => {
                let _gone = reply.send(self.set_model(model).await);
            }
            Command::SetThinkingLevel { level, reply } => {
                let _gone = reply.send(self.set_thinking_level(level).await);
            }
            Command::SetHarness { harness, reply } => {
                let _gone = reply.send(self.set_harness(harness).await);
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
            Command::SetConnectors {
                replace,
                changes,
                reply,
            } => {
                let _gone = reply.send(self.set_connectors(replace, &changes).await);
            }
            Command::SetEnsemblrProjects { projects, reply } => {
                let _gone = reply.send(self.set_ensemblr_projects(projects).await);
            }
            Command::AttachFolder {
                folder,
                mode,
                reply,
            } => {
                let _gone = reply.send(self.attach_folder(folder, mode).await);
            }
            Command::SetFolderMode {
                candidates,
                mode,
                reply,
            } => {
                let _gone = reply.send(self.set_folder_mode(&candidates, mode).await);
            }
            Command::DetachFolder { candidates, reply } => {
                let _gone = reply.send(self.detach_folder(&candidates).await);
            }
            other => {
                tracing::error!(task = %self.task.id(), command = ?other, "not a command that changes a setting; ignored");
            }
        }
    }

    /// Ends the actor on `command`: a Stop stops its `claude`, a Delete
    /// deletes the Task. Answers whether the actor's loop breaks: a Delete
    /// that fails leaves it running, and `handle` sends no other command
    /// here.
    ///
    /// A Stop marks the work before it answers, since the daemon may stop the
    /// store next, and a caller that gave up waiting is no error. A deleted
    /// Task is gone: what it would upload has nowhere to go, and its
    /// messages nobody to read of them.
    async fn end(&mut self, command: Command) -> ControlFlow<()> {
        match command {
            Command::Stop { reply } => {
                self.cancel_preparing(stopped()).await;
                self.stop_session().await;
                self.drop_held().await;
                self.finish_turn_work().await;
                self.mark_work().await;
                let _gone = reply.send(());
                ControlFlow::Break(())
            }
            Command::Delete { reply } => {
                let deleted = self.delete().await;
                let flow = if deleted.is_ok() {
                    let task = self.task.id();
                    self.cancel_preparing(unknown_task(task)).await;
                    self.discard_held().await;
                    self.abort_finishing();
                    self.release_lease().await;
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                };
                let _gone = reply.send(deleted);
                flow
            }
            _ => ControlFlow::Continue(()),
        }
    }
}

/// What the session says next. Cancel safe, so the actor can wait on it
/// beside its commands.
async fn next_signal(slot: &mut Slot) -> Signal {
    match slot {
        Slot::Stopped => pending().await,
        Slot::Starting(starting) => Signal::Started(Box::new(
            (&mut starting.receiver)
                .await
                .unwrap_or_else(|_| Err("The start was abandoned.".to_owned())),
        )),
        Slot::Running(session) => Signal::Event(Box::new(session.next_event().await)),
    }
}

#[cfg(test)]
mod tests;
