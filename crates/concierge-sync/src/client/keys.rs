//! The Account's wrapped key, and removing things from the server for good
//! (ADR 0097, 0098).

use uuid::Uuid;

use super::{Method, SyncClient, SyncError, encode};
use crate::wire::{
    ACCOUNT_KEY_PATH, AccountKeyReplacement, MachineToken, REMOVALS_PATH, ScopeRemovals,
};

impl SyncClient {
    /// Replaces the Account's wrapped key with `wrapped_key`, the Account
    /// key wrapped with a new Recovery key, in standard base64, and gives
    /// the Account `public_key` if it has no public key yet.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn replace_account_key(
        &self,
        token: &MachineToken,
        wrapped_key: &str,
        public_key: Option<&str>,
    ) -> Result<(), SyncError> {
        let body = encode(&AccountKeyReplacement {
            wrapped_key: wrapped_key.to_owned(),
            public_key: public_key.map(str::to_owned),
        });
        self.send(
            Method::Put,
            ACCOUNT_KEY_PATH.to_owned(),
            Some(token),
            Some(body),
        )
        .await
        .map(drop)
    }

    /// Removes `scopes` from the server for good, for what moved to another
    /// Account that isn't a Task: the Account's events with those scopes
    /// become tombstones.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn remove_scopes(
        &self,
        token: &MachineToken,
        scopes: Vec<Uuid>,
    ) -> Result<(), SyncError> {
        let body = encode(&ScopeRemovals { scopes });
        self.send(
            Method::Post,
            REMOVALS_PATH.to_owned(),
            Some(token),
            Some(body),
        )
        .await
        .map(drop)
    }
}
