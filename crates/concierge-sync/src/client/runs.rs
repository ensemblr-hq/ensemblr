//! Runs a Machine asks an Automation's Run machines to start (ADR 0078, 0092).

use super::{Method, SyncClient, SyncError, encode};
use crate::wire::{
    MachineToken, RUNS_PATH, RunRequest, RunRequestId, RunRequested, RunRequests, run_request_path,
};

impl SyncClient {
    /// Asks `request.home`, one of an Automation's Run machines, to start a
    /// Run now. The server keeps the request until that Machine
    /// acknowledges it.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// that Machine isn't signed in to the Account.
    pub async fn request_run(
        &self,
        token: &MachineToken,
        request: &RunRequest,
    ) -> Result<RunRequested, SyncError> {
        self.json(Method::Post, RUNS_PATH, Some(token), Some(encode(request)))
            .await
    }

    /// The requests waiting for this Machine as a Run machine, the oldest
    /// first.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn run_requests(&self, token: &MachineToken) -> Result<RunRequests, SyncError> {
        self.json(Method::Get, RUNS_PATH, Some(token), None).await
    }

    /// Tells the server this Machine saw the request `id`, which it then
    /// forgets.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// this Machine has no such request.
    pub async fn ack_run_request(
        &self,
        token: &MachineToken,
        id: RunRequestId,
    ) -> Result<(), SyncError> {
        self.send(Method::Delete, run_request_path(id), Some(token), None)
            .await
            .map(drop)
    }
}
