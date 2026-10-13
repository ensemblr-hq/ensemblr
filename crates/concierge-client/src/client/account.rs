//! This Machine's Account on a Sync server, as Settings and
//! `concierge account` show and change it (ADR 0065, ADR 0070).

use concierge_core::MachineId;
use concierge_protocol::{AccountStatus, Request, Response};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Where this Machine stands with its Sync server: signed out, waiting
    /// for a code, or signed in with the Account's Machines. Signed in, the
    /// daemon asks the server for the Machines first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// server that doesn't answer is not an error: the status says so.
    pub async fn account(&self) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::Account).await
    }

    /// Has the Sync server at `server` mail a sign-in code to `email`, and
    /// returns the status with the code on its way. Signing in with the
    /// code makes the Account when the address has none.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// Machine already signed in, and a server or address that can't be
    /// one, fail with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest);
    /// a server that refuses or can't be reached with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    pub async fn send_account_code(
        &self,
        server: String,
        email: String,
    ) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::SendAccountCode { server, email })
            .await
    }

    /// Signs this Machine in with the six digits the server mailed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: no
    /// code waiting, or one that isn't six digits, fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest);
    /// a wrong or expired code, and a server that can't be reached, with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    /// Ask for [`Client::account`] afterwards to see whether the code still
    /// waits.
    pub async fn sign_in_account(&self, code: String) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::SignInAccount { code }).await
    }

    /// Signs this Machine out of its Account, or forgets a code that is
    /// waiting.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses; a
    /// server that can't be reached fails with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer)
    /// and leaves the Machine signed in.
    pub async fn sign_out_account(&self) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::SignOutAccount { force: false })
            .await
    }

    /// Signs this Machine out as [`Client::sign_out_account`] does, but
    /// forgets the Account here whatever the server answers, for a server
    /// that is gone for good or keeps refusing. A server that wasn't told keeps
    /// listing this Machine, and refuses its next sign-in, until another of
    /// the Account's Machines or the server's operator signs it out.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn forget_account(&self) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::SignOutAccount { force: true })
            .await
    }

    /// Signs `machine`, another of the Account's Machines, out.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: this
    /// Machine not signed in fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest),
    /// a server that refuses or can't be reached with
    /// [`FailureKind::SyncServer`](concierge_protocol::FailureKind::SyncServer).
    pub async fn sign_out_machine(&self, machine: MachineId) -> Result<AccountStatus, ClientError> {
        self.account_request(Request::SignOutMachine { machine })
            .await
    }

    /// Sends one of the requests above, each answered with the status.
    async fn account_request(&self, request: Request) -> Result<AccountStatus, ClientError> {
        match self.request(request).await? {
            Response::Account { status } => Ok(*status),
            _ => Err(ClientError::Unexpected),
        }
    }
}
