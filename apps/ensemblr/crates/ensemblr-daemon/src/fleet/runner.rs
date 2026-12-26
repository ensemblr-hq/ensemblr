//! Whether this Machine is the one that runs automations (ADR 0276). The rule
//! itself is `ensemblr_core::fleet::automations`; here is what the daemon adds
//! to it.
//!
//! - [`allowed`], which every start asks through `automation::permit`.
//! - [`ask`]: one try to reach the Fleet after each start and each wake.
//! - [`turn`]: the Fleet's change lock, held from the last check until a run is
//!   recorded and until its process has its watcher, so no move, leave or
//!   confirmation lands in between.
//! - `settle`: stopping for a pick this Machine no longer holds.
//! - `host`: the socket's requests and what the apps are told.
//!
//! Lock order: a Project's gate, the change lock, the Project's lock, the
//! store. Nothing that holds the change lock waits for a gate.

mod host;
mod settle;

#[cfg(test)]
mod tests;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::fleet::automations::{Held, may_fire};
use rustix::time::{ClockId, clock_gettime};
use tokio::sync::{Notify, OwnedMutexGuard};

pub(crate) use host::{answer, refusal};
pub(super) use settle::run;

use super::{gossip, items, requests};
use crate::shared::Shared;
use crate::state::lock;

/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't.
#[cfg(target_os = "linux")]
const COUNTS_SLEEP: ClockId = ClockId::Boottime;
/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't.
#[cfg(target_os = "macos")]
const COUNTS_SLEEP: ClockId = ClockId::Monotonic;

/// How long a sleep has to be to count as one: the two clocks drift apart by
/// less than this between two starts.
const SLEEP: Duration = Duration::from_secs(5);

/// What this Machine knows beside the Fleet's list.
#[derive(Debug)]
pub(super) struct Runner {
    /// How long the Machine had slept when it last asked its Fleet.
    asked: Mutex<Option<Duration>>,
    /// Held while it asks, so it does so once.
    asking: tokio::sync::Mutex<()>,
    /// Told that an owed stop may be settled.
    settle: Notify,
    /// Counts the Fleets it joined and left.
    membership: AtomicU64,
    /// When the clocks started to be compared.
    started: Instant,
    /// Sleep a test adds.
    #[cfg(test)]
    slept: Mutex<Duration>,
}

impl Default for Runner {
    /// A Machine that hasn't asked its Fleet.
    fn default() -> Self {
        Self {
            asked: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            settle: Notify::new(),
            membership: AtomicU64::new(0),
            started: Instant::now(),
            #[cfg(test)]
            slept: Mutex::default(),
        }
    }
}

impl Runner {
    /// The clock that counts sleep less the one that doesn't: it grows only by
    /// the time the Machine sleeps, whatever the wall clock does.
    fn slept(&self) -> Duration {
        let now = clock_gettime(COUNTS_SLEEP);
        let now = Duration::new(
            u64::try_from(now.tv_sec).unwrap_or_default(),
            u32::try_from(now.tv_nsec).unwrap_or_default(),
        );
        let slept = now.saturating_sub(self.started.elapsed());
        #[cfg(test)]
        let slept = slept + *lock(&self.slept);
        slept
    }

    /// Whether it has asked its Fleet and not slept since.
    fn asked(&self) -> bool {
        lock(&self.asked).is_some_and(|then| self.slept().abs_diff(then) < SLEEP)
    }

    /// Notes that this Machine joined or left a Fleet: it has asked nobody of
    /// the next one, and what was asked under the last one no longer holds.
    /// Call it holding the change lock.
    pub(super) fn membership_changed(&self) {
        *lock(&self.asked) = None;
        self.membership.fetch_add(1, Ordering::SeqCst);
    }
}

/// The Fleet's change lock. While it is held the list stays as it is, no stop
/// is confirmed, and this Machine neither joins nor leaves.
pub(crate) type Turn = OwnedMutexGuard<()>;

/// Whether this Environment may start automations now. It reads memory only.
///
/// # Errors
///
/// [`Held`] saying why not.
pub(crate) fn allowed(shared: &Shared) -> Result<(), Held> {
    may_fire(
        &shared.fleet.list(),
        items::me(shared),
        shared.fleet.runner.asked(),
    )
}

/// The Fleet's change lock, once [`allowed`] holds under it. Take the Project's
/// gate first, and let go of it before anything waits for the network.
///
/// # Errors
///
/// [`Held`] saying why this Environment may start nothing.
pub(crate) async fn turn(shared: &Shared) -> Result<Turn, Held> {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    allowed(shared).map(|()| turn)
}

/// Tries to reach the Fleet if that is all that keeps this Environment from
/// starting automations: it is selected, and hasn't asked since the daemon
/// started or the Machine woke. That nobody answers counts as asked. Call it
/// before the Project's gate, never holding [`turn`].
pub(crate) async fn ask(shared: &Arc<Shared>) {
    if allowed(shared) != Err(Held::Unasked) {
        return;
    }
    let _one = shared.fleet.runner.asking.lock().await;
    if allowed(shared) == Err(Held::Unasked) {
        hear(shared).await;
    }
}

/// Asks every member for its list and takes in what came back. It counts as
/// asked, as of before it asked, only once every list that came is installed,
/// and never without this Machine's key, which it dials with. It finishes
/// though its caller is dropped: a list can make this Machine leave.
async fn hear(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    let hearing = shared.tasks.clone().spawn(async move {
        if shared.fleet.secret().is_none() {
            return;
        }
        let slept = shared.fleet.runner.slept();
        for list in gossip::ask_lists(&shared).await {
            if let Err(failure) = requests::merge(&shared, &list).await {
                tracing::warn!(%failure, "couldn't take in a member's list; asking again later");
                return;
            }
        }
        *lock(&shared.fleet.runner.asked) = Some(slept);
        changed(&shared);
    });
    if let Err(error) = hearing.await {
        tracing::error!(%error, "asking the Fleet stopped");
    }
}

/// Lets the Machine of `shared` sleep for `time`, as a test tells it.
#[cfg(test)]
pub(crate) fn sleep(shared: &Shared, time: Duration) {
    *lock(&shared.fleet.runner.slept) += time;
}

/// Which Fleet this Machine was in, if any, when something was asked of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Membership(u64);

/// The membership now.
pub(crate) fn membership(shared: &Shared) -> Membership {
    Membership(shared.fleet.runner.membership.load(Ordering::SeqCst))
}

/// The Fleet's change lock, if this Machine neither joined nor left a Fleet
/// since `asked`. Unlike [`turn`] it doesn't ask whether anything may start.
pub(crate) async fn still(shared: &Shared, asked: Membership) -> Option<Turn> {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    (membership(shared) == asked).then_some(turn)
}

/// Notes that a run or a pickup ended, which an owed stop may wait for.
pub(crate) fn ended(shared: &Shared) {
    shared.fleet.runner.settle.notify_one();
}

/// Notes that who runs automations, or what [`host`] says of it, may have
/// changed: an owed stop is looked at and the apps are told.
pub(crate) fn changed(shared: &Shared) {
    ended(shared);
    host::push(shared);
}
