//! Tasks shared between Accounts (ADR 0086).

use ensemblr_base::{AccountId, EmailAddress};
use uuid::Uuid;

use super::{Method, SyncClient, SyncError, encode};
use crate::wire::{
    AccountInfo, FIND_ACCOUNT_PATH, FindAccount, MachineToken, Typing, account_key_path,
    typing_path,
};

impl SyncClient {
    /// The Account on this server with the id `account`, with its public
    /// key.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// no Account has that id.
    pub async fn account_by_id(
        &self,
        token: &MachineToken,
        account: AccountId,
    ) -> Result<AccountInfo, SyncError> {
        self.json(Method::Get, &account_key_path(account), Some(token), None)
            .await
    }

    /// The Account on this server with the email address `email`.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// no Account has that address.
    pub async fn find_account(
        &self,
        token: &MachineToken,
        email: &EmailAddress,
    ) -> Result<AccountInfo, SyncError> {
        let body = encode(&FindAccount {
            email: email.clone(),
        });
        self.json(Method::Post, FIND_ACCOUNT_PATH, Some(token), Some(body))
            .await
    }

    /// Tells the Machines of the other Accounts that share `task` whether
    /// this Machine's user is typing in it.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// the Task isn't shared with this Account.
    pub async fn typing(
        &self,
        token: &MachineToken,
        task: Uuid,
        typing: bool,
    ) -> Result<(), SyncError> {
        let body = encode(&Typing { typing });
        self.send(Method::Post, typing_path(task), Some(token), Some(body))
            .await
            .map(drop)
    }
}
