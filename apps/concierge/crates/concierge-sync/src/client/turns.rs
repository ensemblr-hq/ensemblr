//! The lease on a Task's turn (ADR 0077).

use concierge_core::TaskId;

use super::{Method, SyncClient, SyncError, encode};
use crate::wire::{
    MachineToken, TURNS_PATH, TurnClaim, TurnRenewal, Turns, turn_path, turn_release_path,
};

impl SyncClient {
    /// The turns running in the Account now.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn turns(&self, token: &MachineToken) -> Result<Turns, SyncError> {
        self.json(Method::Get, TURNS_PATH, Some(token), None).await
    }

    /// Claims the turn in `task`. [`TurnClaim::Granted`] holds it for the
    /// lease, which [`renew_turn`](Self::renew_turn) extends, and names the
    /// Machine whose lease ran out if this one took the turn over.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]. Another Machine holding the turn isn't one: it is
    /// [`TurnClaim::Taken`].
    pub async fn claim_turn(
        &self,
        token: &MachineToken,
        task: TaskId,
    ) -> Result<TurnClaim, SyncError> {
        self.json(Method::Post, &turn_path(task), Some(token), None)
            .await
    }

    /// Extends the lease `lease`, which a [`TurnClaim::Granted`] named, on
    /// the turn in `task`. [`TurnClaim::Lost`] says the Machine no longer
    /// holds the turn, because the lease ended or another Machine has it
    /// now: it should stop the turn. A lost turn can't be renewed back;
    /// [`claim_turn`](Self::claim_turn) it again for a new lease.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn renew_turn(
        &self,
        token: &MachineToken,
        task: TaskId,
        lease: u64,
    ) -> Result<TurnClaim, SyncError> {
        let body = encode(&TurnRenewal { lease });
        self.json(Method::Put, &turn_path(task), Some(token), Some(body))
            .await
    }

    /// Lets the turn in `task` go, as it ends, if this Machine holds it
    /// under `lease`. Letting go of a turn this Machine doesn't hold, or
    /// holds under another lease, changes nothing.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn release_turn(
        &self,
        token: &MachineToken,
        task: TaskId,
        lease: u64,
    ) -> Result<(), SyncError> {
        self.send(
            Method::Delete,
            turn_release_path(task, lease),
            Some(token),
            None,
        )
        .await
        .map(drop)
    }
}
