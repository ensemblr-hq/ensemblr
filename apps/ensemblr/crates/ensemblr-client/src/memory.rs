//! [`Client`]'s shared memory requests (ADR 0318), and the list's
//! subscription, which [`Client::subscribe_memory`] follows as a
//! [`MemoryFeed`].

use std::fmt;

use ensemblr_protocol::{
    Memory, MemoryDraft, MemoryId, MemoryList, MemoryPlace, MemoryRequest, MemoryResponse,
    MemoryUpdate, Request, Response, Update,
};
use ensemblr_socket::Step;

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::Live;

impl Client {
    /// The memory `id`, with its text.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as when it was deleted or moved.
    pub async fn memory(&self, id: MemoryId) -> Result<Memory, ClientError> {
        match self.memory_request(MemoryRequest::Read { id }).await? {
            MemoryResponse::Memory { memory } => Ok(memory),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Saves `draft` in `place` as the user's own, in place of `replaces` when
    /// it is given. Returns the new memory's id.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as when a field is over its limits, the text holds a
    /// secret or `replaces` is gone.
    pub async fn save_memory(
        &self,
        place: MemoryPlace,
        draft: MemoryDraft,
        replaces: Option<MemoryId>,
    ) -> Result<MemoryId, ClientError> {
        let request = MemoryRequest::Save {
            place,
            draft,
            replaces,
        };
        match self.memory_request(request).await? {
            MemoryResponse::Saved { id } => Ok(id),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Moves the memories `ids` to `to`; one already gone or there is skipped.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_memories(
        &self,
        ids: Vec<MemoryId>,
        to: MemoryPlace,
    ) -> Result<(), ClientError> {
        self.done_memory(MemoryRequest::Move { ids, to }).await
    }

    /// Deletes the memory `id`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as when it was gone already.
    pub async fn delete_memory(&self, id: MemoryId) -> Result<(), ClientError> {
        self.done_memory(MemoryRequest::Delete { id }).await
    }

    /// Turns the daemon's Shared memory switch `on` or off.
    ///
    /// # Errors
    ///
    /// A [`ClientError`], as when the daemon can't write it.
    pub async fn set_shared_memory(&self, on: bool) -> Result<(), ClientError> {
        self.done_memory(MemoryRequest::Set { on }).await
    }

    /// Follows the list of every memory: as it is now, then after each change.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn subscribe_memory(&self) -> Result<MemoryFeed, ClientError> {
        let (live, list) = open(self).await?;
        Ok(MemoryFeed {
            client: self.clone(),
            live,
            list,
        })
    }

    /// Sends `request` about the memory and returns its answer.
    async fn memory_request(&self, request: MemoryRequest) -> Result<MemoryResponse, ClientError> {
        match self.request(Request::Memory(request)).await? {
            Response::Memory(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends `request` and expects `Done`.
    async fn done_memory(&self, request: MemoryRequest) -> Result<(), ClientError> {
        match self.memory_request(request).await? {
            MemoryResponse::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }
}

/// Opens the list's subscription on `client`.
async fn open(client: &Client) -> Result<(Live, MemoryList), ClientError> {
    client
        .open_subscription(
            Request::Memory(MemoryRequest::Subscribe),
            |response| match response {
                Response::Memory(MemoryResponse::Subscribed { list }) => Some(list),
                _ => None,
            },
        )
        .await
}

/// What the memory's subscription says next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryEvent {
    /// The list changed, or is back after a dropped connection.
    Changed(MemoryList),
    /// The connection dropped; the next call subscribes again.
    Disconnected,
}

/// Follows the list of memories. Dropping it ends the subscription.
pub struct MemoryFeed {
    client: Client,
    live: Live,
    list: MemoryList,
}

impl fmt::Debug for MemoryFeed {
    /// Writes to `f` whether the subscription is connected.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryFeed")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl MemoryFeed {
    /// The list as this feed last heard it.
    #[must_use]
    pub const fn list(&self) -> &MemoryList {
        &self.list
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix, such as another protocol
    /// version.
    pub async fn next(&mut self) -> Result<MemoryEvent, ClientError> {
        loop {
            let update = match self
                .live
                .next(|| open(&self.client), ClientError::is_transient)
                .await?
            {
                Step::Update(update) => update,
                Step::Disconnected => return Ok(MemoryEvent::Disconnected),
                Step::Resubscribed(list) => {
                    self.list.clone_from(&list);
                    return Ok(MemoryEvent::Changed(list));
                }
            };
            if let Update::Memory(MemoryUpdate::Changed { list }) = update {
                self.list.clone_from(&list);
                return Ok(MemoryEvent::Changed(list));
            }
        }
    }
}
