//! Each TCP connection the listener accepts: `ensemblr_fleet::accept` with the
//! list's `admits`, then `connection::serve` over the halves, tagged with the
//! peer's key (ADR 0192).
//!
//! The order is the point. A connection is read for nothing but the Fleet's
//! preamble and Noise's first message until the caller's key is in the list;
//! a key that isn't there is closed on without a byte written back, and only
//! a stream that passed is handed to `serve`, which then wants ADR 0105's
//! `Hello` before any request.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::MachineKey;
use ensemblr_fleet::{FleetError, FleetStream, MachineSecret};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::OwnedSemaphorePermit;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::sleep;

use super::Fleet;
use super::sources::SourceSlot;
use crate::connection::{self, Peer, Server};
use crate::outbox::ConnectionId;
use crate::shared::Shared;
use crate::state::lock;

/// How many live connections one member key may hold. A member opens one for
/// each tunnel its app asked for, and a few more while it races an address.
pub(super) const CONNECTIONS_PER_PEER: usize = 16;

/// A live connection of a Fleet member: who it is, and its task, which
/// aborting ends.
#[derive(Debug)]
pub(super) struct Live {
    pub(super) peer: MachineKey,
    pub(super) task: JoinHandle<()>,
}

/// Accepts callers on `listener` until it is aborted: each handshake runs in
/// this task's own set, so ending the listener ends the handshakes with it,
/// and a stream that passes becomes a connection of its own.
pub(super) async fn run(shared: Arc<Shared>, listener: TcpListener, secret: Arc<MachineSecret>) {
    let mut handshakes = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, from)) => {
                    let Some(slot) = shared.fleet.sources.enter(from.ip()) else {
                        tracing::debug!(%from, "too many Fleet handshakes from one address; closed a caller");
                        continue;
                    };
                    let Ok(permit) = Arc::clone(&shared.fleet.handshakes).try_acquire_owned() else {
                        tracing::debug!(%from, "too many Fleet handshakes at once; closed a caller");
                        continue;
                    };
                    handshakes.spawn(handshake(
                        Arc::clone(&shared),
                        Arc::clone(&secret),
                        stream,
                        (permit, slot),
                    ));
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a Fleet connection");
                    // Out of file descriptors, say: don't spin.
                    sleep(Duration::from_millis(100)).await;
                }
            },
            Some(done) = handshakes.join_next(), if !handshakes.is_empty() => {
                if let Ok(Some(stream)) = done {
                    register(&shared, stream);
                }
            }
        }
    }
}

/// The Noise handshake: the stream when its caller is a member, nothing
/// otherwise. The permit and the source's place are given back when it ends.
async fn handshake(
    shared: Arc<Shared>,
    secret: Arc<MachineSecret>,
    stream: TcpStream,
    places: (OwnedSemaphorePermit, SourceSlot),
) -> Option<FleetStream<TcpStream>> {
    let _places = places;
    if let Err(error) = stream.set_nodelay(true) {
        tracing::debug!(%error, "couldn't turn Nagle's algorithm off on a Fleet connection");
    }
    let fleet = &shared.fleet;
    let admit = |key: &MachineKey| {
        let admitted = fleet.admits(key);
        if !admitted {
            tracing::debug!(caller = %key.fingerprint(), "a Fleet caller isn't a member; closing on it");
        }
        admitted
    };
    match ensemblr_fleet::accept(stream, &secret, shared.config.product.channel, admit).await {
        Ok((_, stream)) => Some(stream),
        Err(error @ FleetError::Version { .. }) => {
            tracing::info!(%error, "turned a Fleet caller of another version away");
            None
        }
        Err(error) => {
            tracing::debug!(%error, "a Fleet caller didn't get through the handshake");
            None
        }
    }
}

/// Serves a connection that passed its handshake, and remembers it so a
/// removal can end it.
fn register(shared: &Arc<Shared>, stream: FleetStream<TcpStream>) {
    let fleet = &shared.fleet;
    let Some((stop, stopping)) = fleet.server_signals.get().cloned() else {
        return;
    };
    let server = Server {
        shared: Arc::clone(shared),
        stop,
        stopping,
    };
    let peer = stream.peer();
    let (reader, writer) = stream.into_split();
    let id = fleet.next_connection();
    {
        // Held until the task is in the table, so a connection that ends at
        // once finds itself there to be forgotten.
        let mut live = lock(&fleet.connections);
        // A replayed first message passes `admit` every time, so a member's
        // key alone can't be allowed to hold sockets without end.
        if live.values().filter(|held| held.peer == peer).count() >= CONNECTIONS_PER_PEER {
            tracing::debug!(peer = %peer.fingerprint(), "too many connections from one Fleet member; closed one");
            return;
        }
        let task = tokio::spawn({
            let shared = Arc::clone(shared);
            async move {
                connection::serve(reader, writer, server, ConnectionId(id), Peer::Fleet(peer))
                    .await;
                forget(&shared.fleet, id);
            }
        });
        live.insert(id, Live { peer, task });
    }
    // A removal that landed between the handshake and the table has already
    // looked for this connection and missed it: look again.
    if !fleet.admits(&peer) {
        kick(fleet, |key| *key == peer);
    }
}

fn forget(fleet: &Fleet, id: u64) {
    lock(&fleet.connections).remove(&id);
}

/// Ends every live connection whose peer `doomed` names → how many.
pub(super) fn kick(fleet: &Fleet, mut doomed: impl FnMut(&MachineKey) -> bool) -> usize {
    let mut live = lock(&fleet.connections);
    let ids: Vec<u64> = live
        .iter()
        .filter(|(_, held)| doomed(&held.peer))
        .map(|(id, _)| *id)
        .collect();
    for id in &ids {
        if let Some(held) = live.remove(id) {
            tracing::info!(peer = %held.peer.fingerprint(), "ended a Fleet connection");
            held.task.abort();
        }
    }
    ids.len()
}

/// Ends every live connection.
pub(super) fn kick_all(fleet: &Fleet) -> usize {
    kick(fleet, |_| true)
}
