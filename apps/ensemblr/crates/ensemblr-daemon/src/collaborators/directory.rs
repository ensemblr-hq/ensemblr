//! What inviting asks of the Sync server beyond [`crate::sync::port`]:
//! the Account behind an email address, and which Machines are this
//! Account's. A's engine answers it once it signs in.
//!
//! Merge step (orchestrator, once A is in): `impl Directory for
//! crate::sync::engine::Engine` (`find_account` is the client's
//! `find_account` with the Machine's token, the key's fingerprint as ADR
//! 0098 writes it; `owns` is whether the Account's state lists the
//! Machine), and [`of`]'s body becomes `&shared.sync.engine`.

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
pub(crate) fn of(_shared: &Shared) -> &impl Directory {
    &StandIn
}

/// A directory that is never signed in.
#[derive(Debug)]
struct StandIn;

impl Directory for StandIn {
    fn signed_in(&self) -> bool {
        false
    }

    fn find_account(
        &self,
        _email: &EmailAddress,
    ) -> impl Future<Output = Result<Option<FoundAccount>, SyncProblem>> + Send {
        std::future::ready(Err(SyncProblem::NotSignedIn))
    }

    fn owns(&self, _machine: MachineId) -> bool {
        false
    }
}
