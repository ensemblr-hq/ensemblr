//! What inviting asks of the Sync server beyond [`crate::sync::port`]:
//! the Account behind an email address, and which Machines are this
//! Account's. The engine answers it (`sync/engine/directory.rs`).

use std::future::Future;

use ensemblr_core::{AccountId, EmailAddress, MachineId};

use crate::shared::Shared;
use crate::sync::port::SyncProblem;

/// An Account the server found by its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FoundAccount {
    /// It.
    pub(crate) account: AccountId,
    /// Its public key, as the server gives it: what its keys are sealed
    /// to.
    pub(crate) public_key: String,
    /// The key's fingerprint (ADR 0098).
    pub(crate) fingerprint: String,
}

/// The Accounts on the server, as inviting needs them.
pub(crate) trait Directory: Send + Sync {
    /// Whether this Machine is signed in.
    fn signed_in(&self) -> bool;

    /// The Account at `email`, if one exists on the server.
    fn find_account(
        &self,
        email: &EmailAddress,
    ) -> impl Future<Output = Result<Option<FoundAccount>, SyncProblem>> + Send;

    /// Whether the Machine whose events are `machine`'s is one of this
    /// Account's.
    fn owns(&self, machine: MachineId) -> bool;
}

/// The directory inviting uses.
pub(crate) fn of(shared: &Shared) -> &impl Directory {
    &shared.sync.engine
}
