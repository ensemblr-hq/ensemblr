//! The Fleet's daemon side (ADR 0190, 0192, 0195): this Machine's key, the
//! list of its Fleet's Machines, the TCP listener, the tunnel socket the app
//! reaches the other members through, and passing the list on. Answers
//! `Request::Fleet`.
//!
//! - `key`: the Machine's X25519 key in the keyring.
//! - `store`: the list in SQLite.
//! - `listen`: binding the listener per the setting.
//! - `accept`: each accepted connection, past the Noise handshake.
//! - `tunnel`: `fleet.sock`, where the app asks for a member.
//! - `gossip`: passing a changed list on to the other members.
//! - `requests`: one function for each `FleetRequest`.
//! - `runner`: whether this Machine is the one that runs automations
//!   (ADR 0276).
//! - `items`: the accounts and Secret rows the members share (ADR 0259).
//!
//! A Machine listens only once it has joined, and it has joined exactly when
//! it holds a key. Nothing reaches the daemon's requests from the network
//! before the Noise handshake has proved the caller's key to be a member's
//! (`accept`), and a removed member's connections end at once (`requests`).

mod accept;
mod gossip;
pub(crate) mod items;
mod key;
mod listen;
mod memory;
pub(crate) mod requests;
pub(crate) mod runner;
mod sources;
mod store;
mod tunnel;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use ensemblr_core::fleet::{FleetList, ListenSetting, MachineKey};
use ensemblr_fleet::MachineSecret;
#[cfg(test)]
use ensemblr_protocol::FleetItem;
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::connection::Server;
use crate::shared::Shared;
use crate::state::{State, lock};
use crate::store::StoreError;

pub(crate) use gossip::{Heard, ask_members};
#[cfg(test)]
pub(crate) use key::{held as held_key, restore as restore_key};
pub(crate) use requests::handle;
pub(crate) use store::MIGRATION;

/// How many connections may be in their handshake at once; a caller past it
/// is closed at once.
const HANDSHAKES_AT_ONCE: usize = 32;

/// How long a Fleet connection gets to send its `Hello` once its handshake
/// passed: a member sends it at once, and a replayed first message never can.
pub(crate) const HELLO_WAIT: Duration = Duration::from_secs(1);

/// The first id of a Fleet connection: the Unix socket's count up from 1, so
/// the two never meet in the hub's tables.
const FIRST_CONNECTION: u64 = 1 << 62;

/// The Fleet's state in [`Shared`].
#[derive(Debug)]
pub(crate) struct Fleet {
    /// The list, mirrored in the store. It changes only under `change`.
    list: Mutex<FleetList>,
    /// This Machine's secret, once it has joined.
    secret: Mutex<Option<Arc<MachineSecret>>>,
    /// Where it listens, kept in `local_settings`.
    setting: Mutex<ListenSetting>,
    /// Serializes joining, merging, removing and the settings, and the start of
    /// an automation run with each of them (ADR 0276). Whoever holds it waits
    /// for no Project's gate.
    pub(crate) change: Arc<tokio::sync::Mutex<()>>,
    /// What listens now, and why something doesn't.
    listeners: Mutex<listen::Listeners>,
    /// The live connections of Fleet members, by id.
    connections: Mutex<HashMap<u64, accept::Live>>,
    /// Bounds the connections in their handshake.
    handshakes: Arc<Semaphore>,
    /// The same, counted for each source address.
    sources: sources::Sources,
    /// What this Machine knows beside the list of its turn at automations.
    runner: runner::Runner,
    /// The list's changes waiting to be passed on.
    gossip: gossip::Gossip,
    /// Last committed memory prefix per peer, so a bounded pass resumes past it.
    memory_progress: Mutex<HashMap<MachineKey, ensemblr_core::memory::MemoryId>>,
    /// Held over a shared item's keyring write and its transaction, and
    /// never over a network call, so two members that call each other never
    /// wait for each other.
    pub(crate) items: tokio::sync::Mutex<()>,
    /// Linear replacements received but not yet installed, protected by the items lock.
    pending_items: Mutex<std::collections::BTreeMap<ensemblr_core::fleet::sync::ItemKey, usize>>,
    /// Whether an exchange with a member has finished since the daemon
    /// started.
    pub(crate) synced: std::sync::atomic::AtomicBool,
    /// How many values this daemon has sent in exchanges.
    #[cfg(test)]
    values_sent: AtomicU64,
    /// The next `Give` is taken in and its sender never hears so.
    #[cfg(test)]
    lose_given: std::sync::atomic::AtomicBool,
    /// Stop and shutdown signals for new Fleet connections. The connections
    /// take their own store reference so the Fleet cannot keep its store alive.
    server_signals: OnceLock<(Arc<watch::Sender<bool>>, watch::Receiver<bool>)>,
    /// The background tasks: passing on, upkeep and the tunnel socket.
    tasks: Mutex<Vec<JoinHandle<()>>>,
    /// The next connection's id.
    next: AtomicU64,
}

impl Fleet {
    /// How many members wait to be told the list.
    #[cfg(test)]
    pub(crate) fn gossip_pending(&self) -> usize {
        self.gossip.pending_len()
    }

    /// The Fleet as the store holds it. The key isn't read here: a Machine
    /// that never joined never asks the keyring.
    pub(crate) fn load(state: &State) -> Result<Self, StoreError> {
        let (list, setting) = store::load(state)?;
        Ok(Self {
            list: Mutex::new(list),
            secret: Mutex::new(None),
            setting: Mutex::new(setting),
            change: Arc::default(),
            listeners: Mutex::default(),
            connections: Mutex::default(),
            handshakes: Arc::new(Semaphore::new(HANDSHAKES_AT_ONCE)),
            sources: sources::Sources::default(),
            runner: runner::Runner::after(store::turned_away(state)?),
            gossip: gossip::Gossip::default(),
            memory_progress: Mutex::default(),
            items: tokio::sync::Mutex::default(),
            pending_items: Mutex::default(),
            synced: std::sync::atomic::AtomicBool::default(),
            #[cfg(test)]
            values_sent: AtomicU64::new(0),
            #[cfg(test)]
            lose_given: std::sync::atomic::AtomicBool::default(),
            server_signals: OnceLock::new(),
            tasks: Mutex::default(),
            next: AtomicU64::new(FIRST_CONNECTION),
        })
    }

    /// The list now.
    pub(crate) fn list(&self) -> FleetList {
        lock(&self.list).clone()
    }

    /// This Machine's secret, when it has joined.
    pub(crate) fn secret(&self) -> Option<Arc<MachineSecret>> {
        lock(&self.secret).clone()
    }

    /// The listen setting.
    pub(crate) fn setting(&self) -> ListenSetting {
        lock(&self.setting).clone()
    }

    /// Whether `key` may connect: a member, not removed (ADR 0192).
    pub(crate) fn admits(&self, key: &MachineKey) -> bool {
        ensemblr_fleet::admits(&lock(&self.list), key)
    }

    fn next_connection(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    /// Counts the values among `items`, which are about to be sent.
    #[cfg(test)]
    fn count_values(&self, items: &[FleetItem]) {
        let values = items.iter().filter(|item| item.value.is_some()).count();
        self.values_sent
            .fetch_add(u64::try_from(values).unwrap_or(u64::MAX), Ordering::Relaxed);
    }

    /// How many values this daemon has sent in exchanges, for the tests.
    #[cfg(test)]
    pub(crate) fn values_sent(&self) -> u64 {
        self.values_sent.load(Ordering::Relaxed)
    }
}

/// Passes on that a shared item changed here: the apps are told, and, for a
/// member of a Fleet, every other member is exchanged with.
pub(crate) fn share_soon(shared: &Arc<Shared>) {
    crate::integrations::feed::changed(shared);
    tell_members(shared);
}

/// Has a member of a Fleet exchange with every other one soon; nothing for a
/// Machine of none. Takes the daemon's `shared` state.
pub(crate) fn tell_members(shared: &Arc<Shared>) {
    let Some(me) = items::me(shared) else {
        return;
    };
    let members = shared.fleet.list().members.into_values();
    shared
        .fleet
        .gossip
        .changed(members.filter(|member| member.key != me));
}

/// Starts what the Fleet runs beside the requests: the tunnel socket, the
/// passing on, the upkeep, what settles an owed stop, and, for a Machine that joined before, its
/// listener. `server` is what every Fleet connection is served with.
pub(crate) async fn start(shared: &Arc<Shared>, server: Server) {
    let fleet = &shared.fleet;
    if fleet
        .server_signals
        .set((server.stop, server.stopping))
        .is_err()
    {
        tracing::warn!("the Fleet was started twice");
        return;
    }
    let joined = {
        let list = lock(&fleet.list);
        !list.members.is_empty() || !list.removed.is_empty()
    };
    if joined {
        requests::resume(shared).await;
    }
    let mut tasks = lock(&fleet.tasks);
    tasks.push(tokio::spawn(gossip::run(Arc::clone(shared))));
    tasks.push(tokio::spawn(listen::maintain(Arc::clone(shared))));
    tasks.push(tokio::spawn(runner::run(Arc::clone(shared))));
    match tunnel::bind(shared) {
        Ok(listener) => tasks.push(tokio::spawn(tunnel::run(Arc::clone(shared), listener))),
        Err(error) => tracing::error!(
            %error,
            "couldn't listen on the Fleet's tunnel socket; this Environment can't reach the Fleet for an app"
        ),
    }
}

/// Stops `shared`'s Fleet listeners, background tasks and connections within `grace`.
/// The owned listener removes its tunnel socket when its task ends.
pub(crate) async fn stop(shared: &Shared, grace: Duration) {
    let fleet = &shared.fleet;
    let tasks = std::mem::take(&mut *lock(&fleet.tasks));
    for task in &tasks {
        task.abort();
    }
    let finishing = async {
        listen::stop(fleet, true).await;
        for task in tasks {
            let _ended = task.await;
        }
        while !lock(&fleet.connections)
            .values()
            .all(|live| live.task.is_finished())
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    if timeout(grace, finishing).await.is_err() {
        tracing::warn!("Fleet work did not finish within its shutdown grace");
    }
    accept::kick_all(fleet);
}
