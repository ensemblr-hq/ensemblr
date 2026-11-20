//! What the sync engines share with the rest of the daemon: for each
//! Account, who runs a turn elsewhere, how far its Sync server holds the
//! Account's stream, and the way a turn asks for a round before it starts.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use concierge_core::{AccountId, TaskId};
use ensemblr_sync::wire::{RunRequestId, TURN_RENEW_EVERY};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::timeout;

use super::turns::RemoteTurns;

/// What the rest of the daemon asks the sync engine for.
#[derive(Debug)]
pub(super) enum Request {
    /// Run a round that starts from now, and answer once it ends.
    CatchUp(oneshot::Sender<bool>),
}

/// How often a round compares the Projects' Instructions and Memory with the
/// log when nothing says they changed. Every file of every Project is read
/// for it, so it isn't done at each round.
const FILES_PASS_EVERY: Duration = Duration::from_secs(30);

/// When a round last compared the Projects' files with the log.
#[derive(Debug, Default)]
struct FilesPass {
    last: Option<Instant>,
    /// A Project's file arrived from another Machine since.
    arrived: bool,
}

impl FilesPass {
    /// Whether a pass is due at `now`, which counts it as started if so.
    fn due(&mut self, now: Instant) -> bool {
        let due = self.arrived
            || self
                .last
                .is_none_or(|last| now.saturating_duration_since(last) >= FILES_PASS_EVERY);
        if due {
            self.arrived = false;
            self.last = Some(now);
        }
        due
    }
}

/// How far an Account's engine has got with its Sync server.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Standing {
    /// The highest sequence number of the Account's stream the server
    /// holds, as the last answer said.
    pub(super) held: u64,
    /// How far this Machine stored the events other Accounts share with it
    /// (ADR 0066): the `shared_through` of the last pull whose shared
    /// events it stored, for the next pull to tell the server. Kept in
    /// memory only; a daemon that restarts is sent them again.
    pub(super) shared_applied: Option<u64>,
    /// When the last round that went through ended, in milliseconds since
    /// the Unix epoch.
    pub(super) last_synced: Option<i64>,
}

/// The sync engines' shared state, one per daemon.
#[derive(Debug)]
pub(crate) struct Hub {
    /// What each signed-in Account's engine keeps, while it runs.
    lanes: Mutex<HashMap<AccountId, Arc<Lane>>>,
    /// The Projects' files pass: one for every Account, since one pass
    /// reads every Project.
    files: Mutex<FilesPass>,
    /// How often a turn renews its lease.
    renew_every: Duration,
    /// How often a message held for another Machine's turn asks again.
    held_retry_every: Duration,
    stopped: watch::Sender<bool>,
}

/// What one Account's engine shares with the rest of the daemon.
#[derive(Debug)]
pub(crate) struct Lane {
    requests: mpsc::UnboundedSender<Request>,
    turns: Mutex<RemoteTurns>,
    standing: Mutex<Standing>,
    /// The run requests this Machine took lately, and whether each is
    /// settled, so one the server delivers twice starts one Run.
    taken: Mutex<VecDeque<(RunRequestId, bool)>>,
    /// A run request was left for the server's next delivery since the
    /// engine last asked for the waiting ones.
    left: AtomicBool,
}

/// How many run requests the hub remembers having taken.
const TAKEN_KEPT: usize = 256;

/// How often a message held for another Machine's turn asks the server
/// again whether that turn is over, in case the push that says so was
/// missed.
const HELD_RETRY_EVERY: Duration = Duration::from_secs(30);

/// What the hub says of a run request the server delivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Delivery {
    /// A Run starts for it now.
    Fresh,
    /// An earlier delivery of it is starting a Run, and answers the server
    /// itself.
    InFlight,
    /// An earlier delivery settled it: its Run started, or it can never
    /// start one.
    Settled,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            lanes: Mutex::default(),
            files: Mutex::default(),
            renew_every: TURN_RENEW_EVERY,
            held_retry_every: HELD_RETRY_EVERY,
            stopped: watch::channel(false).0,
        }
    }
}

impl Lane {
    /// A lane and what its engine reads [`Request`]s from.
    pub(super) fn new() -> (Self, mpsc::UnboundedReceiver<Request>) {
        let (requests, inbox) = mpsc::unbounded_channel();
        (
            Self {
                requests,
                turns: Mutex::default(),
                standing: Mutex::default(),
                taken: Mutex::default(),
                left: AtomicBool::new(false),
            },
            inbox,
        )
    }

    /// Has the engine run a round that starts now and waits for it, for at
    /// most `within`. Returns whether a round ended in time and synced; a
    /// turn that gave up waiting goes on without it. An engine that doesn't
    /// run answers at once.
    pub(crate) async fn catch_up(&self, within: Duration) -> bool {
        let (answer, answered) = oneshot::channel();
        if self.requests.send(Request::CatchUp(answer)).is_err() {
            return false;
        }
        matches!(timeout(within, answered).await, Ok(Ok(true)))
    }

    /// Reads or changes who runs turns elsewhere in the Account.
    pub(crate) fn with_turns<T>(&self, change: impl FnOnce(&mut RemoteTurns) -> T) -> T {
        change(&mut lock(&self.turns))
    }

    /// How far the engine has got.
    pub(super) fn standing(&self) -> Standing {
        *lock(&self.standing)
    }

    /// Changes how far the engine has got.
    pub(super) fn set_standing(&self, change: impl FnOnce(&mut Standing)) {
        change(&mut lock(&self.standing));
    }

    /// Remembers that a Run starts for the request `id`, and says whether
    /// this delivery of it is the one to start it.
    pub(super) fn take_run_request(&self, id: RunRequestId) -> Delivery {
        let mut taken = lock(&self.taken);
        if let Some((_, settled)) = taken.iter().find(|(known, _)| *known == id) {
            return if *settled {
                Delivery::Settled
            } else {
                Delivery::InFlight
            };
        }
        if taken.len() == TAKEN_KEPT {
            taken.pop_front();
        }
        taken.push_back((id, false));
        Delivery::Fresh
    }

    /// The request `id` is settled: its Run started, or it can never start
    /// one, so the server may forget it.
    pub(super) fn settle_run_request(&self, id: RunRequestId) {
        if let Some((_, settled)) = lock(&self.taken).iter_mut().find(|(known, _)| *known == id) {
            *settled = true;
        }
    }

    /// Forgets the request `id`, as one whose Run couldn't start for now
    /// is left to the server's next delivery.
    pub(super) fn untake_run_request(&self, id: RunRequestId) {
        lock(&self.taken).retain(|(known, _)| *known != id);
        self.leave_run_requests();
    }

    /// Has the engine ask for the waiting run requests after the next round
    /// that syncs, as one that asked and failed must.
    pub(super) fn leave_run_requests(&self) {
        self.left.store(true, Ordering::Release);
    }

    /// Whether a run request was left since the last call. The server
    /// delivers one again only when the push socket opens, so the engine
    /// asks for the waiting ones itself once a round syncs (ADR 0078).
    pub(super) fn take_left_run_requests(&self) -> bool {
        self.left.swap(false, Ordering::AcqRel)
    }
}

impl Hub {
    /// This hub with turns renewing their lease every `every`, if that is
    /// given, instead of as often as the server expects.
    pub(crate) fn with_renewal(self, every: Option<Duration>) -> Self {
        Self {
            renew_every: every.unwrap_or(TURN_RENEW_EVERY),
            ..self
        }
    }

    /// How often a turn renews its lease.
    pub(crate) const fn renew_every(&self) -> Duration {
        self.renew_every
    }

    /// This hub having held messages ask again every `every`, if that is
    /// given, instead of every half minute.
    pub(crate) fn with_held_retry(self, every: Option<Duration>) -> Self {
        Self {
            held_retry_every: every.unwrap_or(HELD_RETRY_EVERY),
            ..self
        }
    }

    /// How often a message held for another Machine's turn asks again.
    pub(crate) const fn held_retry_every(&self) -> Duration {
        self.held_retry_every
    }

    /// Opens `account`'s lane for its engine, in place of any before it,
    /// and returns it with what the engine reads [`Request`]s from.
    pub(super) fn open_lane(
        &self,
        account: AccountId,
    ) -> (Arc<Lane>, mpsc::UnboundedReceiver<Request>) {
        let (lane, inbox) = Lane::new();
        let lane = Arc::new(lane);
        lock(&self.lanes).insert(account, Arc::clone(&lane));
        (lane, inbox)
    }

    /// Closes `account`'s lane, if it is still `lane`, as its engine ends.
    pub(super) fn close_lane(&self, account: AccountId, lane: &Arc<Lane>) {
        let mut lanes = lock(&self.lanes);
        if lanes
            .get(&account)
            .is_some_and(|open| Arc::ptr_eq(open, lane))
        {
            lanes.remove(&account);
        }
    }

    /// `account`'s lane, while its engine runs.
    pub(crate) fn lane(&self, account: AccountId) -> Option<Arc<Lane>> {
        lock(&self.lanes).get(&account).cloned()
    }

    /// Has `account`'s engine run a round that starts now and waits for it,
    /// for at most `within`; see [`Lane::catch_up`]: returns whether a round
    /// ended in time and synced. Without an engine for it, answers at once.
    pub(crate) async fn catch_up(&self, account: AccountId, within: Duration) -> bool {
        match self.lane(account) {
            Some(lane) => lane.catch_up(within).await,
            None => false,
        }
    }

    /// Who runs a turn in `task` on another Machine, if another does, and
    /// through which Account.
    pub(crate) fn holder(&self, task: TaskId) -> Option<(AccountId, super::turns::Holder)> {
        let lanes: Vec<(AccountId, Arc<Lane>)> = lock(&self.lanes)
            .iter()
            .map(|(account, lane)| (*account, Arc::clone(lane)))
            .collect();
        lanes.into_iter().find_map(|(account, lane)| {
            lane.with_turns(|turns| turns.holder(task).cloned())
                .map(|holder| (account, holder))
        })
    }

    /// Forgets that a turn runs in `task` elsewhere, in every Account.
    pub(crate) fn forget_turn(&self, task: TaskId) {
        let lanes: Vec<Arc<Lane>> = lock(&self.lanes).values().cloned().collect();
        for lane in lanes {
            lane.with_turns(|turns| turns.forget(task));
        }
    }

    /// The name of the Machine that runs a turn in `task`, if another does.
    pub(crate) fn remote_turn(&self, task: TaskId) -> Option<String> {
        self.holder(task).map(|(_, holder)| holder.name)
    }

    /// A Project's file arrived from another Machine, so the next round
    /// compares the Projects' files with the log at once.
    pub(super) fn project_file_arrived(&self) {
        lock(&self.files).arrived = true;
    }

    /// Whether this round compares the Projects' files with the log: at
    /// most every half minute, and at once after a Project's file arrived.
    pub(super) fn files_pass_due(&self, now: Instant) -> bool {
        lock(&self.files).due(now)
    }

    /// Tells the engine and everything waiting on it that the daemon stops.
    pub(crate) fn stop(&self) {
        self.stopped.send_replace(true);
    }

    /// Whether the daemon has begun to stop, and a way to wait for it. Its
    /// `changed` answers at once when the stop began before it was taken,
    /// as for an engine that starts while the daemon stops.
    pub(crate) fn stopping(&self) -> watch::Receiver<bool> {
        let mut stopping = self.stopped.subscribe();
        if *stopping.borrow() {
            stopping.mark_changed();
        }
        stopping
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use concierge_core::AccountId;
    use ensemblr_sync::wire::RunRequestId;
    use tokio::time::timeout;
    use uuid::Uuid;

    use super::{Delivery, FILES_PASS_EVERY, FilesPass, Hub, Lane, Request, TAKEN_KEPT};

    fn request(n: u128) -> RunRequestId {
        RunRequestId::from_uuid(Uuid::from_u128(n))
    }

    fn account(n: u128) -> AccountId {
        AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
    }

    #[tokio::test]
    async fn a_turn_waiting_for_a_round_goes_on_once_the_engine_answers() {
        let hub = Hub::default();
        let (_lane, mut requests) = hub.open_lane(account(1));
        let engine = tokio::spawn(async move {
            let Some(Request::CatchUp(answer)) = requests.recv().await else {
                panic!("no request came");
            };
            answer.send(true).unwrap();
        });

        assert!(hub.catch_up(account(1), Duration::from_secs(5)).await);
        engine.await.unwrap();
    }

    #[tokio::test]
    async fn a_turn_waiting_for_a_round_that_failed_is_told_it_did_not_catch_up() {
        let hub = Hub::default();
        let (_lane, mut requests) = hub.open_lane(account(1));
        let engine = tokio::spawn(async move {
            let Some(Request::CatchUp(answer)) = requests.recv().await else {
                panic!("no request came");
            };
            answer.send(false).unwrap();
        });

        assert!(!hub.catch_up(account(1), Duration::from_secs(5)).await);
        engine.await.unwrap();
    }

    #[tokio::test]
    async fn a_turn_whose_engine_never_answers_gives_up_after_its_patience() {
        let hub = Hub::default();
        let (_lane, _requests) = hub.open_lane(account(1));

        assert!(!hub.catch_up(account(1), Duration::from_millis(50)).await);
    }

    #[tokio::test]
    async fn a_turn_without_an_engine_goes_on_at_once() {
        let hub = Hub::default();
        let (lane, requests) = hub.open_lane(account(1));
        drop(requests);

        assert!(!hub.catch_up(account(1), Duration::from_secs(5)).await);
        hub.close_lane(account(1), &lane);
        assert!(!hub.catch_up(account(1), Duration::from_secs(5)).await);
        assert!(!hub.catch_up(account(2), Duration::from_secs(5)).await);
    }

    #[tokio::test]
    async fn an_engine_that_starts_waiting_after_the_stop_still_hears_it() {
        let hub = Hub::default();
        let mut before = hub.stopping();
        assert!(!before.has_changed().unwrap());

        hub.stop();
        let mut after = hub.stopping();

        for stopping in [&mut before, &mut after] {
            timeout(Duration::from_secs(5), stopping.changed())
                .await
                .expect("the stop to be heard")
                .unwrap();
            assert!(*stopping.borrow());
        }
    }

    #[test]
    fn a_run_request_the_server_delivers_twice_starts_one_run() {
        let (hub, _requests) = Lane::new();

        assert_eq!(hub.take_run_request(request(1)), Delivery::Fresh);
        assert_eq!(hub.take_run_request(request(1)), Delivery::InFlight);
        hub.settle_run_request(request(1));
        assert_eq!(hub.take_run_request(request(1)), Delivery::Settled);
        assert_eq!(hub.take_run_request(request(2)), Delivery::Fresh);
    }

    #[test]
    fn the_run_requests_remembered_are_the_latest_ones() {
        let (hub, _requests) = Lane::new();
        for n in 0..=TAKEN_KEPT as u128 {
            assert_eq!(hub.take_run_request(request(n)), Delivery::Fresh);
        }

        // The oldest was forgotten to make room; the newest is kept.
        assert_eq!(hub.take_run_request(request(0)), Delivery::Fresh);
        assert_eq!(
            hub.take_run_request(request(TAKEN_KEPT as u128)),
            Delivery::InFlight
        );
    }

    #[test]
    fn a_run_request_that_didnt_start_is_taken_again_when_the_server_delivers_it_again() {
        let (hub, _requests) = Lane::new();
        assert_eq!(hub.take_run_request(request(1)), Delivery::Fresh);

        hub.untake_run_request(request(1));

        assert_eq!(hub.take_run_request(request(1)), Delivery::Fresh);
    }

    #[test]
    fn a_run_request_left_for_later_has_the_engine_ask_for_the_waiting_ones_once() {
        let (hub, _requests) = Lane::new();
        assert!(!hub.take_left_run_requests());
        assert_eq!(hub.take_run_request(request(1)), Delivery::Fresh);

        hub.untake_run_request(request(1));

        assert!(hub.take_left_run_requests());
        assert!(!hub.take_left_run_requests());
        // The ask failed: the next round that syncs asks again.
        hub.leave_run_requests();
        assert!(hub.take_left_run_requests());
    }

    #[test]
    fn the_files_are_compared_with_the_log_at_most_every_half_minute() {
        let mut pass = FilesPass::default();
        let start = std::time::Instant::now();

        assert!(pass.due(start), "the first round compares them");
        assert!(!pass.due(start + Duration::from_secs(1)));
        assert!(!pass.due(start + FILES_PASS_EVERY.saturating_sub(Duration::from_millis(1))));
        assert!(pass.due(start + FILES_PASS_EVERY));
    }

    #[test]
    fn a_project_file_from_another_machine_is_compared_at_once() {
        let hub = Hub::default();
        let start = std::time::Instant::now();
        assert!(hub.files_pass_due(start));
        assert!(!hub.files_pass_due(start + Duration::from_secs(1)));

        hub.project_file_arrived();

        assert!(hub.files_pass_due(start + Duration::from_secs(2)));
        assert!(!hub.files_pass_due(start + Duration::from_secs(3)));
    }

    #[test]
    fn who_runs_a_turn_elsewhere_is_what_the_hub_last_heard() {
        use concierge_core::{MachineId, TaskId};

        use crate::sync::turns::Holder;

        let hub = Hub::default();
        let task = TaskId::from_uuid(Uuid::from_u128(9));
        assert_eq!(hub.remote_turn(task), None);
        let (_one, _requests) = hub.open_lane(account(1));
        let (two, _requests) = hub.open_lane(account(2));

        two.with_turns(|turns| {
            turns.started(
                task,
                Holder {
                    machine: MachineId::from_uuid(Uuid::from_u128(3)),
                    name: "laptop".to_owned(),
                    email: None,
                },
            )
        });

        assert_eq!(hub.remote_turn(task).as_deref(), Some("laptop"));
        assert_eq!(
            hub.holder(task).map(|(account, _)| account),
            Some(account(2))
        );
        hub.forget_turn(task);
        assert_eq!(hub.remote_turn(task), None);
    }
}
