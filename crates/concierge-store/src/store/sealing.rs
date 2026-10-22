//! Keeping the keys end-to-end encryption needs beside the log, and the
//! events waiting for theirs (ADR 0098). See [`crate::keys`].

use concierge_core::{AccountId, MachineId};

use super::Store;
use crate::error::StoreError;
use crate::keys::{self, PendingEvent, TaskKey};

impl Store {
    /// Keeps `keys`, which other Accounts sealed to `account`, for
    /// decrypting their Tasks' events and encrypting this Machine's own in
    /// them. A key already kept stays as it is.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn keep_task_keys(
        &mut self,
        account: AccountId,
        keys: &[TaskKey],
    ) -> Result<(), StoreError> {
        self.in_transaction(|transaction| keys::keep_task_keys(transaction, account, keys))
    }

    /// Keeps `add`, events a pull of `account` brought that can't be
    /// decrypted yet, and forgets the waiting events `taken` names, which
    /// were decrypted and taken in.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails, and nothing changes.
    pub fn update_pending(
        &mut self,
        account: AccountId,
        add: &[PendingEvent],
        taken: &[(MachineId, u64)],
    ) -> Result<(), StoreError> {
        self.in_transaction(|transaction| keys::update_pending(transaction, account, add, taken))
    }
}
