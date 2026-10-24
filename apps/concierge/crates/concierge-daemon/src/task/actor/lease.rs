//! The lease on the Task's turn while turns run here, and what follows a
//! turn: its files going up, its events going to the server, and the lease
//! going back (ADR 0077).
//!
//! The lease follows the local work, not each turn. A turn that ends with
//! messages still waiting for `claude`, a model restart under way or
//! Subagents still running leaves the Task at work, so the lease stays. Once
//! the Task is idle, the lease is parked while the files of the turns that
//! ended go up and their events reach the server, and only then released, so
//! the Machine that takes the turn next finds them. A turn that starts
//! meanwhile takes the parked lease back instead of claiming another, and a
//! release that is still waiting for the files finds nothing left to release.

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use concierge_core::TaskId;
use concierge_store::Thing;
use tokio::sync::watch;
use tokio::time::timeout;

use super::{Actor, Command};
use crate::registry::Shared;
use crate::sync::turns::{self, Claim, Holder, Lease, Lost};
use crate::sync::{self, files};

/// How long the events of a turn that ended get to reach the server before
/// its lease is let go anyway. A server that doesn't answer lets the lease
/// run out by itself.
const PUSH_PATIENCE: Duration = Duration::from_secs(10);

/// How long stopping a Task waits for what its last turn left to do: its
/// files going up. Letting its lease go back isn't part of it.
const FINISH_PATIENCE: Duration = Duration::from_secs(5);

/// The lease of a turn that ended, until it is released or a turn takes it
/// back.
#[derive(Debug, Default)]
struct Parked {
    /// Which parking the lease is in, so a release that waited for the
    /// files of an earlier turn doesn't let go of a lease parked since.
    generation: u64,
    lease: Option<Lease>,
}

/// Where the lease of a turn that ended waits for the files of the turns
/// that ended to go up.
#[derive(Debug, Default)]
pub(super) struct Parking {
    slot: Mutex<Parked>,
    /// Held while a lease is let go of on the server, so a claim made right
    /// after doesn't have its lease deleted by the release that follows it.
    releasing: tokio::sync::Mutex<()>,
}

impl Parking {
    /// Parks `lease`. Returns which parking it is.
    fn park(&self, lease: Lease) -> u64 {
        let mut slot = lock(&self.slot);
        slot.generation += 1;
        slot.lease = Some(lease);
        slot.generation
    }

    /// Takes the parked lease back for a turn that starts, if there is one,
    /// after any release of another lease that is under way.
    pub(super) async fn take_back(&self) -> Option<Lease> {
        let _after_the_release = self.releasing.lock().await;
        lock(&self.slot).lease.take()
    }

    /// Lets go of the lease parked as `generation`, if it is still there.
    async fn release(&self, generation: u64) {
        let _releasing = self.releasing.lock().await;
        let lease = {
            let mut slot = lock(&self.slot);
            if slot.generation == generation {
                slot.lease.take()
            } else {
                None
            }
        };
        if let Some(lease) = lease {
            lease.release().await;
        }
    }

    /// Lets go of whatever lease is parked.
    async fn release_any(&self) {
        let _releasing = self.releasing.lock().await;
        let lease = lock(&self.slot).lease.take();
        if let Some(lease) = lease {
            lease.release().await;
        }
    }

    /// Drops the parked lease if it is the one numbered `epoch`, as when the
    /// server says it was lost. Returns whether it was.
    fn forget(&self, epoch: u64) -> bool {
        let mut slot = lock(&self.slot);
        if slot
            .lease
            .as_ref()
            .is_some_and(|lease| lease.epoch() == epoch)
        {
            slot.lease = None;
            true
        } else {
            false
        }
    }
}

/// The uploads of the turns that ended, which the lease waits for.
#[derive(Debug)]
pub(super) struct Uploads {
    /// How many are under way or waiting. Counted before they are spawned,
    /// so a release that is spawned after them can't miss them.
    running: watch::Sender<usize>,
    /// Held while one goes up, so two uploads of one Task never overlap.
    gate: tokio::sync::Mutex<()>,
}

impl Default for Uploads {
    fn default() -> Self {
        Self {
            running: watch::channel(0).0,
            gate: tokio::sync::Mutex::default(),
        }
    }
}

/// One upload under way. Dropping it, as when the upload is aborted, ends
/// it.
struct Upload(Arc<Uploads>);

impl Uploads {
    fn begin(self: &Arc<Self>) -> Upload {
        self.running.send_modify(|running| *running += 1);
        Upload(Arc::clone(self))
    }

    /// Resolves once none is under way.
    async fn all_done(&self) {
        let mut running = self.running.subscribe();
        // The sender is `self`'s, which outlives the wait.
        let _done = running.wait_for(|running| *running == 0).await;
    }
}

impl Drop for Upload {
    fn drop(&mut self) {
        self.0
            .running
            .send_modify(|running| *running = running.saturating_sub(1));
    }
}

/// Takes the turn of `task` for this Machine: the lease a turn that just
/// ended left parked, if it is still there, or else a new claim.
pub(super) async fn acquire(
    shared: &Arc<Shared>,
    parking: &Parking,
    task: TaskId,
    epoch: u64,
    lost: Lost,
) -> Claim {
    match parking.take_back().await {
        Some(lease) => Claim::Granted {
            lease,
            cut_off: None,
        },
        None => turns::claim(shared, task, epoch, lost).await,
    }
}

/// Has the events this Machine wrote while `task`'s turn ran, such as the
/// files that went up, reach its Account's server before the lease is let
/// go.
async fn push_events(shared: &Arc<Shared>, task: TaskId) {
    let Some(session) = sync::session_for(shared, &Thing::Task(task)) else {
        return;
    };
    if !shared.sync.catch_up(session.account, PUSH_PATIENCE).await {
        tracing::warn!(
            "the turn's events didn't reach the Sync server in time; its lease is let go anyway"
        );
    }
}

impl Actor {
    /// A lease number no other lease of this Task has had.
    pub(super) fn new_epoch(&mut self) -> u64 {
        self.next_epoch += 1;
        self.next_epoch
    }

    /// What a renewal of the lease numbered `epoch` calls when it finds the
    /// turn taken.
    pub(super) fn lost_handler(&self, epoch: u64) -> Lost {
        let me = self.me.clone();
        Box::new(move |holder| {
            if let Some(me) = me.upgrade() {
                // The actor may have ended.
                let _gone = me.send(Command::LeaseLost { holder, epoch });
            }
        })
    }

    /// A turn ended: its files go up. The lease doesn't go back yet; that
    /// waits for the Task to be idle.
    pub(super) fn turn_ended(&mut self) {
        let shared = Arc::clone(&self.shared);
        let task = self.task.clone();
        let uploads = Arc::clone(&self.uploads);
        let running = uploads.begin();
        self.finishing.retain(|work| !work.is_finished());
        self.finishing.push(tokio::spawn(async move {
            let _running = running;
            let _one_at_a_time = uploads.gate.lock().await;
            files::turn_ended(&shared, &task).await;
        }));
    }

    /// Gives the lease back if the Task is idle: no turn, no message waiting
    /// for `claude`, no Subagent and no report due. It waits in the
    /// background for the files of the turns that ended to go up and their
    /// events to reach the server, and a turn that starts meanwhile takes it
    /// back.
    pub(super) fn release_if_idle(&mut self) {
        if self.is_working() || self.preparing.is_some() {
            return;
        }
        let Some(lease) = self.lease.take() else {
            return;
        };
        let generation = self.parking.park(lease);
        let shared = Arc::clone(&self.shared);
        let parking = Arc::clone(&self.parking);
        let uploads = Arc::clone(&self.uploads);
        let task = self.task.id();
        self.finishing.retain(|work| !work.is_finished());
        self.finishing.push(tokio::spawn(async move {
            uploads.all_done().await;
            push_events(&shared, task).await;
            parking.release(generation).await;
        }));
    }

    /// Waits for what the last turn left to do, for a few seconds, then ends
    /// it, and lets go of the lease whatever came of that: aborting an
    /// upload never leaves a lease unreleased. The server lets a lease go in
    /// time if it can't be reached.
    pub(super) async fn finish_turn_work(&mut self) {
        for work in mem::take(&mut self.finishing) {
            let abort = work.abort_handle();
            if timeout(FINISH_PATIENCE, work).await.is_err() {
                abort.abort();
            }
        }
        self.release_lease().await;
    }

    /// Ends what the last turn left to do without finishing it, as the
    /// Task it belongs to is gone.
    pub(super) fn abort_finishing(&mut self) {
        for work in mem::take(&mut self.finishing) {
            work.abort();
        }
    }

    /// Lets go of every lease the Task holds, the one of a turn at work and
    /// the one waiting for files to go up.
    pub(super) async fn release_lease(&mut self) {
        if let Some(lease) = self.lease.take() {
            lease.release().await;
        }
        self.parking.release_any().await;
    }

    /// A renewal of the lease numbered `epoch` found the turn taken by
    /// `holder`: this Machine's lease ran out, perhaps while it slept. Its
    /// work stops. A renewal of a lease the Task let go of since says
    /// nothing about the lease it holds now.
    pub(super) async fn lease_lost(&mut self, holder: Holder, epoch: u64) {
        let held = self
            .lease
            .as_ref()
            .is_some_and(|lease| lease.epoch() == epoch);
        let parked = self.parking.forget(epoch);
        if !held && !parked {
            tracing::debug!(task = %self.task.id(), epoch, "a lease the Task let go of was found taken; ignored");
            return;
        }
        if held {
            self.lease = None;
        }
        let name = holder.name.clone();
        let task = self.task.id();
        if let Some(lane) = sync::session_for(&self.shared, &Thing::Task(task))
            .and_then(|session| self.shared.sync.lane(session.account))
        {
            lane.with_turns(|turns| turns.started(task, holder));
        }
        if self.is_working() {
            self.notice(format!(
                "{name} took the Task over, so the turn on this Machine was stopped."
            ))
            .await;
            self.stop_session().await;
        }
        self.settle_status();
    }

    /// A turn started here without the lease its message claimed, as when
    /// the server couldn't be reached for the message: claims one now, in
    /// the background, if this Machine is signed in.
    pub(super) fn ensure_lease(&mut self) {
        if self.lease.is_some() || self.preparing.is_some() || self.claiming.is_some() {
            return;
        }
        if sync::session_for(&self.shared, &Thing::Task(self.task.id())).is_none() {
            return;
        }
        let epoch = self.new_epoch();
        self.claiming = Some(epoch);
        let lost = self.lost_handler(epoch);
        let shared = Arc::clone(&self.shared);
        let parking = Arc::clone(&self.parking);
        let task = self.task.id();
        let me = self.me.clone();
        tokio::spawn(async move {
            let claim = acquire(&shared, &parking, task, epoch, lost).await;
            if let Some(me) = me.upgrade() {
                // The actor may have ended; the lease is dropped, and the
                // server lets it go in time.
                let _gone = me.send(Command::Leased { epoch, claim });
            }
        });
    }

    /// The claim [`Actor::ensure_lease`] made as the lease numbered `epoch`
    /// ended.
    pub(super) fn leased(&mut self, epoch: u64, claim: Claim) {
        if self.claiming == Some(epoch) {
            self.claiming = None;
        }
        match claim {
            Claim::Granted { lease, .. }
                if keeps_grant(
                    self.lease.is_some(),
                    self.is_working(),
                    self.preparing.is_some(),
                ) =>
            {
                self.lease = Some(lease);
                self.release_if_idle();
            }
            // The Task holds one by now, or a turn being prepared claims its
            // own: let this one go.
            Claim::Granted { lease, .. } => {
                tokio::spawn(async move { lease.release().await });
            }
            // Another Machine runs a turn in the Task while this one does,
            // having started offline (ADR 0077): both go on.
            Claim::Taken { holder } => {
                tracing::info!(task = %self.task.id(), machine = %holder.name, "another Machine runs a turn in the Task too");
            }
            Claim::Unleased => {}
        }
    }
}

/// Whether the Task keeps a lease [`Actor::ensure_lease`] was granted: when
/// it holds none and no turn being prepared claims its own. One granted
/// after the turn ended is kept too, so it goes back the way an idle Task's
/// lease does, once the turn's files and events are on the server, and the
/// Machine that takes the turn next finds them (ADR 0077).
const fn keeps_grant(holds_one: bool, working: bool, preparing: bool) -> bool {
    !holds_one && (working || !preparing)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use uuid::Uuid;

    use super::{Parking, Uploads, keeps_grant};
    use crate::sync::turns::Lease;

    fn task() -> TaskId {
        TaskId::from_uuid(Uuid::from_u128(1))
    }

    #[tokio::test]
    async fn a_turn_that_starts_takes_the_parked_lease_back() {
        let parking = Parking::default();
        parking.park(Lease::unreachable(task(), 1));

        let back = parking.take_back().await;

        assert_eq!(back.map(|lease| lease.epoch()), Some(1));
        assert!(parking.take_back().await.is_none());
    }

    #[tokio::test]
    async fn a_release_that_waited_for_an_earlier_turns_files_leaves_a_lease_parked_since() {
        let parking = Parking::default();
        let first = parking.park(Lease::unreachable(task(), 1));
        // That turn started and ended again before its files were up.
        assert!(parking.take_back().await.is_some());
        parking.park(Lease::unreachable(task(), 1));

        parking.release(first).await;

        assert!(
            parking.take_back().await.is_some(),
            "the first release let go of the lease parked since"
        );
    }

    #[tokio::test]
    async fn a_release_of_the_lease_that_is_still_parked_lets_it_go() {
        let parking = Parking::default();
        let generation = parking.park(Lease::unreachable(task(), 1));

        parking.release(generation).await;

        assert!(parking.take_back().await.is_none());
    }

    #[tokio::test]
    async fn a_lease_the_server_says_was_lost_is_forgotten_only_if_it_is_the_one_parked() {
        let parking = Parking::default();
        parking.park(Lease::unreachable(task(), 2));

        assert!(!parking.forget(1), "an older lease's renewal named it");
        assert!(parking.take_back().await.is_some());
        parking.park(Lease::unreachable(task(), 2));
        assert!(parking.forget(2));
        assert!(parking.take_back().await.is_none());
    }

    #[test]
    fn a_lease_granted_after_the_turn_ended_is_kept_until_its_files_are_up() {
        // Kept while the Task works, and once it stopped: the idle release
        // then waits for the turn's files and events.
        assert!(keeps_grant(false, true, false));
        assert!(keeps_grant(false, false, false));
        // Let go when the Task holds one already, or when a turn being
        // prepared claims its own.
        assert!(!keeps_grant(true, true, false));
        assert!(!keeps_grant(true, false, false));
        assert!(!keeps_grant(false, false, true));
    }

    #[tokio::test]
    async fn the_files_are_all_up_once_every_upload_begun_has_ended() {
        let uploads = std::sync::Arc::new(Uploads::default());
        let first = uploads.begin();
        let second = uploads.begin();
        let waiting = tokio::spawn({
            let uploads = std::sync::Arc::clone(&uploads);
            async move { uploads.all_done().await }
        });

        drop(first);
        tokio::task::yield_now().await;
        assert!(!waiting.is_finished(), "one upload was still going");
        drop(second);

        tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
            .await
            .expect("the wait to end")
            .unwrap();
    }
}
