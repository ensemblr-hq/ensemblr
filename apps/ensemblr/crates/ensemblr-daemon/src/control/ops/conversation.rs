//! The conversation ops (Builder C): spawning and steering sub-agents on
//! persisted lineage, waits on the Session actors' turns (nothing polls,
//! ADR 0108), reports, naming, the record of a conversation, reviews, the
//! questionnaire through phase 6's question slot, plans through phase
//! 11's `plans::submit`, the brief and the tool inventory.
//!
//! The actors tell [`Conversations`] when a turn starts or ends
//! ([`turn`]), when the user steers ([`steered`]) and when the Harness has
//! handed a steer to its model ([`delivered`]); a wait re-reads its
//! targets whenever any of that changes, and every blocking op ends early
//! on [`interjected`].
//!
//! - `spawn`: `spawn_chat_tab`, `start_conversation`, `start_review`;
//! - `wait`: `wait_for_agents`, `send_follow_up`, `notify_orchestrator`,
//!   the waits a spawn or follow-up does;
//! - `read`: `list_models`, `list_tabs`, `get_conversation_status`,
//!   `get_last_message`, `read_conversation`;
//! - `record`: `close_tab`, `set_name`, `set_branch_name`, `set_summary`;
//! - `ask`: `ask_user_question`, `exit_plan_mode`, `message_concierge`,
//!   `getSessionBrief`, `reportToolInventory`;
//! - `scope`: who a call may act on, and the failures' envelopes.

mod ask;
mod read;
pub(crate) use read::{exact_turn, failure_text};
mod record;
mod scope;
mod spawn;
pub(crate) use spawn::{Picked, UnattendedRoot, start_unattended, unattended_model};
mod wait;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ensemblr_control::args::conversation::{Args, NotifyReason};
use ensemblr_control::{Origin, Reply};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::message::PromptId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::Failure;
use tokio::sync::watch;

use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;
use crate::workspaces;

/// What the conversation ops keep while the daemon runs: each Session's
/// turns, the signals sub-agents raised, the user's steers, and the
/// summaries agents set. Lineage itself is in the log.
#[derive(Debug, Default)]
pub(crate) struct Conversations {
    inner: Mutex<Inner>,
    /// Bumped whenever a turn starts or ends, or a signal is raised: every
    /// wait reads its targets again then.
    changed: watch::Sender<u64>,
    /// Bumped on a steer while a blocking op waits; each Session's count
    /// is in [`Inner::steers`].
    steered: watch::Sender<u64>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Empty tabs claimed by a control start until its first message is accepted.
    starting: HashSet<SessionId>,
    turns: HashMap<SessionId, Turns>,
    prompts: HashMap<(SessionId, PromptId), PromptWaitState>,
    /// The latest signal each sub-agent raised, kept until a wait reports
    /// it.
    signals: HashMap<SessionId, Signal>,
    signal_count: u64,
    steers: HashMap<SessionId, Steers>,
    /// What `set_summary` captured last, per Session.
    summaries: HashMap<SessionId, Summary>,
}

/// A Session's turns as its actor reported them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Turns {
    /// One runs now.
    open: bool,
    /// How many have started since the daemon did.
    started: u64,
    /// How many of those have ended.
    ended: u64,
    /// When the last of those ended, by the automation engine's clock.
    ended_at: Option<i64>,
    /// The Tasks a `message_concierge` from this turn's tree is for, one
    /// entry per message.
    reported: Vec<String>,
    /// A Task was told that this turn waits for the user.
    asked: bool,
}

/// A registered caller and the exact accepted turn it waits for.
#[derive(Debug, Clone)]
struct PromptWaitState {
    task: Option<String>,
    delivery: PromptDelivery,
}

/// The actor's acceptance and final exclusive timeline cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptDelivery {
    Pending,
    /// The caller waits for whichever turn ends next, the one that runs
    /// now as a rule (`wait_for_agents`).
    Open,
    Bound {
        counter: u64,
        turn: u32,
        before: Option<u64>,
        signals: u64,
    },
    Removed,
    Failed,
}

impl PromptDelivery {
    /// Ends this wait on timeline turn `turn`, which ends before the cursor
    /// `before`, when it is the turn waited for; `counter` and `signals` are
    /// the daemon's turn count and signal ordinal then.
    ///
    /// # Returns
    /// Whether this call ended it.
    fn close(&mut self, turn: u32, before: u64, counter: u64, signals: u64) -> bool {
        match *self {
            Self::Open => {}
            Self::Bound {
                turn: bound,
                before: None,
                ..
            } if bound == turn => {}
            _ => return false,
        }
        let (counter, signals) = match *self {
            Self::Bound {
                counter, signals, ..
            } => (counter, signals),
            _ => (counter, signals),
        };
        *self = Self::Bound {
            counter,
            turn,
            before: Some(before),
            signals,
        };
        true
    }

    /// Whether this wait is for the turn that runs now.
    const fn waits_for_the_open_turn(self) -> bool {
        matches!(self, Self::Open | Self::Bound { before: None, .. })
    }
}

/// One freshly closed turn, captured before another queued turn can start.
#[derive(Debug)]
pub(crate) struct ClosedTurn {
    pub(crate) turn: u32,
    pub(crate) before: u64,
    pub(crate) tasks: Vec<String>,
    /// The Tasks a message from this turn's tree was on its way to.
    pub(crate) reported: Vec<String>,
    /// A Task was already told that this turn waits for the user.
    pub(crate) asked: bool,
}

/// What a sub-agent told its orchestrator.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Signal {
    counter: u64,
    ordinal: u64,
    reason: NotifyReason,
    message: String,
}

impl Signal {
    /// It ends a wait at once: the sub-agent can't go on without an
    /// answer.
    const fn blocks(&self) -> bool {
        matches!(
            self.reason,
            NotifyReason::NeedDecision | NotifyReason::Blocked
        )
    }
}

/// The user's steers into a Session (phase 12's §3.10).
#[derive(Debug, Default)]
struct Steers {
    /// How many there were.
    count: u64,
    /// One came while no blocking op waited, and the Harness hasn't
    /// handed it to its model yet: the next wait returns at once.
    armed: bool,
    /// How many blocking ops wait now.
    waiting: u32,
}

/// A Session's summary, as `set_summary` captured it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Summary {
    title: String,
    text: String,
    /// The last timeline entry when it was captured.
    at: u64,
}

impl Inner {
    /// Applies `session`'s `open` transition at `now`, returning whether its counter changed.
    fn change_turn(&mut self, session: SessionId, open: bool, now: i64) -> bool {
        let turns = self.turns.entry(session).or_default();
        match (turns.open, open) {
            (false, true) => {
                turns.open = true;
                turns.started += 1;
                turns.reported.clear();
                turns.asked = false;
                true
            }
            (true, false) => {
                turns.open = false;
                turns.ended = turns.started;
                turns.ended_at = Some(now);
                true
            }
            _ => false,
        }
    }

    fn open(&self, session: SessionId) -> bool {
        self.turns.get(&session).is_some_and(|turns| turns.open)
    }

    fn blocked(&self, session: SessionId) -> bool {
        self.signals.get(&session).is_some_and(Signal::blocks)
    }
}

/// Runs a conversation op: delegation here, the reads and records in
/// [`records`], what reaches the user in [`asks`].
pub(crate) async fn run(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    match args {
        Args::SpawnChatTab(args) => spawn::chat_tab(shared, origin, args).await,
        Args::StartConversation(args) => spawn::start(shared, origin, args).await,
        Args::StartReview(args) => Box::pin(spawn::review(shared, origin, args)).await,
        Args::SendFollowUp(args) => wait::follow_up(shared, origin, args).await,
        Args::WaitForAgents(args) => wait::wait(shared, origin, args).await,
        Args::NotifyOrchestrator(args) => wait::notify(shared, origin, &args),
        args => records(shared, origin, args).await,
    }
}

/// Runs the conversation ops that read or change the records: `args` for
/// `origin`, answering the handler's reply.
async fn records(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    match args {
        Args::ListModels(_) => read::models(shared, origin),
        Args::ListTabs(args) => read::tabs(shared, origin, &args).await,
        Args::GetConversationStatus(args) => read::status(shared, origin, &args).await,
        Args::GetLastMessage(args) => read::last_message(shared, origin, &args).await,
        Args::ReadConversation(args) => read::conversation(shared, origin, &args).await,
        Args::CloseTab(args) => record::close_tab(shared, origin, &args).await,
        Args::SetName(args) => record::set_name(shared, origin, &args),
        Args::SetBranchName(args) => record::set_branch_name(shared, origin, &args).await,
        args => asks(shared, origin, args).await,
    }
}

/// Runs the conversation ops that ask the user or tell the daemon something:
/// `args` for `origin`, answering the handler's reply.
///
/// `shared` holds what they read and change.
///
/// `run` and `records` took every other op, so one left over is answered as
/// not available.
async fn asks(shared: &Arc<Shared>, origin: &Origin, args: Args) -> Reply {
    match args {
        Args::SetSummary(args) => record::set_summary(shared, origin, args).await,
        Args::AskUserQuestion(args) => ask::questions(shared, origin, args).await,
        Args::ExitPlanMode(args) => ask::exit_plan_mode(shared, origin, args).await,
        Args::MessageConcierge(args) => {
            crate::control::bridge::message_concierge(shared, origin, args).await
        }
        Args::GetSessionBrief(_) => ask::session_brief(shared, origin).await,
        Args::ReportToolInventory(args) => ask::tool_inventory(shared, origin, args),
        args => super::unavailable(ensemblr_control::OpArgs::Conversation(args).op()),
    }
}

/// Completes when the user writes to `session` while a blocking op of its
/// waits, or at once when a message was armed before the wait (phase 12's
/// §3.10): every blocking op, A's included, ends early on it with
/// `interrupted: "user-message"`. Nothing it waited on is cancelled.
pub(crate) async fn interjected(shared: &Shared, session: SessionId) {
    let conversations = &shared.control.conversations;
    // Subscribed before the count is read, so no steer is missed.
    let mut steered = conversations.steered.subscribe();
    let start = {
        let mut inner = lock(&conversations.inner);
        let steers = inner.steers.entry(session).or_default();
        if steers.armed {
            return;
        }
        steers.waiting += 1;
        steers.count
    };
    let _waiting = Waiting { shared, session };
    loop {
        if steered.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
        let count = lock(&conversations.inner)
            .steers
            .get(&session)
            .map_or(start, |steers| steers.count);
        if count != start {
            return;
        }
    }
}

/// A blocking op of `session`'s waits; gone, it doesn't.
struct Waiting<'a> {
    shared: &'a Shared,
    session: SessionId,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut inner = lock(&self.shared.control.conversations.inner);
        if let Some(steers) = inner.steers.get_mut(&self.session) {
            steers.waiting = steers.waiting.saturating_sub(1);
        }
    }
}

/// `session`'s actor started a turn (`open`) or ended one. The end of a
/// pickup's turn lets an owed stop of the automations Machine go on.
pub(crate) fn turn(shared: &Shared, session: SessionId, open: bool) {
    let now = shared.automations.now();
    let conversations = &shared.control.conversations;
    let changed = {
        let mut inner = lock(&conversations.inner);
        inner.change_turn(session, open, now)
    };
    if changed {
        conversations.bump();
        if !open && crate::sessions::picked_up(&shared.state.records(), session) {
            crate::fleet::runner::ended(shared);
        }
    }
}

/// Binds `prompt` in `shared` to the Harness-accepted timeline `turn` in `session`.
pub(crate) fn accepted(shared: &Shared, session: SessionId, prompt: Option<PromptId>, turn: u32) {
    let Some(prompt) = prompt else {
        return;
    };
    let conversations = &shared.control.conversations;
    let mut inner = lock(&conversations.inner);
    let counter = inner.turns.get(&session).map_or(0, |turns| turns.started);
    let signals = inner.signal_count;
    if let Some(waiter) = inner.prompts.get_mut(&(session, prompt))
        && waiter.delivery == PromptDelivery::Pending
    {
        waiter.delivery = PromptDelivery::Bound {
            counter,
            turn,
            before: None,
            signals,
        };
    }
    drop(inner);
    conversations.bump();
}

/// Captures `session`'s accepted turn's final `seq` before another turn can
/// start: who waited for it, who was told of it and where it ends, all under
/// one lock.
/// Returns that snapshot, or `None` when its counter already closed.
pub(crate) fn turn_closed(
    shared: &Shared,
    session: SessionId,
    timeline_turn: u32,
    seq: u64,
) -> Option<ClosedTurn> {
    let conversations = &shared.control.conversations;
    let mut inner = lock(&conversations.inner);
    if !inner.open(session) {
        return None;
    }
    let turns = inner.turns.get(&session)?;
    let mut closed = ClosedTurn {
        turn: timeline_turn,
        before: seq.saturating_add(1),
        tasks: Vec::new(),
        reported: turns.reported.clone(),
        asked: turns.asked,
    };
    let (counter, signals) = (turns.started, inner.signal_count);
    for ((target, _), waiter) in &mut inner.prompts {
        if *target == session
            && waiter
                .delivery
                .close(closed.turn, closed.before, counter, signals)
        {
            closed.tasks.extend(waiter.task.clone());
        }
    }
    let changed = inner.change_turn(session, false, shared.automations.now());
    drop(inner);
    conversations.bump();
    if changed && crate::sessions::picked_up(&shared.state.records(), session) {
        crate::fleet::runner::ended(shared);
    }
    Some(closed)
}

/// Notes in `shared` that a message of `root`'s tree is on its way to `task`,
/// while a turn of `root`'s runs: that turn's end then says nothing more,
/// unless it waits for the user.
///
/// # Returns
/// The turn noted on, or `None` when none of `root`'s runs.
pub(crate) fn reporting(shared: &Shared, root: SessionId, task: &str) -> Option<u64> {
    let mut inner = lock(&shared.control.conversations.inner);
    let turns = inner.turns.get_mut(&root).filter(|turns| turns.open)?;
    turns.reported.push(task.to_owned());
    Some(turns.started)
}

/// Takes back the [`reporting`] note of `task` that `root`'s `turn` got in
/// `shared`, for a message that reached nobody. A later turn's notes stay.
pub(crate) fn unreported(shared: &Shared, root: SessionId, task: &str, turn: u64) {
    let mut inner = lock(&shared.control.conversations.inner);
    if let Some(turns) = inner
        .turns
        .get_mut(&root)
        .filter(|turns| turns.started == turn)
        && let Some(at) = turns.reported.iter().position(|told| told == task)
    {
        turns.reported.swap_remove(at);
    }
}

/// Claims the one "it waits for the user" message of `session`'s running turn
/// for `task`, in `shared`.
///
/// # Returns
/// Whether to send it: `false` with no turn running, when one was sent, and
/// while `task` waits for the turn. What the tree wrote to `task` itself
/// doesn't hold it back.
pub(crate) fn asking(shared: &Shared, session: SessionId, task: &str) -> bool {
    let mut inner = lock(&shared.control.conversations.inner);
    let waited = inner.prompts.iter().any(|((target, _), waiter)| {
        *target == session
            && waiter.task.as_deref() == Some(task)
            && waiter.delivery.waits_for_the_open_turn()
    });
    let Some(turns) = inner.turns.get_mut(&session).filter(|turns| turns.open) else {
        return false;
    };
    if waited || turns.asked {
        return false;
    }
    turns.asked = true;
    true
}

/// Wakes `shared`'s pending `prompt` in `session` after committed removal.
/// With `failed`, records definitive failed consumption instead of removal.
pub(crate) fn prompt_removed(shared: &Shared, session: SessionId, prompt: PromptId, failed: bool) {
    let conversations = &shared.control.conversations;
    let mut inner = lock(&conversations.inner);
    if let Some(waiter) = inner.prompts.get_mut(&(session, prompt))
        && waiter.delivery == PromptDelivery::Pending
    {
        waiter.delivery = if failed {
            PromptDelivery::Failed
        } else {
            PromptDelivery::Removed
        };
    }
    drop(inner);
    conversations.bump();
}

/// When the last turn of `session` that ended since the daemon started did, by
/// the automation engine's clock; `None` when none has.
pub(crate) fn ended_at(shared: &Shared, session: SessionId) -> Option<i64> {
    lock(&shared.control.conversations.inner)
        .turns
        .get(&session)
        .and_then(|turns| turns.ended_at)
}

/// Forgets the turns of `session`, as a daemon that has restarted has.
#[cfg(test)]
pub(crate) fn forget_turns(shared: &Shared, session: SessionId) {
    lock(&shared.control.conversations.inner)
        .turns
        .remove(&session);
}

/// Whether `session`'s actor has a turn open: from before the Harness is sent
/// its prompt until the turn's end, whatever state the Session shows.
pub(crate) fn turn_open(shared: &Shared, session: SessionId) -> bool {
    lock(&shared.control.conversations.inner).open(session)
}

/// The user steered `session`: the blocking ops it waits in end, or, with
/// none, its next one returns at once.
pub(crate) fn steered(shared: &Shared, session: SessionId) {
    let conversations = &shared.control.conversations;
    let waiting = {
        let mut inner = lock(&conversations.inner);
        let steers = inner.steers.entry(session).or_default();
        steers.count += 1;
        steers.armed = steers.waiting == 0;
        steers.waiting > 0
    };
    if waiting {
        conversations
            .steered
            .send_modify(|count| *count = count.wrapping_add(1));
    }
}

/// `session`'s Harness reached the point where it hands a steer to its
/// model (a main thread's tool result, the turn's end): one armed is
/// spent.
pub(crate) fn delivered(shared: &Shared, session: SessionId) {
    if let Some(steers) = lock(&shared.control.conversations.inner)
        .steers
        .get_mut(&session)
    {
        steers.armed = false;
    }
}

/// Names `session` of `workspace` `name` and keeps in `shared`'s store that
/// the daemon or an agent chose it, not the user, in one transaction, so an
/// agent's `set_name` may replace it, after a restart too.
///
/// # Errors
///
/// A failed write; the tab keeps the name it had.
pub(crate) fn rename_tab(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    name: &str,
) -> Result<(), Failure> {
    let key = given_name_key(session);
    let event = WorkspaceEvent::SessionRenamed {
        session,
        name: name.to_owned(),
    };
    workspaces::record(shared, workspace, &event, |sql| {
        crate::store::put_local_setting(sql, &key, Some(name))
    })
}

/// Forgets in `sql` the name the daemon gave `session`'s tab, in the same
/// transaction as the user's own name for it: even the same name is the user's
/// from then on, and an agent's `set_name` leaves it.
///
/// # Errors
///
/// A failed write.
pub(crate) fn forget_given_name(
    sql: &rusqlite::Transaction<'_>,
    session: SessionId,
) -> Result<(), StoreError> {
    crate::store::put_local_setting(sql, &given_name_key(session), None)
}

/// The name the daemon last gave `session`'s tab, from `shared`'s store: a tab
/// called otherwise was named by the user, which outranks `set_name`. `None`
/// for none, or once the user named the tab.
///
/// # Errors
///
/// What reading the store failed with. `None` says the user named the tab, so
/// a read that failed must never answer it.
fn given_name(shared: &Shared, session: SessionId) -> Result<Option<String>, StoreError> {
    let key = given_name_key(session);
    shared
        .state
        .store()
        .read(|sql| crate::store::local_setting(sql, &key))
}

/// `session`'s key in `local_settings` for the name the daemon gave its tab.
fn given_name_key(session: SessionId) -> String {
    format!("tab_name/{session}")
}

/// Whether a turn of `session`'s runs now.
fn running(shared: &Shared, session: SessionId) -> bool {
    lock(&shared.control.conversations.inner).open(session)
}

impl Conversations {
    /// Wakes all waiters after an in-memory conversation fact changes.
    fn bump(&self) {
        self.changed
            .send_modify(|count| *count = count.wrapping_add(1));
    }
}
