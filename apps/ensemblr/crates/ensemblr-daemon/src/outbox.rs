//! Where a connection's frames wait for its client, and the handle a
//! subscription pushes updates through.
//!
//! The server makes one [`Outbox`] per connection and drains its queue to
//! the socket. Responses wait for room. Updates never wait: the hub
//! coalesces them per subscriber and tries again when a send finds the
//! queue [`Delivery::Full`], so a slow client gets the latest state, never
//! a backlog, and is never disconnected for it (ADR 0108).
#![expect(dead_code, reason = "step 0: the server and the hub reach these")]

use std::fmt;

use ensemblr_protocol::{Outcome, RequestId, ServerFrame, Update};
use tokio::sync::mpsc;

/// Identifies a connection while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ConnectionId(pub(crate) u64);

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Frames on their way to one client. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct Outbox {
    connection: ConnectionId,
    frames: mpsc::Sender<ServerFrame>,
}

impl Outbox {
    /// The outbox of `connection`, whose frames go into `frames`.
    pub(crate) const fn new(connection: ConnectionId, frames: mpsc::Sender<ServerFrame>) -> Self {
        Self { connection, frames }
    }

    /// The connection it goes to.
    pub(crate) const fn connection(&self) -> ConnectionId {
        self.connection
    }

    /// Queues the answer to request `id`, waiting for room. A client that
    /// has gone gets nothing; nobody waits for it.
    pub(crate) async fn respond(&self, id: RequestId, outcome: Outcome) {
        let _gone = self
            .frames
            .send(ServerFrame::Response { id, outcome })
            .await;
    }
}

/// What became of an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    /// It is queued for the client.
    Sent,
    /// The client's queue is full; keep the latest state and try again.
    Full,
    /// The client has gone; forget the subscription.
    Closed,
}

/// One subscription: where its updates go.
#[derive(Debug, Clone)]
pub(crate) struct Subscriber {
    subscription: RequestId,
    outbox: Outbox,
}

impl Subscriber {
    /// The subscription that request `subscription` opened, on `outbox`'s
    /// connection.
    pub(crate) const fn new(subscription: RequestId, outbox: Outbox) -> Self {
        Self {
            subscription,
            outbox,
        }
    }

    /// Queues `update` without waiting.
    pub(crate) fn send(&self, update: Update) -> Delivery {
        let frame = ServerFrame::Update {
            subscription: self.subscription,
            update,
        };
        match self.outbox.frames.try_send(frame) {
            Ok(()) => Delivery::Sent,
            Err(mpsc::error::TrySendError::Full(_)) => Delivery::Full,
            Err(mpsc::error::TrySendError::Closed(_)) => Delivery::Closed,
        }
    }

    /// Whether its client has gone.
    pub(crate) fn is_closed(&self) -> bool {
        self.outbox.frames.is_closed()
    }

    /// The connection it goes to.
    pub(crate) const fn connection(&self) -> ConnectionId {
        self.outbox.connection
    }

    /// The id of the request that opened it.
    pub(crate) const fn subscription(&self) -> RequestId {
        self.subscription
    }

    /// Whether this is `subscription` on `connection`.
    pub(crate) fn is(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        self.outbox.connection == connection && self.subscription == subscription
    }
}
