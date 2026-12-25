//! Phase 10's subscriptions: a change list, a worktree's files, a review, a
//! Checks tab. Each is a [`Feed`] of the whole value, the latest per frame,
//! that survives a dropped connection as the other subscriptions do.

use std::fmt;

use ensemblr_protocol::{ChangeList, ChecksView, Request, Response, ReviewView, Update};

use crate::client::Client;
use crate::error::ClientError;
use crate::subscription::Live;
use ensemblr_socket::Step;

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

/// Follows one whole value. Dropping it ends the subscription.
pub struct Feed<T> {
    client: Client,
    request: Request,
    live: Live,
    start: T,
    opened: fn(Response) -> Option<T>,
    changed: fn(Update) -> Option<T>,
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
    /// Writes subscription identity and route presence to `f`, returning its format result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("connected", &self.live.connected())
            .finish_non_exhaustive()
    }
}

impl<T: Clone> Feed<T> {
    /// Opens `request` through `client`, taking its state from `opened` and
    /// later values from `changed`. Returns the feed or a client error.
    pub(crate) async fn open(
        client: &Client,
        request: Request,
        opened: fn(Response) -> Option<T>,
        changed: fn(Update) -> Option<T>,
    ) -> Result<Self, ClientError> {
        let (live, start) = client.open_subscription(request.clone(), opened).await?;
        Ok(Self {
            client: client.clone(),
            request,
            live,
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

    /// Returns the opening value of the current route.
    #[must_use]
    pub const fn current(&self) -> &T {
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
        let (client, request, opened) = (&self.client, &self.request, self.opened);
        loop {
            match self
                .live
                .follow(
                    &mut self.start,
                    || client.open_subscription(request.clone(), opened),
                    ClientError::is_transient,
                )
                .await?
            {
                Step::Update(update) => {
                    if let Some(value) = (self.changed)(update) {
                        return Ok(FeedEvent::Changed(value));
                    }
                }
                Step::Disconnected => return Ok(FeedEvent::Disconnected),
                Step::Resubscribed(state) => return Ok(FeedEvent::Resubscribed(state)),
            }
        }
    }
}
