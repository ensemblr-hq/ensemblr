//! Whether this Machine is the one that runs automations (ADR 0276). The rule
//! itself is `ensemblr_core::fleet::automations`; here is what the daemon adds
//! to it.
//!
//! - [`allowed`], which every start asks through `automation::permit`.
//! - [`ask`]: reaching the Fleet after each start and each wake.
//! - [`ask_links`]: hearing of the picked Issue links then, and once this
//!   Machine is selected, which issue pickup alone waits for (ADR 0278).
//! - [`turn`]: the Fleet's change lock, held from the last check until a run is
//!   recorded and until its process has its watcher, so no move, leave or
//!   confirmation lands in between.
//! - `settle`: stopping for a pick this Machine no longer holds.
//! - `host`: the socket's requests and what the apps are told.
//!
//! Lock order: a Project's gate, the change lock, the items lock, the
//! Project's lock, the store. Nothing that holds the change lock waits for a
//! gate.

mod host;
mod settle;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::fleet::automations::{Held, Pick, may_fire};
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_protocol::{AutomationFailure, Failure};
use rustix::time::{ClockId, clock_gettime};
use tokio::sync::{Notify, OwnedMutexGuard};

pub(crate) use host::{answer, reason, refusal};
pub(super) use settle::run;

use super::{gossip, items, requests};
use crate::shared::Shared;
use crate::state::lock;

/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't.
#[cfg(target_os = "linux")]
const COUNTS_SLEEP: ClockId = ClockId::Boottime;
/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't. The system also keeps this one in step with real time, and rustix
/// has none for macOS that it doesn't, so the two drift apart by seconds over
/// days without any sleep.
#[cfg(target_os = "macos")]
const COUNTS_SLEEP: ClockId = ClockId::Monotonic;

/// How far apart the two clocks have to move to count as a sleep. Their drift
/// adds up to that much in time, which costs one more ask, and it can hide a
/// sleep of a few seconds more than this.
const SLEEP: Duration = Duration::from_secs(5);

/// How long after a start or a wake a Machine that reaches no member goes on
/// trying before that counts as having asked: a network can take that long to
/// come back, and a Fleet that is away has to work all the same.
const REACHING: Duration = Duration::from_secs(30);

/// How long it waits between two tries.
const AGAIN: Duration = Duration::from_secs(1);

/// What this Machine knows beside the Fleet's list.
#[derive(Debug)]
pub(super) struct Runner {
    /// How long the Machine had slept when it last asked its Fleet.
    asked: Mutex<Option<Duration>>,
    /// Since when the Machine is up, as far as anyone looked.
    awake: Mutex<Awake>,
    /// Held while it asks, so it does so once. Only others that ask wait for it.
    asking: tokio::sync::Mutex<()>,
    /// When it last heard every member that answers out about the Issue links.
    links: Mutex<Option<LinksHeard>>,
    /// Held while it asks for those, as `asking` is.
    asking_links: tokio::sync::Mutex<()>,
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

/// One exchange of the Issue links with every member that answered.
#[derive(Debug)]
struct LinksHeard {
    /// How long the Machine had slept then.
    slept: Duration,
    /// The pick that had this Machine run automations then, if one did.
    selected: Option<Pick>,
    /// The Issue links a member has and couldn't send, or this Machine couldn't
    /// take in.
    left_out: BTreeSet<ItemKey>,
}

/// The last start or wake that was noticed.
#[derive(Debug)]
struct Awake {
    /// How long the Machine had slept then.
    slept: Duration,
    /// When it was noticed. The daemon has no sooner sign of a wake, so this is
    /// never before it.
    since: tokio::time::Instant,
}

impl Default for Runner {
    /// A Machine that has just started and hasn't asked its Fleet.
    fn default() -> Self {
        let started = Instant::now();
        Self {
            asked: Mutex::default(),
            awake: Mutex::new(Awake {
                slept: counting_sleep().saturating_sub(started.elapsed()),
                since: tokio::time::Instant::now(),
            }),
            asking: tokio::sync::Mutex::default(),
            links: Mutex::default(),
            asking_links: tokio::sync::Mutex::default(),
            settle: Notify::new(),
            membership: AtomicU64::new(0),
            started,
            #[cfg(test)]
            slept: Mutex::default(),
        }
    }
}

/// What [`COUNTS_SLEEP`] reads now.
fn counting_sleep() -> Duration {
    let now = clock_gettime(COUNTS_SLEEP);
    Duration::new(
        u64::try_from(now.tv_sec).unwrap_or_default(),
        u32::try_from(now.tv_nsec).unwrap_or_default(),
    )
}

impl Runner {
    /// The clock that counts sleep less the one that doesn't: it grows by the
    /// time the Machine sleeps, whatever the wall clock does, and otherwise
    /// moves only by the drift between the two ([`COUNTS_SLEEP`]).
    fn slept(&self) -> Duration {
        let slept = counting_sleep().saturating_sub(self.started.elapsed());
        #[cfg(test)]
        let slept = slept + *lock(&self.slept);
        slept
    }

    /// Whether it has asked its Fleet and not slept since. It notices a wake.
    fn asked(&self) -> bool {
        self.awake();
        lock(&self.asked).is_some_and(|then| self.awake_since(then))
    }

    /// Whether the Machine hasn't slept since it had slept for `then`.
    fn awake_since(&self, then: Duration) -> bool {
        self.slept().abs_diff(then) < SLEEP
    }

    /// How long the Machine has been up since the daemon started or a wake was
    /// noticed, whichever came last. This notices one too.
    fn awake(&self) -> Duration {
        let slept = self.slept();
        let mut awake = lock(&self.awake);
        if awake.slept.abs_diff(slept) >= SLEEP {
            *awake = Awake {
                slept,
                since: tokio::time::Instant::now(),
            };
        }
        awake.since.elapsed()
    }

    /// Notes that this Machine joined or left a Fleet: it has asked nobody of
    /// the next one, and what was asked under the last one no longer holds.
    /// Call it holding the change lock.
    pub(super) fn membership_changed(&self) {
        *lock(&self.asked) = None;
        *lock(&self.links) = None;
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
/// started or the Machine woke. While no member answers it tries again, until
/// [`REACHING`] after the start or the wake. Call it before the Project's gate,
/// never holding [`turn`]. A deferred job that asks after a wake holds its
/// queue slot meanwhile.
pub(crate) async fn ask(shared: &Arc<Shared>) {
    if allowed(shared) != Err(Held::Unasked) {
        return;
    }
    let _one = shared.fleet.runner.asking.lock().await;
    while allowed(shared) == Err(Held::Unasked) && hear(shared).await.is_ok() {
        if allowed(shared) == Err(Held::Unasked) {
            tokio::time::sleep(AGAIN).await;
        }
    }
}

/// Whether this Machine knows of every pick of Issue links its Fleet can tell it
/// of: since it started, last woke or was last selected, it has exchanged them
/// with each member that answers, and none of `about` was left out. Outside a
/// Fleet it always does. Issue pickup starts nothing without it: the user may
/// have picked another list on a Machine this one hasn't heard since
/// (ADR 0278). It reads memory only.
pub(crate) fn links_heard(shared: &Shared, about: &[ItemKey]) -> bool {
    items::me(shared).is_none()
        || heard_links(shared, |left_out| {
            !about.iter().any(|key| left_out.contains(key))
        })
}

/// Whether the last exchange of the Issue links still stands for `shared` and
/// what it left out is `fine`.
fn heard_links(shared: &Shared, fine: impl FnOnce(&BTreeSet<ItemKey>) -> bool) -> bool {
    let runner = &shared.fleet.runner;
    let selected = selected_by(shared);
    lock(&runner.links).as_ref().is_some_and(|heard| {
        heard.selected == selected && runner.awake_since(heard.slept) && fine(&heard.left_out)
    })
}

/// The last pick that named this Machine, if one did.
fn selected_by(shared: &Shared) -> Option<Pick> {
    let me = items::me(shared)?;
    let duty = shared.fleet.list().automations.get(me)?;
    Some(duty.picked)
}

/// Exchanges the Issue links with the Fleet unless [`links_heard`] holds with
/// nothing left out. While a member that answers brings none, or no member
/// answers, it tries again, until [`REACHING`] after the start or the wake;
/// from then on one try is all, and a Fleet that is away counts as heard. Call
/// it as [`ask`].
pub(crate) async fn ask_links(shared: &Arc<Shared>) {
    let whole = || items::me(shared).is_none() || heard_links(shared, BTreeSet::is_empty);
    if whole() {
        return;
    }
    let runner = &shared.fleet.runner;
    let _one = runner.asking_links.lock().await;
    while !whole() {
        hear_links(shared).await;
        if links_heard(shared, &[]) || runner.awake() >= REACHING {
            return;
        }
        tokio::time::sleep(AGAIN).await;
    }
}

/// Exchanges the Issue links once with every member, and notes that they were
/// heard: once each that answered brought its own, and a member did answer or
/// none has for [`REACHING`]. Without this Machine's key, or once it is in
/// another Fleet, it notes nothing.
async fn hear_links(shared: &Arc<Shared>) {
    let runner = &shared.fleet.runner;
    let (slept, asked) = (runner.slept(), membership(shared));
    let selected = selected_by(shared);
    let Some(secret) = shared.fleet.secret() else {
        return;
    };
    let heard = gossip::ask_links(shared, &secret).await;
    let Some(_turn) = still(shared, asked).await else {
        return;
    };
    if !heard.missing && (heard.answered || runner.awake() >= REACHING) {
        *lock(&runner.links) = Some(LinksHeard {
            slept,
            selected,
            left_out: heard.left_out,
        });
    }
}

/// Asks every member once for its list and takes in what came back. It finishes
/// though its caller is dropped: a list can make this Machine leave.
///
/// # Returns
///
/// The membership it asked under, which is still this Machine's.
///
/// # Errors
///
/// `fleet.not_joined` without this Machine's key, which it dials with, and as
/// [`take_in`].
async fn hear(shared: &Arc<Shared>) -> Result<Membership, Failure> {
    let shared = Arc::clone(shared);
    let hearing = shared.tasks.clone().spawn(async move {
        let slept = shared.fleet.runner.slept();
        let (secret, list, asked) = {
            let _turn = shared.fleet.change.lock().await;
            let secret = shared.fleet.secret().ok_or_else(requests::not_joined)?;
            (secret, shared.fleet.list(), membership(&shared))
        };
        let heard = gossip::ask_lists(&shared, &secret, &list).await;
        take_in(&shared, asked, slept, heard).await.map(|()| asked)
    });
    let heard = hearing.await.unwrap_or_else(|error| {
        tracing::error!(%error, "asking the Fleet stopped");
        None
    });
    heard.unwrap_or(Err(Failure::Internal))
}

/// Installs the lists of `heard`, which were asked for as `asked`, and notes that
/// this Machine asked, as of when it had slept for `slept`. That counts once a
/// member answered, or none did for [`REACHING`]. A membership has one key, so
/// it stands for the key it was asked with.
///
/// # Errors
///
/// [`moved_on`] once this Machine is in another Fleet or none, whose list and
/// whose asking these say nothing of, or why a list couldn't be installed.
async fn take_in(
    shared: &Arc<Shared>,
    asked: Membership,
    slept: Duration,
    heard: gossip::Lists,
) -> Result<(), Failure> {
    let current = async || {
        still(shared, asked)
            .await
            .ok_or_else(|| Failure::Automation(moved_on(shared)))
    };
    for list in &heard.lists {
        let _turn = current().await?;
        requests::merge_held(shared, list)
            .await
            .inspect_err(|failure| {
                tracing::warn!(%failure, "couldn't take in a member's list; asking again later");
            })?;
    }
    let _turn = current().await?;
    let runner = &shared.fleet.runner;
    if heard.answered || runner.awake() >= REACHING {
        *lock(&runner.asked) = Some(slept);
        changed(shared);
    }
    Ok(())
}

/// The refusal of what was asked under a membership that ended meanwhile.
pub(crate) fn moved_on(shared: &Shared) -> AutomationFailure {
    if items::me(shared).is_some() {
        AutomationFailure::SelectionChanged
    } else {
        refusal(shared, Held::Leaving)
    }
}

/// Lets the Machine of `shared` sleep for `time`, as a test tells it.
#[cfg(test)]
pub(crate) fn sleep(shared: &Shared, time: Duration) {
    *lock(&shared.fleet.runner.slept) += time;
}

/// Has the Machine of `shared` be up for `time` longer, as a test tells it.
#[cfg(test)]
pub(crate) fn up_for(shared: &Shared, time: Duration) {
    lock(&shared.fleet.runner.awake).since -= time;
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

/// Wakes [`settle::run`]: a run or a pickup ended, which an owed stop may wait
/// for, or someone read that this Environment hasn't asked its Fleet.
pub(crate) fn ended(shared: &Shared) {
    shared.fleet.runner.settle.notify_one();
}

/// Notes that who runs automations, or what [`host`] says of it, may have
/// changed: an owed stop is looked at and the apps are told.
pub(crate) fn changed(shared: &Shared) {
    ended(shared);
    host::push(shared);
}
