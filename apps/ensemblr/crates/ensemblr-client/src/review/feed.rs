//! Phase 10's subscriptions: a change list, a worktree's files, a review, a
//! Checks tab. Each is a [`Feed`] of the whole value, the latest per frame,
//! that survives a dropped connection as the other subscriptions do.

use std::fmt;

use ensemblr_protocol::{
    ChangeList, ChecksView, Request, Response, ReviewRequest, ReviewResponse, ReviewUpdate,
    ReviewView, Update,
};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::{Live, reopen};

/// What a [`Feed`] reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedEvent<T> {
    /// The value changed; this is all of it, as it is now.
    Changed(T),
    /// The connection dropped, or this client fell too far behind. The next
    /// call to [`Feed::next`] subscribes again.
    Disconnected,
    /// The subscription is back after a dropped connection, starting from
    /// the value as it is now.
    Resubscribed(T),
}

/// Follows one review value. Dropping it ends the subscription.
pub struct Feed<T> {
    client: Client,
    request: ReviewRequest,
    live: Option<Live>,
    start: T,
    opened: fn(ReviewResponse) -> Option<T>,
    changed: fn(ReviewUpdate) -> Option<T>,
}

/// A change list.
pub type ChangesFeed = Feed<ChangeList>;

/// A Workspace's files and folders moving: each value says only that one
/// appeared, went or was renamed.
pub type FilesFeed = Feed<()>;

/// A Workspace's comments and todos.
pub type ReviewFeed = Feed<Box<ReviewView>>;

/// A Workspace's Checks tab.
pub type ChecksFeed = Feed<Box<ChecksView>>;

impl<T> fmt::Debug for Feed<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("request", &self.request)
            .field("connected", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl<T: Clone> Feed<T> {
    /// Opens `request`'s subscription, with what `opened` takes from its
    /// answer and `changed` from each update.
    pub(crate) async fn open(
        client: &Client,
        request: ReviewRequest,
        opened: fn(ReviewResponse) -> Option<T>,
        changed: fn(ReviewUpdate) -> Option<T>,
    ) -> Result<Self, ClientError> {
        let (live, start) = open_live(client, request.clone(), opened).await?;
        Ok(Self {
            client: client.clone(),
            request,
            live: Some(live),
            start,
            opened,
            changed,
        })
    }

    /// The value when the subscription last started.
    #[must_use]
    pub const fn start(&self) -> &T {
        &self.start
    }

    /// The next change, reconnecting like
    /// [`crate::WorkspacesSubscription::next`]. Cancel safe.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] that waiting won't fix: the Workspace is gone, or
    /// the daemon now speaks another protocol version.
    pub async fn next(&mut self) -> Result<FeedEvent<T>, ClientError> {
        if let Some(live) = &mut self.live {
            while let Some(update) = live.recv().await {
                if let Update::Review(update) = update
                    && let Some(value) = (self.changed)(update)
                {
                    return Ok(FeedEvent::Changed(value));
                }
            }
            self.live = None;
            return Ok(FeedEvent::Disconnected);
        }
        let opened = self.opened;
        let (live, start) =
            reopen(|| open_live(&self.client, self.request.clone(), opened)).await?;
        self.live = Some(live);
        self.start = start.clone();
        Ok(FeedEvent::Resubscribed(start))
    }
}

/// Opens `request`'s subscription on the current connection.
async fn open_live<T>(
    client: &Client,
    request: ReviewRequest,
    opened: fn(ReviewResponse) -> Option<T>,
) -> Result<(Live, T), ClientError> {
    client
        .open_subscription(Request::Review(request), |response| match response {
            Response::Review(response) => opened(response),
            _ => None,
        })
        .await
}
