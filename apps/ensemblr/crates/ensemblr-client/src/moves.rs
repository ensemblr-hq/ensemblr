//! [`Client`]'s Move requests, one method for each [`MoveRequest`] (ADR
//! 0194). The first group is asked of the source Environment, the second of
//! the target; [`crate::move_workspace`] drives them in order and undoes
//! them when a step fails.

use std::path::PathBuf;

use ensemblr_core::{EnvironmentId, MoveId, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    BlobChunk, MoveCheck, MoveManifest, MovePrepared, MoveRequest, MoveResponse, MoveState,
    PendingArrival, Request, Response, WorkspaceSummary,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    async fn move_answer(&self, request: MoveRequest) -> Result<MoveResponse, ClientError> {
        match self.request(Request::Move(request)).await? {
            Response::Move(answer) => Ok(answer),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the source whether `workspace` can move now, and what the
    /// dialog shows. Holds nothing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`move` with `not_live`, for one).
    pub async fn move_check(&self, workspace: WorkspaceId) -> Result<MoveCheck, ClientError> {
        match self.move_answer(MoveRequest::Check { workspace }).await? {
            MoveResponse::Checked(check) => Ok(check),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the source to hold `workspace`, check that it isn't busy and
    /// write its package for `to`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `busy`, `too_large`, `no_remote`, `same_environment` or
    /// `not_live`.
    pub async fn move_prepare(
        &self,
        workspace: WorkspaceId,
        to: EnvironmentId,
    ) -> Result<MovePrepared, ClientError> {
        match self
            .move_answer(MoveRequest::Prepare { workspace, to })
            .await?
        {
            MoveResponse::Prepared(prepared) => Ok(*prepared),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Reads up to `len` bytes of the package from `offset`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `unknown` or `expired`.
    pub async fn move_read(
        &self,
        mv: MoveId,
        offset: u64,
        len: u32,
    ) -> Result<BlobChunk, ClientError> {
        match self
            .move_answer(MoveRequest::Read { mv, offset, len })
            .await?
        {
            MoveResponse::Chunk(chunk) => Ok(chunk),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The commit point: the source archives its copy and marks it moved.
    /// Asked again for a finished Move, it answers the same.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `expired`, `unknown` or `failed`.
    pub async fn move_finish(&self, mv: MoveId) -> Result<(), ClientError> {
        match self.move_answer(MoveRequest::Finish { mv }).await? {
            MoveResponse::Finished => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Lifts the source's hold and deletes its package; the Workspace stays
    /// live there.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_abandon(&self, mv: MoveId) -> Result<(), ClientError> {
        match self.move_answer(MoveRequest::Abandon { mv }).await? {
            MoveResponse::Abandoned => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// What became of a Move this Environment started.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn move_status(&self, mv: MoveId) -> Result<MoveState, ClientError> {
        match self.move_answer(MoveRequest::Status { mv }).await? {
            MoveResponse::State { state } => Ok(state),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the target to make room for the package `manifest` describes,
    /// on its clone `project` of the Project. Answers the most bytes one
    /// [`Client::move_write`] may carry.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `already_here` or `disk_full`.
    pub async fn move_receive(
        &self,
        manifest: MoveManifest,
        project: ProjectId,
    ) -> Result<u32, ClientError> {
        match self
            .move_answer(MoveRequest::Receive {
                manifest: Box::new(manifest),
                project,
            })
            .await?
        {
            MoveResponse::Receiving { chunk } => Ok(chunk),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Gives the target the package's next `bytes`, which start at
    /// `offset`. Answers the size it holds now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `out_of_order` or `unknown`.
    pub async fn move_write(
        &self,
        mv: MoveId,
        offset: u64,
        bytes: &[u8],
    ) -> Result<u64, ClientError> {
        let bytes = BlobChunk::new(offset, bytes).bytes;
        match self
            .move_answer(MoveRequest::Write { mv, offset, bytes })
            .await?
        {
            MoveResponse::Received { received } => Ok(received),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the target to check the package's hash and restore the
    /// Workspace from it, not live yet. Answers the new worktree.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `hash_mismatch`, `branch_diverged`, `branch_checked_out`,
    /// `base_missing` or `failed`.
    pub async fn move_apply(&self, mv: MoveId) -> Result<PathBuf, ClientError> {
        match self.move_answer(MoveRequest::Apply { mv }).await? {
            MoveResponse::Applied { worktree } => Ok(worktree),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the target to take the Workspace's events and rows in and make
    /// it live. Asked again for a committed Move, it answers the same.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_commit(&self, mv: MoveId) -> Result<WorkspaceSummary, ClientError> {
        match self.move_answer(MoveRequest::Commit { mv }).await? {
            MoveResponse::Committed(summary) => Ok(*summary),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks the target to remove what it made for a Move that didn't
    /// finish. Refused once the Move is committed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `move` with `committed`.
    pub async fn move_discard(&self, mv: MoveId) -> Result<(), ClientError> {
        match self.move_answer(MoveRequest::Discard { mv }).await? {
            MoveResponse::Discarded => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The arrivals the target holds that no app has finished.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn move_pending(&self) -> Result<Vec<PendingArrival>, ClientError> {
        match self.move_answer(MoveRequest::Pending).await? {
            MoveResponse::Pending { arrivals } => Ok(arrivals),
            _ => Err(ClientError::Unexpected),
        }
    }
}
