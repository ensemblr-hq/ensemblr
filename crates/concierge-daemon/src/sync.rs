//! Syncing this Machine with the other Machines of its Account through the
//! Sync server (ADR 0065).
//!
//! - The log goes up and comes down in rounds (ADR 0073). Events from
//!   another Machine are ingested by the store, which rebuilds only what a
//!   late event touches, and reach the UIs as if they had happened here.
//! - [`files`] carries what isn't an event: each Task's Scratch and Claude
//!   Code transcript (ADR 0074), and each Project's Instructions and Memory,
//!   merged three ways (ADR 0075). It also decides which of a Task's
//!   Folders this Machine has (ADR 0076).
//! - A turn holds a lease on the server while it runs, and a message
//!   written while another Machine holds it waits here (ADR 0077).
//! - "Run now" on a Machine that isn't one of an Automation's Run machines
//!   asks each of them through the server (ADR 0078, 0092).
//!
//! A Machine that isn't signed in syncs nothing and works as it always has.
//!
//! The engine ([`spawn_engine`]) decides when a round runs; the round
//! pulls and pushes events, `apply` tells the UIs about what arrived, and
//! `turns` keeps the leases (ADR 0077). The [`Hub`] is what they share with
//! the rest of the daemon.

mod apply;
mod backoff;
mod engine;
pub(crate) mod files;
mod hub;
mod removal;
mod round;
mod runs;
pub(crate) mod turns;

use concierge_core::MachineId;
use concierge_sync::client::SyncClient;
use concierge_sync::wire::MachineToken;

pub(crate) use backoff::Backoff;
pub(crate) use engine::spawn as spawn_engine;
pub(crate) use hub::Hub;
pub(crate) use removal::remove_from_server;
pub(crate) use runs::request as request_run;

use crate::registry::Shared;

/// What a request to the Sync server needs: the signed-in Account's client
/// and this Machine's token.
#[derive(Debug, Clone)]
pub(crate) struct ServerSession {
    /// The Sync server's API.
    pub(crate) client: SyncClient,
    /// This Machine's token.
    pub(crate) token: MachineToken,
}

/// The signed-in Account's session, or `None` when this Machine isn't
/// signed in to one.
pub(crate) async fn session(shared: &Shared) -> Option<ServerSession> {
    let (client, token) = shared.account.session().await?;
    Some(ServerSession { client, token })
}

/// The address of the Sync server this Machine is signed in to, or `None`
/// when it isn't signed in to one.
pub(crate) async fn server_address(shared: &Shared) -> Option<String> {
    let (client, _) = shared.account.session().await?;
    Some(client.address().to_string())
}

/// What the Account's Machines call `machine`, for "At work on <Machine>",
/// "On <Machine>" and the names of Conflict copies. A Machine the server
/// never named is called by the start of its id.
pub(crate) fn machine_name(shared: &Shared, machine: MachineId) -> String {
    shared
        .account
        .machine_name(machine)
        .unwrap_or_else(|| machine.to_string().chars().take(8).collect())
}
