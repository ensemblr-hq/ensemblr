//! The Account keys end-to-end encryption needs (ADR 0098): signing in with
//! a Recovery key, unlocking an Account, showing a new Recovery key once,
//! and the fingerprints of the Accounts in a shared Task.

use concierge_core::{AccountId, TaskId};
use concierge_protocol::{
    AccountKeyRequest, AccountKeyStatus, AccountsStatus, CollaboratorKey, Request, Response,
    SharedTask,
};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// [`Client::sign_in_account`] for an Account that exists already, with
    /// its Recovery key. A key that doesn't open the Account key still
    /// signs the Machine in, locked: [`Client::account_keys`] says so.
    ///
    /// # Errors
    ///
    /// As [`Client::sign_in_account`].
    pub async fn sign_in_account_with_key(
        &self,
        code: String,
        recovery_key: String,
    ) -> Result<AccountsStatus, ClientError> {
        match self
            .request(Request::AccountKey(
                AccountKeyRequest::SignInAccountWithKey { code, recovery_key },
            ))
            .await?
        {
            Response::Accounts { status } => Ok(*status),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Unlocks `account` with its Recovery key, and it starts syncing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a key
    /// that isn't one, or doesn't open the Account key, fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn unlock_account(
        &self,
        account: AccountId,
        recovery_key: String,
    ) -> Result<Vec<AccountKeyStatus>, ClientError> {
        self.keys_request(AccountKeyRequest::UnlockAccount {
            account,
            recovery_key,
        })
        .await
    }

    /// The keys of each Account this Machine is signed in to, with a
    /// Recovery key waiting to be shown once.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn account_keys(&self) -> Result<Vec<AccountKeyStatus>, ClientError> {
        self.keys_request(AccountKeyRequest::AccountKeys).await
    }

    /// Says the user has kept `account`'s Recovery key, which the daemon
    /// then forgets.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn recovery_key_seen(
        &self,
        account: AccountId,
    ) -> Result<Vec<AccountKeyStatus>, ClientError> {
        self.keys_request(AccountKeyRequest::RecoveryKeySeen { account })
            .await
    }

    /// Makes a new Recovery key for `account`, which replaces the old one,
    /// and answers with it waiting to be shown.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// locked Account fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest),
    /// a server that refuses or can't be reached with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    pub async fn new_recovery_key(
        &self,
        account: AccountId,
    ) -> Result<Vec<AccountKeyStatus>, ClientError> {
        self.keys_request(AccountKeyRequest::NewRecoveryKey { account })
            .await
    }

    /// The fingerprints of the Accounts in `task`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn collaborator_keys(
        &self,
        task: TaskId,
    ) -> Result<Vec<CollaboratorKey>, ClientError> {
        match self
            .request(Request::CollaboratorKeys(SharedTask { task }))
            .await?
        {
            Response::CollaboratorKeys { keys } => Ok(keys),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn keys_request(
        &self,
        request: AccountKeyRequest,
    ) -> Result<Vec<AccountKeyStatus>, ClientError> {
        match self.request(Request::AccountKey(request)).await? {
            Response::AccountKeys { keys } => Ok(keys),
            _ => Err(ClientError::Unexpected),
        }
    }
}
