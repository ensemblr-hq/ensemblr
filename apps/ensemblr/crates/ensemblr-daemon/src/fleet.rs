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
//!
//! A Machine listens only once it has joined, and it has joined exactly when
//! it holds a key. Nothing reaches the daemon's requests from the network
//! before the Noise handshake has proved the caller's key to be a member's
//! (`accept`), and a removed member's connections end at once (`requests`).

mod accept;
mod gossip;
mod key;
mod listen;
mod requests;
mod sources;
mod store;
mod tunnel;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use ensemblr_core::fleet::{FleetList, ListenSetting, MachineKey};
use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::{Failure, FleetRequest, Response};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::connection::Server;
use crate::shared::Shared;
use crate::state::{State, lock};
use crate::store::StoreError;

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
    /// Serializes joining, merging, removing and the settings.
    change: tokio::sync::Mutex<()>,
    /// What listens now, and why something doesn't.
    listeners: Mutex<listen::Listeners>,
    /// The live connections of Fleet members, by id.
    connections: Mutex<HashMap<u64, accept::Live>>,
    /// Bounds the connections in their handshake.
    handshakes: Arc<Semaphore>,
    /// The same, counted for each source address.
    sources: sources::Sources,
    /// The list's changes waiting to be passed on.
    gossip: gossip::Gossip,
    /// Stop and shutdown signals for new Fleet connections. The connections
    /// take their own store reference so the Fleet cannot keep its store alive.
    server_signals: OnceLock<(Arc<watch::Sender<bool>>, watch::Receiver<bool>)>,
    /// The background tasks: passing on, upkeep and the tunnel socket.
    tasks: Mutex<Vec<JoinHandle<()>>>,
    /// The next connection's id.
    next: AtomicU64,
}

impl Fleet {
    /// The Fleet as the store holds it. The key isn't read here: a Machine
    /// that never joined never asks the keyring.
    pub(crate) fn load(state: &State) -> Result<Self, StoreError> {
        let (list, setting) = store::load(state)?;
        Ok(Self {
            list: Mutex::new(list),
            secret: Mutex::new(None),
            setting: Mutex::new(setting),
            change: tokio::sync::Mutex::new(()),
            listeners: Mutex::default(),
            connections: Mutex::default(),
            handshakes: Arc::new(Semaphore::new(HANDSHAKES_AT_ONCE)),
            sources: sources::Sources::default(),
            gossip: gossip::Gossip::default(),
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

    /// How many Merges this daemon has passed on, for the tests.
    #[cfg(test)]
    pub(crate) fn passed_on(&self) -> u64 {
        self.gossip.sent()
    }
}

/// The answer to a request about the Fleet.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: FleetRequest,
) -> Result<Response, Failure> {
    requests::handle(shared, request).await
}

/// Starts what the Fleet runs beside the requests: the tunnel socket, the
/// passing on, the upkeep, and, for a Machine that joined before, its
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
    if !lock(&fleet.list).members.is_empty() {
        requests::resume(shared).await;
    }
    let mut tasks = lock(&fleet.tasks);
    tasks.push(tokio::spawn(gossip::run(Arc::clone(shared))));
    tasks.push(tokio::spawn(listen::maintain(Arc::clone(shared))));
    match tunnel::bind(shared) {
        Ok(listener) => tasks.push(tokio::spawn(tunnel::run(Arc::clone(shared), listener))),
        Err(error) => tracing::error!(
            %error,
            "couldn't listen on the Fleet's tunnel socket; this Environment can't reach the Fleet for an app"
        ),
    }
}

/// Stops what [`start`] started and ends every Fleet connection, giving them
/// `grace` to finish what they were asked, then removes the tunnel socket.
/// Returns whether any connection outlasted the grace period.
pub(crate) async fn stop(shared: &Shared, grace: Duration) -> bool {
    let fleet = &shared.fleet;
    let tasks = std::mem::take(&mut *lock(&fleet.tasks));
    for task in &tasks {
        task.abort();
    }
    for task in tasks {
        let _ended = task.await;
    }
    listen::stop(fleet).await;
    let live: Vec<_> = lock(&fleet.connections)
        .drain()
        .map(|(_, live)| live)
        .collect();
    let finishing = async {
        for live in &live {
            while !live.task.is_finished() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    };
    let timed_out = timeout(grace, finishing).await.is_err();
    if timed_out {
        tracing::warn!("a Fleet connection didn't end in time; dropping it");
    }
    for live in live {
        live.task.abort();
    }
    let socket = shared.config.places.fleet_tunnel_socket();
    match std::fs::remove_file(&socket) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(%error, socket = %socket.display(), "couldn't remove the Fleet's tunnel socket");
        }
    }
    timed_out
}
