//! Whether this Machine is the one that runs automations (ADR 0276). The rule
//! itself is `ensemblr_core::fleet::automations`; here is what the daemon adds
//! to it.
//!
//! - [`allowed`], which every start asks through `automation::permit`.
//! - [`ask`]: reaching the Fleet after each start and each wake.
//! - [`turn`]: the Fleet's change lock, held from the last check until a run is
//!   recorded and until its process has its watcher, so no move, leave or
//!   confirmation lands in between.
//! - `settle`: stopping for a pick this Machine no longer holds.
//! - `host`: the socket's requests and what the apps are told.
//! - [`note`]: who turns this Machine away (ADR 0279).
//!
//! Lock order: a Project's gate, the change lock, the Project's lock, the
//! store. Nothing that holds the change lock waits for a gate.

mod host;
mod settle;

#[cfg(test)]
mod stop_regression_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::ProjectId;
use ensemblr_core::fleet::automations::{Held, may_fire};
use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_protocol::{AutomationFailure, Failure, TunnelFailure};
use rustix::time::{ClockId, clock_gettime};
use tokio::sync::{Notify, OwnedMutexGuard};

pub(crate) use host::{answer, reason, refusal};
pub(super) use settle::run;

use super::{gossip, items, requests, store};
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
    /// Last readable origin of each Project; a failed read never changes it.
    origins: Mutex<BTreeMap<ProjectId, Option<String>>>,
    /// Since when the Machine is up, as far as anyone looked.
    awake: Mutex<Awake>,
    /// Held while it asks, so it does so once. Only others that ask wait for it.
    asking: tokio::sync::Mutex<()>,
    /// The members whose last handshake with this Machine ended in "not
    /// admitted", whom the store holds, each with the number of its newest
    /// refusal (ADR 0279).
    turned_away: Mutex<BTreeMap<MachineKey, u64>>,
    /// Counts the refusals and the holds cleared. A refusal is numbered by it;
    /// those the store held at the start are 0.
    admissions: AtomicU64,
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
            origins: Mutex::default(),
            awake: Mutex::new(Awake {
                slept: counting_sleep().saturating_sub(started.elapsed()),
                since: tokio::time::Instant::now(),
            }),
            asking: tokio::sync::Mutex::default(),
            turned_away: Mutex::default(),
            admissions: AtomicU64::new(0),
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
    /// A Machine that has just started, which the members `turned_away` turned
    /// away before.
    pub(super) fn after(turned_away: BTreeSet<MachineKey>) -> Self {
        Self {
            turned_away: Mutex::new(turned_away.into_iter().map(|key| (key, 0)).collect()),
            ..Self::default()
        }
    }

    /// Forgets who turned this Machine away: it left the Fleet they are of.
    /// What the store holds goes with the list. Call it holding the change lock.
    pub(super) fn forget_turned_away(&self) {
        lock(&self.turned_away).clear();
    }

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
        lock(&self.asked).is_some_and(|then| self.slept().abs_diff(then) < SLEEP)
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
    allowed_for(shared, None)
}

/// Checks `repository` against the Fleet in `shared`, without reading records or SQL.
/// Returns the reason this scope cannot start.
pub(crate) fn allowed_for(shared: &Shared, repository: Option<&str>) -> Result<(), Held> {
    let runner = &shared.fleet.runner;
    let turned_away = lock(&runner.turned_away).keys().copied().collect();
    may_fire(
        &shared.fleet.list(),
        repository,
        items::me(shared),
        runner.asked(),
        &turned_away,
    )
}

/// Resolves `project` in `shared` before any store transaction, retaining its last readable key.
/// Returns a hold in a Fleet when neither the clone nor an earlier key can be read.
/// Outside a Fleet an unreadable origin without a cached key returns no repository.
pub(crate) fn repository(shared: &Shared, project: ProjectId) -> Result<Option<String>, Held> {
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or(Held::RepositoryUnreadable)?;
    match crate::projects::automation_origin_of(&root) {
        Ok(repository) => {
            lock(&shared.fleet.runner.origins).insert(project, repository.clone());
            Ok(repository)
        }
        Err(error) => {
            tracing::warn!(%project, %error, "could not read the automation repository");
            let cached = lock(&shared.fleet.runner.origins).get(&project).cloned();
            let list = shared.fleet.list();
            cached
                .or_else(|| (list.members.is_empty() && list.removed.is_empty()).then_some(None))
                .ok_or(Held::RepositoryUnreadable)
        }
    }
}

/// Checks whether `project` in `shared` may start, returning its Fleet hold.
pub(crate) fn allowed_project(shared: &Shared, project: ProjectId) -> Result<(), Held> {
    let list = shared.fleet.list();
    if list.members.is_empty() && list.removed.is_empty() {
        return Ok(());
    }
    allowed_for(shared, repository(shared, project)?.as_deref())
}

/// Invalidates an older ask in `shared` while holding the Fleet change lock.
pub(crate) fn sources_grew(shared: &Shared) {
    let runner = &shared.fleet.runner;
    runner.admissions.fetch_add(1, Ordering::SeqCst);
    *lock(&runner.asked) = None;
    runner.settle.notify_one();
}

/// What the end of a dial says of whether the member admits this Machine:
/// `Some(true)` when it did, `Some(false)` when it ended in "not admitted" and
/// `None` when it says nothing.
pub(super) fn admission<T>(dialed: &Result<T, TunnelFailure>) -> Option<bool> {
    match dialed {
        Ok(_) => Some(true),
        Err(TunnelFailure::NotAdmitted) => Some(false),
        Err(_) => None,
    }
}

/// Whether the member `key` still holds this Machine.
pub(super) fn held_by(shared: &Shared, key: MachineKey) -> bool {
    lock(&shared.fleet.runner.turned_away).contains_key(&key)
}

/// Notes how a handshake with `member` ended and keeps it over a restart.
/// Every refusal is one of its own, and a passed handshake clears only the one
/// it saw when it began, so a dial already under way never clears a newer one.
/// A member that takes this Machine again makes it ask its Fleet anew before it
/// starts anything, and one that turns it away is dialed again with those
/// still to be told (ADR 0279). Nothing else writes such a note.
///
/// # Arguments
///
/// * `shared` - The daemon.
/// * `_turn` - The change lock, taken for the membership the dial was made
///   under: a handshake of a Fleet this Machine left since says nothing.
/// * `known` - What the dial knew when it began.
/// * `member` - Whom it dialed. Only a member of the list now counts as turning
///   it away.
/// * `admitted` - Whether the handshake passed; `false` when it ended in "not
///   admitted".
fn note(shared: &Shared, _turn: &Turn, known: &Known, member: &FleetMember, admitted: bool) {
    let runner = &shared.fleet.runner;
    let held = {
        let mut turned_away = lock(&runner.turned_away);
        if admitted {
            let newest = turned_away.get(&member.key);
            if newest.is_none() || newest != known.held.get(&member.key) {
                return;
            }
            runner.admissions.fetch_add(1, Ordering::SeqCst);
            *lock(&runner.asked) = None;
            turned_away.remove(&member.key);
        } else {
            if !shared.fleet.list().members.contains_key(&member.key) {
                return;
            }
            let refusal = runner.admissions.fetch_add(1, Ordering::SeqCst) + 1;
            if turned_away.insert(member.key, refusal).is_some() {
                return;
            }
        }
        turned_away.keys().copied().collect()
    };
    if let Err(error) = store::write_turned_away(&shared.state, &held) {
        tracing::warn!(%error, "couldn't keep who turns this Machine away over a restart");
    }
    if !admitted {
        shared.fleet.gossip.changed([member.clone()]);
    }
    changed(shared);
}

/// [`note`]s what a dial of `member` that began knowing `known` showed, under
/// the change lock, so it never lands under a start. A passed handshake that saw
/// no hold has nothing to note and takes no lock. Call it not holding that lock.
/// `admitted` is [`admission`]'s answer.
pub(super) async fn note_dial(
    shared: &Shared,
    known: &Known,
    member: &FleetMember,
    admitted: Option<bool>,
) {
    if let Some(admitted) = admitted
        && (!admitted || known.held.contains_key(&member.key))
        && let Some(turn) = still(shared, known.membership).await
    {
        note(shared, &turn, known, member, admitted);
    }
}

/// Returns `shared`'s Fleet change lock after permission for `project` holds.
/// `None` checks the default scope. Take the Project's gate first and release
/// this guard before waiting for a gate or the Fleet network.
///
/// # Errors
/// Returns the scope's hold after acquiring the lock.
pub(crate) async fn turn(shared: &Shared, project: Option<ProjectId>) -> Result<Turn, Held> {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    match project {
        Some(project) => allowed_project(shared, project)?,
        None => allowed_for(shared, None)?,
    }
    Ok(turn)
}

/// Returns whether the default, an explicit repository scope or the last read
/// origin of a Project of `shared` is held only because it has not asked its
/// Fleet since startup, wake or growth.
///
/// # Remarks
/// A repository with no row of its own can be `Unasked` while the default is
/// held for shared issues, so the cached origins are candidates too.
fn needs_ask(shared: &Shared) -> bool {
    let mut scopes: BTreeSet<Option<String>> = lock(&shared.fleet.runner.origins)
        .values()
        .cloned()
        .collect();
    scopes.insert(None);
    scopes.extend(shared.fleet.list().repositories.into_keys().map(Some));
    scopes
        .iter()
        .any(|scope| allowed_for(shared, scope.as_deref()) == Err(Held::Unasked))
}

/// Tries to reach the Fleet if that is all that keeps this Environment from
/// starting automations: it is selected, and hasn't asked since the daemon
/// started or the Machine woke. While no member answers it tries again, until
/// [`REACHING`] after the start or the wake. Call it before the Project's gate,
/// never holding [`turn`]. A deferred job that asks after a wake holds its
/// queue slot meanwhile.
pub(crate) async fn ask(shared: &Arc<Shared>) {
    if !needs_ask(shared) {
        return;
    }
    let _one = shared.fleet.runner.asking.lock().await;
    while needs_ask(shared) && hear(shared).await.is_ok() {
        if needs_ask(shared) {
            tokio::time::sleep(AGAIN).await;
        }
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
        let (known, secret, list) = {
            let _turn = shared.fleet.change.lock().await;
            let known = Known::now(&shared);
            let secret = shared.fleet.secret().ok_or_else(requests::not_joined)?;
            (known, secret, shared.fleet.list())
        };
        let heard = gossip::ask_lists(&shared, &secret, &list).await;
        take_in(&shared, &known, slept, heard)
            .await
            .map(|()| known.membership)
    });
    let heard = hearing.await.unwrap_or_else(|error| {
        tracing::error!(%error, "asking the Fleet stopped");
        None
    });
    heard.unwrap_or(Err(Failure::Internal))
}

/// Notes who of `heard`, which was asked knowing `known`, admitted this Machine
/// or turned it away, installs their lists, and notes that
/// this Machine asked, as of when it had slept for `slept`. That counts once a
/// member answered, or none did for [`REACHING`], and never if a refusal was
/// noted or a hold cleared since it was asked, by these answers too: it is then
/// asked again (ADR 0279). A membership has one key, so it stands for the key
/// it was asked with.
///
/// # Errors
///
/// [`moved_on`] once this Machine is in another Fleet or none, whose list and
/// whose asking these say nothing of, or why a list couldn't be installed.
async fn take_in(
    shared: &Arc<Shared>,
    known: &Known,
    slept: Duration,
    heard: gossip::Replies,
) -> Result<(), Failure> {
    let current = async || {
        still(shared, known.membership)
            .await
            .ok_or_else(|| Failure::Automation(moved_on(shared)))
    };
    {
        let turn = current().await?;
        for (member, admitted) in &heard.admissions {
            note(shared, &turn, known, member, *admitted);
        }
    }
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
    if runner.admissions.load(Ordering::SeqCst) == known.admissions
        && (heard.answered || runner.awake() >= REACHING)
    {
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

/// Has `shared` forget every repository it read, as a restart does.
#[cfg(test)]
pub(crate) fn forget_origins(shared: &Shared) {
    lock(&shared.fleet.runner.origins).clear();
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

/// What this Machine knew when a dial began, which the dial carries to where its
/// outcome is noted.
#[derive(Debug, Clone)]
pub(super) struct Known {
    /// The Fleet it was in.
    membership: Membership,
    /// Whom it was held for, each with the refusal that held it.
    held: BTreeMap<MachineKey, u64>,
    /// What [`Runner`]'s count of refusals and cleared holds read.
    admissions: u64,
}

impl Known {
    /// What it knows now. Take it before the secret the dial uses, so that the
    /// key is never of an older membership than this says.
    pub(super) fn now(shared: &Shared) -> Self {
        Self {
            membership: membership(shared),
            admissions: shared.fleet.runner.admissions.load(Ordering::SeqCst),
            held: lock(&shared.fleet.runner.turned_away).clone(),
        }
    }
}

/// The Fleet's change lock, if this Machine neither joined nor left a Fleet
/// since `asked`. Unlike [`turn`] it doesn't ask whether anything may start.
pub(crate) async fn still(shared: &Shared, asked: Membership) -> Option<Turn> {
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    (membership(shared) == asked).then_some(turn)
}

/// Tries the change lock of `shared` without waiting and only for membership `asked`.
/// Returns no guard when busy or changed, so a Session transaction never waits
/// for a change that is itself waiting for the store.
pub(crate) fn try_still(shared: &Shared, asked: Membership) -> Option<Turn> {
    let turn = Arc::clone(&shared.fleet.change).try_lock_owned().ok()?;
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
