//! Syncing this Machine with the other Machines of each of its Accounts
//! through the Account's Sync server (ADR 0065, 0097).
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
//! Each Account this Machine is signed in to syncs on its own, with an
//! engine of its own (ADR 0097): one server that is down stops only its
//! Account. What lives on This Machine only syncs nothing, as a Machine
//! signed in to no Account always has.
//!
//! The engine ([`spawn_engine`]) decides when a round runs; the round
//! pulls and pushes events, `apply` tells the UIs about what arrived, and
//! `turns` keeps the leases (ADR 0077). The [`Hub`] is what they share with
//! the rest of the daemon.

mod apply;
mod backoff;
mod engine;
mod envelope;
pub(crate) mod files;
mod fingerprints;
mod hub;
mod inbound;
mod moves;
mod removal;
mod round;
mod runs;
pub(crate) mod turns;

use concierge_core::{AccountChoice, AccountId, MachineId};
use concierge_store::Thing;
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::MachineToken;

pub(crate) use backoff::Backoff;
pub(crate) use engine::spawn as spawn_engine;
pub(crate) use fingerprints::{collaborator_keys, pin};
pub(crate) use hub::Hub;
pub(crate) use moves::{Moves, move_task_into, move_thing, spawn as spawn_moves};
pub(crate) use removal::{CURSOR_KEY, refuse_unsent, remove_away, remove_from_server};
pub(crate) use round::{DIVERGED_KEY, HELD_KEY};
pub(crate) use runs::request as request_run;

use std::sync::Arc;

use uuid::Uuid;

use crate::account::{Account, AccountKeys};
use crate::registry::Shared;

/// What a request to a Sync server needs: an Account's client and this
/// Machine's token there, and which Account and stream they are.
#[derive(Debug, Clone)]
pub(crate) struct ServerSession {
    /// The Sync server's API.
    pub(crate) client: SyncClient,
    /// This Machine's token.
    pub(crate) token: MachineToken,
    /// The Account.
    pub(crate) account: AccountId,
    /// The Account's stream: the Machine id its server knows this Machine
    /// by (ADR 0097).
    pub(crate) stream: MachineId,
    /// The Account's keys, or `None` while it is locked here (ADR 0098).
    pub(crate) keys: Option<Arc<AccountKeys>>,
}

impl From<&Account> for ServerSession {
    fn from(account: &Account) -> Self {
        Self {
            client: account.client().clone(),
            token: account.token().clone(),
            account: account.id,
            stream: account.stream,
            keys: account.keys(),
        }
    }
}

impl ServerSession {
    /// The id the server files the Skill called `name` under: one made with
    /// the Account key (ADR 0098). A locked Account sent no Skill, so its
    /// nil id names none.
    pub(crate) fn skill_scope(&self, name: &str) -> Uuid {
        self.keys
            .as_ref()
            .map_or_else(Uuid::nil, |keys| keys.skill_scope(name))
    }
}

/// The session of `account`, or `None` when this Machine isn't signed in
/// to it.
pub(crate) fn session(shared: &Shared, account: AccountId) -> Option<ServerSession> {
    shared
        .accounts
        .get(account)
        .map(|account| ServerSession::from(&*account))
}

/// The session of the Account `choice` names, or `None` for This Machine
/// only and an Account this Machine isn't signed in to.
pub(crate) fn session_in(shared: &Shared, choice: AccountChoice) -> Option<ServerSession> {
    match choice {
        AccountChoice::Account(account) => session(shared, account),
        AccountChoice::ThisMachineOnly => None,
    }
}

/// The session of the Account `thing` lives in, or `None` when it lives on
/// This Machine only, or in an Account this Machine isn't signed in to: it
/// talks to no server then, as a Machine signed in to none did.
pub(crate) fn session_for(shared: &Shared, thing: &Thing) -> Option<ServerSession> {
    session_in(shared, shared.store.home_now(thing))
}

/// The meta key of the sync note `key` about `account`'s server: each
/// Account keeps its own (ADR 0097).
pub(crate) fn account_key(key: &str, account: AccountId) -> String {
    format!("{key}:{account}")
}

/// What the Machines of this Machine's Accounts call `machine`, for "At
/// work on <Machine>", "On <Machine>" and the names of Conflict copies. A
/// Machine no server named is called by the start of its id.
pub(crate) fn machine_name(shared: &Shared, machine: MachineId) -> String {
    shared
        .accounts
        .machine_name(machine)
        .unwrap_or_else(|| machine.to_string().chars().take(8).collect())
}

/// The stream `thing`'s events go into, read through `reader`: its
/// Account's, or `local`, This Machine only's, for a thing that lives there
/// or that the log holds no start of. See
/// [`StoreHandle::stream_of`](crate::store::StoreHandle::stream_of).
pub(crate) fn stream_in(
    reader: &concierge_store::Reader,
    thing: &Thing,
    local: MachineId,
) -> Result<MachineId, concierge_store::StoreError> {
    let home = reader
        .home(thing)?
        .unwrap_or(AccountChoice::ThisMachineOnly);
    Ok(reader.stream_for(home)?.unwrap_or(local))
}
