//! The Account's wrapped key, and removing things from the server for good
//! (ADR 0097, 0098).

use uuid::Uuid;

use super::{Method, SyncClient, SyncError, encode};
use crate::wire::{
    ACCOUNT_KEY_PATH, AccountKeyReplacement, MAX_REMOVED_SCOPES, MachineToken, REMOVALS_PATH,
    ScopeRemovals,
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
    /// become tombstones. The server takes
    /// [`MAX_REMOVED_SCOPES`] in a request and throttles them, so a long list
    /// goes in requests of that size, in order; it stops at the first one
    /// that fails, and asking again repeats the rest harmlessly.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn remove_scopes(
        &self,
        token: &MachineToken,
        scopes: Vec<Uuid>,
    ) -> Result<(), SyncError> {
        for chunk in scopes.chunks(MAX_REMOVED_SCOPES) {
            let body = encode(&ScopeRemovals {
                scopes: chunk.to_vec(),
            });
            self.send(
                Method::Post,
                REMOVALS_PATH.to_owned(),
                Some(token),
                Some(body),
            )
            .await?;
        }
        Ok(())
    }
}
