//! Where a connection's frames wait for its client, and the handle a
//! subscription pushes updates through.
//!
//! The server makes one [`Outbox`] per connection and drains its queue to
//! the socket. Responses wait for room. Updates never wait: the hub
//! coalesces them per subscriber and tries again when a send finds the
//! queue [`Delivery::Full`], so a slow client gets the latest state, never
//! a backlog, and is never disconnected for it (ADR 0108). The queue is
//! bounded in frames and its updates in bytes too, so a client that stops
//! reading can't pile up terminal frames of up to 2 MiB each (phase 9).

use std::fmt;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ensemblr_protocol::{Outcome, RequestId, ServerFrame, Update};
use tokio::sync::mpsc;

/// How many bytes of updates may wait for one client, encoded. Past it an
/// update finds the queue [`Delivery::Full`], unless nothing waits.
const UPDATE_BYTES: usize = 8 << 20;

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
    backlog: Backlog,
}

impl Outbox {
    /// The outbox of `connection`, whose frames go into `frames`.
    pub(crate) fn new(connection: ConnectionId, frames: mpsc::Sender<ServerFrame>) -> Self {
        Self::bounded(connection, frames, UPDATE_BYTES)
    }

    /// The same, holding at most `limit` bytes of updates.
    fn bounded(connection: ConnectionId, frames: mpsc::Sender<ServerFrame>, limit: usize) -> Self {
        Self {
            connection,
            frames,
            backlog: Backlog {
                queued: Arc::new(AtomicUsize::new(0)),
                limit,
            },
        }
    }

    /// The bytes of updates queued and not yet written, which the writer
    /// gives back as it writes them.
    pub(crate) fn backlog(&self) -> Backlog {
        self.backlog.clone()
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

/// Plans one `run` `delay` from now, unless one is planned already (`planned`)
/// or no follower waits for one (`waiting`). Needs a tokio runtime; without
/// one it plans nothing.
pub(crate) fn plan_once(
    shared: std::sync::Weak<crate::shared::Shared>,
    delay: std::time::Duration,
    (planned, waiting): (&mut bool, bool),
    run: fn(&Arc<crate::shared::Shared>),
) {
    if *planned || !waiting {
        return;
    }
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    *planned = true;
    runtime.spawn(async move {
        tokio::time::sleep(delay).await;
        if let Some(shared) = shared.upgrade() {
            run(&shared);
        }
    });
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

    /// Queues `update` without waiting. A queue that is full already says
    /// so before the update is encoded, so a client that stays behind costs
    /// its subscriptions' retries nothing.
    pub(crate) fn send(&self, update: Update) -> Delivery {
        let backlog = &self.outbox.backlog;
        if self.outbox.frames.is_closed() {
            return Delivery::Closed;
        }
        if backlog.is_full() || self.outbox.frames.capacity() == 0 {
            return Delivery::Full;
        }
        let frame = ServerFrame::Update {
            subscription: self.subscription,
            update,
        };
        let bytes = encoded_len(&frame);
        if !backlog.admit(bytes) {
            return Delivery::Full;
        }
        match self.outbox.frames.try_send(frame) {
            Ok(()) => Delivery::Sent,
            Err(error) => {
                backlog.written(bytes);
                match error {
                    mpsc::error::TrySendError::Full(_) => Delivery::Full,
                    mpsc::error::TrySendError::Closed(_) => Delivery::Closed,
                }
            }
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

    /// Whether this is `subscription` on `connection`.
    pub(crate) fn is(&self, connection: ConnectionId, subscription: RequestId) -> bool {
        self.outbox.connection == connection && self.subscription == subscription
    }
}

/// The bytes of one connection's updates that wait to be written.
#[derive(Debug, Clone)]
pub(crate) struct Backlog {
    queued: Arc<AtomicUsize>,
    limit: usize,
}

impl Backlog {
    /// Counts `bytes` in, unless that takes the backlog past its limit. An
    /// update always fits an empty one, so none is too big to ever go.
    fn admit(&self, bytes: usize) -> bool {
        self.queued
            .try_update(Ordering::AcqRel, Ordering::Acquire, |queued| {
                (queued == 0 || queued.saturating_add(bytes) <= self.limit)
                    .then(|| queued.saturating_add(bytes))
            })
            .is_ok()
    }

    /// Whether no update of any size fits now.
    fn is_full(&self) -> bool {
        let queued = self.queued.load(Ordering::Acquire);
        queued > 0 && queued >= self.limit
    }

    /// Gives back an update of `bytes` that was written or never queued.
    pub(crate) fn written(&self, bytes: usize) {
        let _counted = self
            .queued
            .try_update(Ordering::AcqRel, Ordering::Acquire, |queued| {
                Some(queued.saturating_sub(bytes))
            });
    }
}

/// The length of `frame` as the writer encodes it, counted without
/// keeping the bytes.
pub(crate) fn encoded_len(frame: &ServerFrame) -> usize {
    struct Count(usize);
    impl io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    // A frame that can't be encoded closes its connection at the writer;
    // here it counts as what it wrote so far.
    let _encoded = serde_json::to_writer(&mut count, frame);
    count.0
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::{RequestId, ServerFrame, Update};
    use tokio::sync::mpsc;

    use super::{ConnectionId, Delivery, Outbox, Subscriber, encoded_len};

    fn harnesses() -> Update {
        Update::HarnessesChanged {
            harnesses: Vec::new(),
        }
    }

    #[test]
    fn a_client_that_stops_reading_holds_at_most_the_byte_limit_of_updates() {
        let (frames, mut received) = mpsc::channel(4096);
        let outbox = Outbox::bounded(ConnectionId(1), frames, 1000);
        let subscriber = Subscriber::new(RequestId(7), outbox.clone());
        let mut sent = 0;
        while subscriber.send(harnesses()) == Delivery::Sent {
            sent += 1;
        }
        let one = encoded_len(&ServerFrame::Update {
            subscription: RequestId(7),
            update: harnesses(),
        });
        assert_eq!(sent, 1000 / one, "the frame bound, 4096, was never reached");

        // The writer gives a frame's bytes back, and the next update fits.
        let Some(frame) = received.try_recv().ok() else {
            panic!("nothing was queued");
        };
        outbox.backlog().written(encoded_len(&frame));
        assert_eq!(subscriber.send(harnesses()), Delivery::Sent);
        assert_eq!(subscriber.send(harnesses()), Delivery::Full);
    }

    #[test]
    fn an_update_larger_than_the_limit_still_goes_when_nothing_waits() {
        let (frames, mut received) = mpsc::channel(4096);
        let outbox = Outbox::bounded(ConnectionId(1), frames, 1);
        let subscriber = Subscriber::new(RequestId(7), outbox.clone());
        assert_eq!(subscriber.send(harnesses()), Delivery::Sent);
        assert_eq!(subscriber.send(harnesses()), Delivery::Full);
        let Some(frame) = received.try_recv().ok() else {
            panic!("nothing was queued");
        };
        outbox.backlog().written(encoded_len(&frame));
        assert_eq!(subscriber.send(harnesses()), Delivery::Sent);
    }
}
