//! Published copies, and removing a Task from the server for good
//! (ADR 0079, 0095).

use concierge_core::TaskId;

use super::{EVENTS_LIMIT, Method, SyncClient, SyncError, encode};
use crate::wire::{
    MachineToken, PUBLISHED_PATH, PublishedCopies, PublishedCopyInfo, PublishedUpload,
    published_copy_path, published_list_path, task_path,
};

impl SyncClient {
    /// Publishes `copy`, whose files the server already holds as blobs.
    /// Each copy has its own id, so its own address.
    ///
    /// # Errors
    ///
    /// A [`SyncError`], after [`EVENTS_TIMEOUT`](super::EVENTS_TIMEOUT) at
    /// most: a copy is megabytes of base64. A refusal's
    /// [`kind`](SyncError::kind) says why:
    /// [`NotAllowed`](crate::wire::ErrorKind::NotAllowed) when the server
    /// turns publishing off or the Task was removed from it,
    /// [`InvalidRequest`](crate::wire::ErrorKind::InvalidRequest) when the
    /// id is taken or malformed or a file's blob isn't held, and
    /// [`AccountFull`](crate::wire::ErrorKind::AccountFull) when the copy
    /// would take the Account over its limit.
    pub async fn publish(
        &self,
        token: &MachineToken,
        copy: &PublishedUpload,
    ) -> Result<PublishedCopyInfo, SyncError> {
        self.json_within(
            EVENTS_LIMIT,
            Method::Post,
            PUBLISHED_PATH,
            Some(token),
            Some(encode(copy)),
        )
        .await
    }

    /// This Account's Published copies of `task`, newest first.
    ///
    /// # Errors
    ///
    /// A [`SyncError`].
    pub async fn published_copies(
        &self,
        token: &MachineToken,
        task: TaskId,
    ) -> Result<PublishedCopies, SyncError> {
        self.json(Method::Get, &published_list_path(task), Some(token), None)
            .await
    }

    /// Unpublishes this Account's copy `id`, with its files.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotFound`](crate::wire::ErrorKind::NotFound) when
    /// the Account has no copy with that id.
    pub async fn unpublish(&self, token: &MachineToken, id: &str) -> Result<(), SyncError> {
        self.send(Method::Delete, published_copy_path(id), Some(token), None)
            .await
            .map(drop)
    }

    /// Removes `task` from the server for good: its events become
    /// tombstones, and its blobs and Published copies go.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`NotAllowed`](crate::wire::ErrorKind::NotAllowed)
    /// when another Account started the Task.
    pub async fn remove_task(&self, token: &MachineToken, task: TaskId) -> Result<(), SyncError> {
        self.send(Method::Delete, task_path(task), Some(token), None)
            .await
            .map(drop)
    }
}
