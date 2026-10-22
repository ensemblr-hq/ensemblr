//! The sync engine: one task that decides when a round runs, keeps who runs
//! turns elsewhere, and starts the Runs other Machines ask for (ADR 0073,
//! 0077, 0078).
//!
//! A round starts when the daemon starts signed in, when the push socket
//! opens, when the server pushes `Events`, a second after this Machine
//! writes events, when a turn asks to catch up, and every five minutes. At
//! most one runs at a time. One that fails is tried again after the growing
//! wait of the push socket.

use std::collections::HashMap;
use std::future::pending;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::TaskId;
use concierge_protocol::SyncStatus;
use concierge_store::Reader;
use concierge_sync::wire::Push;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinError, JoinHandle, JoinSet};
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep_until};

use super::backoff::Backoff;
use super::hub::{Request, Standing};
use super::removal;
use super::round::{self, Outcome, Trouble};
use super::runs;
use super::turns::{Holder, RemoteTurns};
use crate::account::Signal;
use crate::registry::Registry;

/// How long after this Machine writes events a round sends them, so a burst
/// of them goes in one round.
const DEBOUNCE: Duration = Duration::from_secs(1);

/// How often a round runs whatever was pushed, in case a push was missed.
const FALLBACK_EVERY: Duration = Duration::from_mins(5);

/// Starts the engine. It runs until the daemon begins to stop.
pub(crate) fn spawn(registry: Arc<Registry>) -> JoinHandle<()> {
    let signals = registry.shared.account.take_signals();
    let requests = registry.shared.sync.take_requests();
    tokio::spawn(async move {
        let (Some(signals), Some(requests)) = (signals, requests) else {
            tracing::error!("the sync engine was started twice");
            return;
        };
        // The trigger engine reads the Automations as this Machine left them
        // before anything comes down, so what another Machine changed
        // meanwhile reaches it as a change: a schedule turned on or rewritten
        // there counts from then (ADR 0092). Answered once that read is done,
        // and at once without a trigger engine.
        registry.shared.triggers.reload(None).await;
        Engine::new(registry, signals, requests).run().await;
    })
}

/// A round in flight.
struct Running {
    task: JoinHandle<Outcome>,
    /// The turns waiting for it to end.
    answering: Vec<oneshot::Sender<()>>,
}

struct Engine {
    registry: Arc<Registry>,
    signals: mpsc::UnboundedReceiver<Signal>,
    requests: mpsc::UnboundedReceiver<Request>,
    /// Whether this Machine is signed in, as the Account last said.
    signed_in: bool,
    round: Option<Running>,
    /// Turns that asked for a round that starts after their ask.
    waiting: Vec<oneshot::Sender<()>>,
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
    fn new(
        registry: Arc<Registry>,
        signals: mpsc::UnboundedReceiver<Signal>,
        requests: mpsc::UnboundedReceiver<Request>,
    ) -> Self {
        Self {
            registry,
            signals,
            requests,
            signed_in: false,
            round: None,
            waiting: Vec::new(),
            wanted: false,
            debounce_at: None,
            retry_at: None,
            backoff: Backoff::default(),
            jobs: JoinSet::new(),
        }
    }

    async fn run(mut self) {
        let shared = Arc::clone(&self.registry.shared);
        let mut stopping = shared.sync.stopping();
        let mut fallback = interval_at(Instant::now() + FALLBACK_EVERY, FALLBACK_EVERY);
        fallback.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            self.start_round_if_due();
            tokio::select! {
                // The daemon stopping, or the hub gone: either way, end.
                _ = stopping.changed() => break,
                ended = finished(&mut self.round) => self.round_ended(ended).await,
                Some(signal) = self.signals.recv() => self.signal(signal).await,
                Some(request) = self.requests.recv() => self.request(request),
                () = shared.store.written() => {
                    self.debounce_at.get_or_insert_with(|| Instant::now() + DEBOUNCE);
                }
                () = alarm(self.debounce_at) => {
                    self.debounce_at = None;
                    self.wanted = true;
                }
                () = alarm(self.retry_at) => {
                    self.retry_at = None;
                    self.wanted = true;
                }
                _ = fallback.tick() => {
                    self.wanted = true;
                    if self.signed_in {
                        let registry = Arc::clone(&self.registry);
                        self.jobs.spawn(async move { refresh_turns(&registry).await });
                    }
                }
                Some(job) = self.jobs.join_next(), if !self.jobs.is_empty() => job_ended(job),
            }
        }
        self.stop().await;
    }

    /// Starts a round if one is due and none runs. A turn waiting for one
    /// gets it at once, whatever the wait after a failure says.
    fn start_round_if_due(&mut self) {
        if self.round.is_some() {
            return;
        }
        let catching_up = !self.waiting.is_empty();
        if !self.wanted && !catching_up {
            return;
        }
        if !self.signed_in {
            // Nothing to sync with: the turns waiting go on without.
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
        let registry = Arc::clone(&self.registry);
        let task = tokio::spawn(async move { round::run(&registry).await });
        self.round = Some(Running { task, answering });
    }

    fn request(&mut self, request: Request) {
        match request {
            Request::CatchUp(answer) => self.waiting.push(answer),
        }
    }

    async fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::SignedIn => {
                let shared = &self.registry.shared;
                shared.account.remember_last(&shared.store).await;
                // Before the first round of the session, which would read it.
                round::clear_diverged(&self.registry).await;
                removal::forget_cursor(&self.registry).await;
                // What another sign-in stored of shared events says nothing
                // of this one's.
                self.registry
                    .shared
                    .sync
                    .set_standing(|standing| *standing = Standing::default());
                self.signed_in = true;
                self.wanted = true;
                self.retry_at = None;
                self.backoff.reset();
            }
            Signal::SignedOut => {
                self.signed_out();
                round::clear_diverged(&self.registry).await;
                removal::forget_cursor(&self.registry).await;
            }
            Signal::SocketOpened => {
                self.wanted = true;
                let registry = Arc::clone(&self.registry);
                self.jobs
                    .spawn(async move { socket_opened(&registry).await });
            }
            Signal::Pushed(push) => self.pushed(push),
        }
    }

    fn signed_out(&mut self) {
        self.signed_in = false;
        self.wanted = false;
        self.retry_at = None;
        self.debounce_at = None;
        // What the round had ingested is told to the UIs by a task of its
        // own, which ends with the batch.
        if let Some(running) = self.round.take() {
            running.task.abort();
        }
        self.waiting.clear();
        let shared = &self.registry.shared;
        shared
            .sync
            .set_standing(|standing| *standing = Standing::default());
        // No other Machine's turn holds a Task now, so what waits for one
        // can go.
        let tasks = shared.sync.with_turns(RemoteTurns::clear);
        for task in tasks {
            self.turns_changed(task);
        }
    }

    fn pushed(&mut self, push: Push) {
        let shared = &self.registry.shared;
        match push {
            Push::Events => self.wanted = true,
            Push::TurnStarted { turn } => {
                if turn.machine == shared.store.machine() {
                    return;
                }
                let holder = Holder::from(&turn);
                if shared
                    .sync
                    .with_turns(|turns| turns.started(turn.task, holder))
                {
                    self.turns_changed(turn.task);
                }
            }
            Push::TurnEnded { task, machine, .. } => {
                if shared.sync.with_turns(|turns| turns.ended(task, machine)) {
                    self.turns_changed(task);
                }
            }
            Push::RunRequested { request } => {
                let registry = Arc::clone(&self.registry);
                self.jobs.spawn(async move {
                    let Some((client, token)) = registry.shared.account.session().await else {
                        return;
                    };
                    runs::start_requested(&registry, &client, &token, request).await;
                });
            }
            Push::Typing {
                task,
                email,
                machine,
                typing,
            } => {
                let mine = shared.account.me().is_some_and(|me| me.email == email);
                if machine == shared.store.machine() || mine {
                    return;
                }
                let registry = Arc::clone(&self.registry);
                self.jobs.spawn(async move {
                    registry
                        .typing(task, email.as_str().to_owned(), machine, typing)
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
            let _gone = turn.send(());
        }
    }

    /// Takes in how a round ended: the wait before the next, and what
    /// Settings says.
    async fn settle(&mut self, outcome: Outcome) {
        let shared = Arc::clone(&self.registry.shared);
        if let Some(Trouble::SignedOut(token)) = &outcome.trouble {
            // The Account forgets the Machine, and says so by signal.
            shared.account.signed_out(token).await;
            return;
        }
        if let Some(held) = outcome.held {
            shared.sync.set_standing(|standing| standing.held = held);
        }
        let problem = if let Some(Trouble::Problem(problem)) = outcome.trouble {
            let wait = self.backoff.next_wait();
            tracing::warn!(%problem, ?wait, "a sync round didn't finish");
            self.retry_at = Some(Instant::now() + wait);
            Some(problem)
        } else {
            self.backoff.reset();
            shared
                .sync
                .set_standing(|standing| standing.last_synced = Some(now()));
            None
        };
        let standing = shared.sync.standing();
        let last = shared
            .store
            .read(Reader::last_own_sequence)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't count the events not yet sent");
                standing.held
            });
        shared
            .account
            .set_sync(SyncStatus {
                last_synced: standing.last_synced,
                problem,
                unsent: last.saturating_sub(standing.held),
            })
            .await;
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

/// Resolves at `deadline`, never without one. Cancel safe.
async fn alarm(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => pending().await,
    }
}

/// What a socket that just opened means: the Account's Machines may have
/// been renamed, turns may have started and ended, and Runs may have been
/// asked for, while it wasn't.
async fn socket_opened(registry: &Arc<Registry>) {
    // Refreshes the names of the Machines, which Tasks at work elsewhere
    // are shown with.
    let _status = registry.shared.account.status().await;
    refresh_turns(registry).await;
    runs::start_waiting(registry).await;
}

/// Learns which turns other Machines run now, and tells the Tasks whose
/// turn changed.
async fn refresh_turns(registry: &Arc<Registry>) {
    let shared = &registry.shared;
    let Some((client, token)) = shared.account.session().await else {
        return;
    };
    let running = match client.turns(&token).await {
        Ok(running) => running,
        Err(error) => {
            tracing::warn!(%error, "couldn't ask the Sync server which turns run");
            return;
        }
    };
    let own = shared.store.machine();
    let turns: HashMap<TaskId, Holder> = running
        .turns
        .iter()
        .filter(|turn| turn.machine != own)
        .map(|turn| (turn.task, Holder::from(turn)))
        .collect();
    let changed = shared.sync.with_turns(|known| known.replace(turns));
    for task in changed {
        registry.turns_changed(task).await;
    }
}

/// Now, in milliseconds since the Unix epoch.
fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
