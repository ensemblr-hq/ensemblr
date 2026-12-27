//! This Machine's Accounts on Sync servers, as Settings and
//! `concierge account` show and change them (ADR 0065, 0070, 0097).

use concierge_core::{AccountId, MachineId};
use concierge_protocol::{AccountAlias, AccountsStatus, Request, Response};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Every Account this Machine is signed in to, with each one's
    /// Machines, and the sign-in on its way. The daemon asks each server for
    /// its Machines first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// server that doesn't answer is not an error: its Account's `problem`
    /// says so.
    pub async fn accounts(&self) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::Accounts).await
    }

    /// Has the Sync server at `server` mail a sign-in code to `email`, for
    /// one more Account, and returns the Accounts with the code on its way.
    /// Signing in with the code makes the Account when the address has
    /// none.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// server this Machine has an Account on already, and a server or
    /// address that can't be one, fail with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest);
    /// a server that refuses or can't be reached with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    pub async fn send_account_code(
        &self,
        server: String,
        email: String,
    ) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SendAccountCode { server, email })
            .await
    }

    /// Signs this Machine in to the Account the waiting code is for, with
    /// the six digits the server mailed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: no
    /// code waiting, or one that isn't six digits, fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest);
    /// a wrong code with
    /// [`FailureKind::WrongCode`](concierge_protocol::FailureKind::WrongCode);
    /// an expired code, and a server that can't be reached, with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    /// Ask for [`Client::accounts`] afterwards to see whether the code
    /// still waits.
    pub async fn sign_in_account(&self, code: String) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SignInAccount { code }).await
    }

    /// Forgets the code that is waiting, if one is.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn cancel_account_sign_in(&self) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::CancelAccountSignIn).await
    }

    /// Signs this Machine out of `account`, which removes the Account's
    /// things from this Machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses; a
    /// server that can't be reached fails with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer)
    /// and leaves the Machine signed in.
    pub async fn sign_out_account(
        &self,
        account: AccountId,
    ) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SignOutAccount {
            account,
            force: false,
        })
        .await
    }

    /// Signs this Machine out of `account` as [`Client::sign_out_account`]
    /// does, but forgets the Account here whatever the server answers, for a
    /// server that is gone for good or keeps refusing. A server that wasn't
    /// told keeps listing this Machine, and refuses its next sign-in, until
    /// another of the Account's Machines or the server's operator signs it
    /// out.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn forget_account(&self, account: AccountId) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SignOutAccount {
            account,
            force: true,
        })
        .await
    }

    /// Signs `machine`, another of `account`'s Machines, out.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: this
    /// Machine not signed in to `account` fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest),
    /// a server that refuses or can't be reached with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    pub async fn sign_out_machine(
        &self,
        account: AccountId,
        machine: MachineId,
    ) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SignOutMachine { account, machine })
            .await
    }

    /// Gives `account` the Alias `alias` on this Machine, or takes its
    /// Alias away with `None` or a blank one (ADR 0100).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: this
    /// Machine not signed in to `account` fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn set_account_alias(
        &self,
        account: AccountId,
        alias: Option<String>,
    ) -> Result<AccountsStatus, ClientError> {
        self.account_request(Request::SetAccountAlias(AccountAlias { account, alias }))
            .await
    }

    /// Sends `request`, one the daemon answers with the Accounts, and
    /// returns them.
    ///
    /// # Errors
    ///
    /// The daemon can't be reached, refuses, or answers something else.
    pub(super) async fn account_request(
        &self,
        request: Request,
    ) -> Result<AccountsStatus, ClientError> {
        match self.request(request).await? {
            Response::Accounts { status } => Ok(*status),
            _ => Err(ClientError::Unexpected),
        }
    }
}
