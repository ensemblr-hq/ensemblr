//! The sync engines: one task per signed-in Account that decides when a
//! round runs, keeps who runs turns elsewhere in the Account, and starts the
//! Runs other Machines ask for (ADR 0073, 0077, 0078, 0097).
//!
//! A round starts when the Account's push task starts, when its push socket
//! opens, when its server pushes `Events`, a second after this Machine
//! writes events, when a turn asks to catch up, and every five minutes. At
//! most one runs at a time per Account. One that fails is tried again after
//! the growing wait of the push socket. One Account's server being down
//! holds up no other Account.
//!
//! The engine of an Account this Machine signs out of drops what the
//! Account holds here, then ends.

use std::collections::HashMap;
use std::future::pending;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::{AccountChoice, AccountId, TaskId};
use concierge_protocol::SyncStatus;
use ensemblr_harness::wait_until;
use ensemblr_sync::wire::Push;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::{JoinError, JoinHandle, JoinSet};
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use super::backoff::Backoff;
use super::hub::{Lane, Request, Standing};
use super::removal;
use super::round::{self, HELD_KEY, Outcome, Trouble};
use super::runs;
use super::turns::{Holder, RemoteTurns};
use super::{ServerSession, account_key};
use crate::account::{Account, LEAVING_KEY, Signal};
use crate::registry::Registry;

/// How long after this Machine writes events a round sends them, so a burst
/// of them goes in one round.
const DEBOUNCE: Duration = Duration::from_secs(1);

/// How often a round runs whatever was pushed, in case a push was missed.
const FALLBACK_EVERY: Duration = Duration::from_mins(5);

/// Starts the engines: one for each Account loaded and each signed in to
/// later. They run until the daemon begins to stop.
pub(crate) fn spawn(registry: Arc<Registry>) -> JoinHandle<()> {
    let added = registry.shared.accounts.take_added();
    tokio::spawn(async move {
        let Some(mut added) = added else {
            tracing::error!("the sync engines were started twice");
            return;
        };
        // The trigger engine reads the Automations as this Machine left them
        // before anything comes down, so what another Machine changed
        // meanwhile reaches it as a change: a schedule turned on or rewritten
        // there counts from then (ADR 0092). Answered once that read is done,
        // and at once without a trigger engine.
        registry.shared.triggers.reload(None).await;
        reconcile(&registry).await;
        let mut stopping = registry.shared.sync.stopping();
        let mut engines = JoinSet::new();
        loop {
            tokio::select! {
                _ = stopping.changed() => break,
                Some(account) = added.recv() => {
                    if let Some(engine) = Engine::new(Arc::clone(&registry), account) {
                        engines.spawn(engine.run());
                    }
                }
                Some(ended) = engines.join_next(), if !engines.is_empty() => job_ended(ended),
            }
        }
        while let Some(ended) = engines.join_next().await {
            job_ended(ended);
        }
    })
}

/// Settles the store's streams with `accounts.json` as the daemon starts:
/// an Account whose stream is missing gets it, and the stream of an Account
/// this Machine no longer holds, left by a sign-out cut short, is dropped
/// as the sign-out would have. A stream missing from `accounts.json`
/// without a sign-out that marked it ([`LEAVING_KEY`]), as when the file
/// couldn't be read, keeps its events, and Settings says so.
async fn reconcile(registry: &Arc<Registry>) {
    let shared = &registry.shared;
    let accounts = shared.accounts.all();
    for account in &accounts {
        let (id, stream) = (account.id, account.stream);
        if shared
            .store
            .stream_for(AccountChoice::Account(id))
            .is_none()
            && let Err(error) = shared
                .store
                .with(move |store| store.add_stream_as(stream, id))
                .await
        {
            tracing::error!(%error, account = %id, "couldn't give an Account its stream");
        }
    }
    // Signed out elsewhere: its stream stays for the next sign-in.
    let away = shared.accounts.away_ids();
    let streams = match shared.store.read(concierge_store::Reader::streams).await {
        Ok(streams) => streams,
        Err(error) => {
            tracing::error!(%error, "couldn't read this Machine's streams");
            return;
        }
    };
    for (stream, choice) in streams {
        let AccountChoice::Account(left) = choice else {
            continue;
        };
        if accounts.iter().any(|account| account.id == left) || away.contains(&left) {
            // A mark a sign-out never got to act on says nothing now.
            if is_leaving(registry, left).await {
                forget_leaving(registry, left).await;
            }
            continue;
        }
        if is_leaving(registry, left).await {
            tracing::info!(account = %left, "finishing a sign-out that was cut short");
            // Who asked for the sign-out, and what the server held, are
            // gone with the daemon that stopped; it was refused while
            // anything was unsent unless the user chose to lose it.
            removal::leave_account(registry, left).await;
            forget_leaving(registry, left).await;
        } else if shared.accounts.park_left_over(left, stream).await {
            // Settings offers to sign in again or remove it.
            tracing::warn!(account = %left, "kept an Account accounts.json doesn't list as signed out here");
        } else {
            tracing::warn!(account = %left, "kept the events of an Account accounts.json doesn't list");
            shared.accounts.note(ORPHANED.to_owned()).await;
        }
    }
}

/// What Settings says of an Account the store holds a stream of that
/// `accounts.json` doesn't list.
const ORPHANED: &str = "This Machine keeps the Tasks and Projects of an Account it no longer \
    lists as signed in, so they don't sync. Nothing of them was deleted. Sign in to the Account \
    again to sync it.";

/// Whether a sign-out of `account` marked it as being left.
async fn is_leaving(registry: &Registry, account: AccountId) -> bool {
    match registry
        .shared
        .store
        .meta(&account_key(LEAVING_KEY, account))
        .await
    {
        Ok(value) => value.is_some_and(|value| !value.is_empty()),
        Err(error) => {
            tracing::warn!(%error, %account, "couldn't read whether an Account is being left");
            false
        }
    }
}

/// Clears the mark a sign-out of `account` left, once it is done.
pub(super) async fn forget_leaving(registry: &Registry, account: AccountId) {
    let cleared = registry
        .shared
        .store
        .append_with_meta(
            Vec::new(),
            vec![(account_key(LEAVING_KEY, account), String::new())],
        )
        .await;
    if let Err(error) = cleared {
        tracing::warn!(%error, %account, "couldn't clear the mark of an Account this Machine left");
    }
}

/// Keeps how much of `account`'s stream its server holds, so what never
/// reached it can be counted after the Machine is signed out elsewhere.
async fn remember_held(registry: &Registry, account: AccountId, held: u64) {
    let kept = registry
        .shared
        .store
        .append_with_meta(
            Vec::new(),
            vec![(account_key(HELD_KEY, account), held.to_string())],
        )
        .await;
    if let Err(error) = kept {
        tracing::warn!(%error, %account, "couldn't keep how much of the stream the server holds");
    }
}

/// A round in flight.
struct Running {
    task: JoinHandle<Outcome>,
    /// The turns waiting for it to end.
    answering: Vec<oneshot::Sender<bool>>,
}

struct Engine {
    registry: Arc<Registry>,
    account: Arc<Account>,
    lane: Arc<Lane>,
    signals: mpsc::UnboundedReceiver<Signal>,
    requests: mpsc::UnboundedReceiver<Request>,
    written: watch::Receiver<u64>,
    /// Whether the Account's push task runs, as the Account last said.
    signed_in: bool,
    round: Option<Running>,
    /// Turns that asked for a round that starts after their ask.
    waiting: Vec<oneshot::Sender<bool>>,
    /// A round is due.
    wanted: bool,
    /// When a round for events this Machine wrote is due.
    debounce_at: Option<Instant>,
    /// When a round that failed may be tried again.
    retry_at: Option<Instant>,
    backoff: Backoff,
    /// Work that doesn't hold the engine up: telling Tasks about turns,
    /// starting Runs.
    jobs: JoinSet<()>,
}

impl Engine {
    /// The engine of `account`, or `None` when another took its signals.
    fn new(registry: Arc<Registry>, account: Arc<Account>) -> Option<Self> {
        let Some(signals) = account.take_signals() else {
            tracing::error!(account = %account.id, "an Account's sync engine was started twice");
            return None;
        };
        let (lane, requests) = registry.shared.sync.open_lane(account.id);
        let written = registry.shared.store.watch_written();
        Some(Self {
            registry,
            account,
            lane,
            signals,
            requests,
            written,
            signed_in: false,
            round: None,
            waiting: Vec::new(),
            wanted: false,
            debounce_at: None,
            retry_at: None,
            backoff: Backoff::default(),
            jobs: JoinSet::new(),
        })
    }

    /// Runs the engine until the daemon stops, its hub is gone, or the Account is
    /// signed out, which an Account gone without a word is too.
    async fn run(mut self) {
        let shared = Arc::clone(&self.registry.shared);
        let mut stopping = shared.sync.stopping();
        let mut fallback = interval_at(Instant::now() + FALLBACK_EVERY, FALLBACK_EVERY);
        fallback.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            self.start_round_if_due();
            tokio::select! {
                _ = stopping.changed() => break,
                ended = finished(&mut self.round) => self.round_ended(ended).await,
                signal = self.signals.recv() => {
                    let signal = signal.unwrap_or(Signal::SignedOut);
                    if matches!(signal, Signal::SignedOut) {
                        self.leave().await;
                        break;
                    }
                    self.signal(signal).await;
                }
                Some(request) = self.requests.recv() => self.request(request),
                Ok(()) = self.written.changed() => {
                    self.debounce_at.get_or_insert_with(|| Instant::now() + DEBOUNCE);
                }
                () = wait_until(self.debounce_at) => self.debounce_due(),
                () = wait_until(self.retry_at) => {
                    self.retry_at = None;
                    self.wanted = true;
                }
                _ = fallback.tick() => {
                    self.wanted = true;
                    if self.signed_in {
                        let (registry, account, lane) = self.parts();
                        self.jobs.spawn(async move { refresh_turns(&registry, &account, &lane).await });
                    }
                }
                Some(job) = self.jobs.join_next(), if !self.jobs.is_empty() => job_ended(job),
            }
        }
        self.stop().await;
    }

    /// The debounce after a write ran out: a round is due if the server
    /// lacks any of the stream. One already due, for events the server
    /// pushed, stays due.
    fn debounce_due(&mut self) {
        self.debounce_at = None;
        self.wanted |= self.unsent() > 0;
    }

    /// What a background job of the engine needs.
    fn parts(&self) -> (Arc<Registry>, Arc<Account>, Arc<Lane>) {
        (
            Arc::clone(&self.registry),
            Arc::clone(&self.account),
            Arc::clone(&self.lane),
        )
    }

    /// How many of the Account's stream's events its server doesn't hold,
    /// as far as the engine knows.
    fn unsent(&self) -> u64 {
        let stream = self.account.stream;
        let last = self
            .registry
            .shared
            .store
            .read_now(move |reader| reader.last_sequence(stream))
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't count the events not yet sent");
                0
            });
        last.saturating_sub(self.lane.standing().held)
    }

    /// Starts a round if one is due and none runs. A turn waiting for one gets it
    /// at once, whatever the wait after a failure says. Signed out there is
    /// nothing to sync with, so the turns waiting go on without.
    fn start_round_if_due(&mut self) {
        if self.round.is_some() {
            return;
        }
        let catching_up = !self.waiting.is_empty();
        if !self.wanted && !catching_up {
            return;
        }
        if !self.signed_in {
            self.waiting.clear();
            self.wanted = false;
            return;
        }
        if !catching_up && self.retry_at.is_some() {
            return;
        }
        self.wanted = false;
        self.debounce_at = None;
        self.retry_at = None;
        let answering = mem::take(&mut self.waiting);
        let (registry, account, lane) = self.parts();
        let task = tokio::spawn(async move { round::run(&registry, &account, &lane).await });
        self.round = Some(Running { task, answering });
    }

    fn request(&mut self, request: Request) {
        match request {
            Request::CatchUp(answer) => self.waiting.push(answer),
        }
    }

    /// Takes in `signal` from the Account and marks a round as wanted where it
    /// calls for one.
    ///
    /// # Remarks
    ///
    /// A sign-in forgets the divergence and the removal cursor before the first
    /// round of the session, which would read them, and what another sign-in
    /// stored of shared events, which says nothing of this one's. An open push
    /// socket shows the server answers, so the wait after a failed round ends:
    /// it stands still while this Machine sleeps (ADR 0334). The run loop
    /// handles a sign-out itself.
    async fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::SignedIn => {
                let shared = &self.registry.shared;
                self.account.remember_last(&shared.store).await;
                round::clear_diverged(&self.registry, self.account.id).await;
                removal::forget_cursor(&self.registry, self.account.id).await;
                self.lane
                    .set_standing(|standing| *standing = Standing::default());
                self.signed_in = true;
                self.wanted = true;
                self.retry_at = None;
                self.backoff.reset();
            }
            Signal::SocketOpened => {
                self.wanted = true;
                self.retry_at = None;
                self.backoff.reset();
                let (registry, account, lane) = self.parts();
                self.jobs
                    .spawn(async move { socket_opened(&registry, &account, &lane).await });
            }
            Signal::Pushed(push) => self.pushed(push),
            Signal::SignedOut => {}
        }
    }

    /// The Account signed out: what the round had ingested is told to the
    /// UIs by a task of its own, which ends with the batch; no other
    /// Machine's turn holds a Task now; and, when the user signed out here,
    /// what the Account holds here goes. Signed out elsewhere, by another
    /// Machine or the server's operator, nothing goes: the Account waits to
    /// be signed in again or removed (ADR 0097).
    async fn leave(&mut self) {
        if let Some(running) = self.round.take() {
            running.task.abort();
        }
        self.waiting.clear();
        let tasks = self.lane.with_turns(RemoteTurns::clear);
        self.registry
            .shared
            .sync
            .close_lane(self.account.id, &self.lane);
        for task in tasks {
            self.registry.turns_changed(task).await;
        }
        if !self.account.is_leaving() {
            tracing::info!(account = %self.account.id, "stopped syncing an Account this Machine was signed out of elsewhere");
            return;
        }
        removal::leave_account(&self.registry, self.account.id).await;
        forget_leaving(&self.registry, self.account.id).await;
    }

    fn pushed(&mut self, push: Push) {
        let account = &self.account;
        match push {
            Push::Events => self.wanted = true,
            Push::TurnStarted { turn } => {
                if turn.machine == account.stream {
                    return;
                }
                let holder = Holder::from(&turn);
                if self
                    .lane
                    .with_turns(|turns| turns.started(TaskId::from_uuid(turn.task), holder))
                {
                    self.turns_changed(TaskId::from_uuid(turn.task));
                }
            }
            Push::TurnEnded { task, machine, .. } => {
                let task = TaskId::from_uuid(task);
                if self.lane.with_turns(|turns| turns.ended(task, machine)) {
                    self.turns_changed(task);
                }
            }
            Push::RunRequested { request } => {
                let (registry, account, lane) = self.parts();
                self.jobs.spawn(async move {
                    if !account.is_signed_in() {
                        return;
                    }
                    let session = ServerSession::from(&*account);
                    runs::start_requested(&registry, &session, &lane, request).await;
                });
            }
            Push::Typing {
                task,
                email,
                machine,
                typing,
            } => {
                if machine == account.stream || *account.email() == email {
                    return;
                }
                let registry = Arc::clone(&self.registry);
                self.jobs.spawn(async move {
                    registry
                        .typing(
                            TaskId::from_uuid(task),
                            email.as_str().to_owned(),
                            machine,
                            typing,
                        )
                        .await;
                });
            }
            // Signed out is the push task's to handle; anything newer than
            // this version is none of its business.
            _ => {}
        }
    }

    /// Tells `task` that the turns other Machines run changed.
    fn turns_changed(&mut self, task: TaskId) {
        let registry = Arc::clone(&self.registry);
        self.jobs
            .spawn(async move { registry.turns_changed(task).await });
    }

    async fn round_ended(&mut self, ended: Result<Outcome, JoinError>) {
        let Some(running) = self.round.take() else {
            return;
        };
        let synced = matches!(&ended, Ok(outcome) if outcome.trouble.is_none());
        match ended {
            Ok(outcome) => self.settle(outcome).await,
            // Cancelled: the engine stops or the Machine signed out.
            Err(error) if error.is_cancelled() => {}
            Err(error) => {
                tracing::error!(%error, "a sync round panicked");
                self.retry_at = Some(Instant::now() + self.backoff.next_wait());
            }
        }
        for turn in running.answering {
            // A turn that stopped waiting needs no answer.
            let _gone = turn.send(synced);
        }
    }

    /// Takes in how a round ended: the wait before the next, and what
    /// Settings says.
    async fn settle(&mut self, outcome: Outcome) {
        if matches!(outcome.trouble, Some(Trouble::SignedOut)) {
            // The Account forgets the Machine, and says so by signal.
            self.registry
                .shared
                .accounts
                .signed_out(&self.account)
                .await;
            return;
        }
        if let Some(held) = outcome.held {
            let before = self.lane.standing().held;
            self.lane.set_standing(|standing| standing.held = held);
            if held > before {
                remember_held(&self.registry, self.account.id, held).await;
                // A move waits for its new server to hold what moved.
                self.registry.shared.moves.wake();
            }
        }
        let problem = if let Some(Trouble::Problem(problem)) = outcome.trouble {
            let wait = self.backoff.next_wait();
            tracing::warn!(account = %self.account.id, %problem, ?wait, "a sync round didn't finish");
            self.retry_at = Some(Instant::now() + wait);
            Some(problem)
        } else {
            self.backoff.reset();
            self.lane
                .set_standing(|standing| standing.last_synced = Some(now()));
            if self.lane.take_left_run_requests() {
                let (registry, account, lane) = self.parts();
                self.jobs.spawn(async move {
                    if account.is_signed_in() {
                        runs::start_waiting(&registry, &ServerSession::from(&*account), &lane)
                            .await;
                    }
                });
            }
            None
        };
        let standing = self.lane.standing();
        self.account.set_sync(SyncStatus {
            last_synced: standing.last_synced,
            problem,
            unsent: self.unsent(),
        });
    }

    async fn stop(mut self) {
        if let Some(running) = self.round.take() {
            running.task.abort();
            // Cancelled; nothing to read.
            let _cancelled = running.task.await;
        }
        self.jobs.abort_all();
        while let Some(job) = self.jobs.join_next().await {
            job_ended(job);
        }
        self.registry
            .shared
            .sync
            .close_lane(self.account.id, &self.lane);
    }
}

/// Logs a background job that panicked. One that was cancelled as the
/// engine stops, or that finished, has nothing to say.
fn job_ended(job: Result<(), JoinError>) {
    if let Err(error) = job
        && error.is_panic()
    {
        tracing::error!(%error, "a background job of the sync engine panicked");
    }
}

/// What a round in flight ends with, never without one. Cancel safe.
async fn finished(round: &mut Option<Running>) -> Result<Outcome, JoinError> {
    match round {
        Some(running) => (&mut running.task).await,
        None => pending().await,
    }
}

/// What a socket that just opened means: the Account's Machines may have
/// been renamed, turns may have started and ended, and Runs may have been
/// asked for, while it wasn't. Refreshes `account`, so that Tasks at work
/// elsewhere are shown with their Machines' names, then `lane`'s turns through
/// `registry`, and starts the Runs waiting.
async fn socket_opened(registry: &Arc<Registry>, account: &Arc<Account>, lane: &Arc<Lane>) {
    account.refresh().await;
    refresh_turns(registry, account, lane).await;
    if account.is_signed_in() {
        runs::start_waiting(registry, &ServerSession::from(&**account), lane).await;
    }
}

/// Learns which turns the Account's other Machines run now, and tells the
/// Tasks whose turn changed.
async fn refresh_turns(registry: &Arc<Registry>, account: &Arc<Account>, lane: &Arc<Lane>) {
    if !account.is_signed_in() {
        return;
    }
    let running = match account.client().turns(account.token()).await {
        Ok(running) => running,
        Err(error) => {
            tracing::warn!(%error, "couldn't ask the Sync server which turns run");
            return;
        }
    };
    let own = account.stream;
    let turns: HashMap<TaskId, Holder> = running
        .turns
        .iter()
        .filter(|turn| turn.machine != own)
        .map(|turn| (TaskId::from_uuid(turn.task), Holder::from(turn)))
        .collect();
    let changed = lane.with_turns(|known| known.replace(turns));
    for task in changed {
        registry.turns_changed(task).await;
    }
}

/// Now, in milliseconds since the Unix epoch.
fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::time::Instant;

    use super::{Engine, Signal};
    use crate::layout::Layout;
    use crate::registry::{Registry, Shared};
    use crate::store::StoreHandle;

    /// An engine of an Account signed in to a server nobody answers, keeping
    /// its files under `path`.
    async fn engine(path: PathBuf) -> Engine {
        let layout = Layout::new(path.clone(), path.clone());
        let saved = serde_json::json!({"version": 2, "accounts": [{
            "server": "http://127.0.0.1:9",
            "email": "ada@example.com",
            "account": "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07",
            "token": "secret-token",
            "stream": "67e55044-10b1-426f-9247-bb680e5fe0c8",
        }]});
        fs::write(layout.accounts(), saved.to_string()).unwrap();
        let (store, _thread) = StoreHandle::open(&path.join("concierge.db")).unwrap();
        let shared = Shared::for_tests(store, layout, path, "none in this test", 0);
        let registry = Arc::new(Registry::new(shared));
        let account = registry.shared.accounts.all().remove(0);
        Engine::new(Arc::clone(&registry), account).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_round_already_due_stays_due_when_the_debounce_finds_nothing_unsent() {
        let directory = tempfile::tempdir().unwrap();
        let mut engine = engine(directory.path().to_owned()).await;
        engine.wanted = true;

        engine.debounce_due();

        assert!(engine.wanted);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_open_push_socket_ends_the_wait_after_a_failed_round() {
        let directory = tempfile::tempdir().unwrap();
        let mut engine = engine(directory.path().to_owned()).await;
        engine.backoff.next_wait();
        engine.backoff.next_wait();
        engine.retry_at = Some(Instant::now() + Duration::from_mins(1));

        engine.signal(Signal::SocketOpened).await;

        assert!(engine.retry_at.is_none());
        assert!(engine.backoff.next_wait() <= Duration::from_secs(1));
    }
}
