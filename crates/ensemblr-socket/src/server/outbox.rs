//! Bounded answers and nonblocking updates for one daemon connection.
use super::{ConnectionId, Delivery, Overflow, ServerWire};
use std::{
    fmt, io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use tokio::sync::{Notify, mpsc};
/// Frames on their way to one client. Cheap to clone.
pub struct Outbox<P: ServerWire> {
    connection: ConnectionId,
    frames: mpsc::Sender<P::Frame>,
    backlog: Backlog,
    pub(super) overflow: Arc<Notify>,
    overflowed: Arc<AtomicBool>,
}

impl<P: ServerWire> Outbox<P> {
    /// The outbox of `connection`, whose frames go into `frames`.
    #[must_use]
    pub fn new(connection: ConnectionId, frames: mpsc::Sender<P::Frame>) -> Self {
        let limit = match P::OVERFLOW {
            Overflow::Coalesce { bytes } => bytes,
            Overflow::Disconnect => usize::MAX,
        };
        Self {
            connection,
            frames,
            overflow: Arc::new(Notify::new()),
            overflowed: Arc::new(AtomicBool::new(false)),
            backlog: Backlog {
                queued: Arc::new(AtomicUsize::new(0)),
                limit,
            },
        }
    }

    /// Returns the overflow result, waking the pump for disconnect policy.
    fn full(&self) -> Delivery {
        match P::OVERFLOW {
            Overflow::Coalesce { .. } => Delivery::Full,
            Overflow::Disconnect => {
                if !self.overflowed.swap(true, Ordering::AcqRel) {
                    self.overflow.notify_one();
                }
                Delivery::Closed
            }
        }
    }
    /// Refunds `bytes` after an update finishes its write.
    pub(super) fn refund(&self, bytes: usize) {
        self.backlog.written(bytes);
    }
    /// The connection it goes to.
    #[must_use]
    pub const fn connection(&self) -> ConnectionId {
        self.connection
    }

    /// Queues the answer to request `id`, waiting for room. A client that
    /// has gone gets nothing; nobody waits for it.
    pub async fn respond(&self, id: P::Id, outcome: P::Outcome) {
        let _gone = self.frames.send(P::answer(id, outcome)).await;
    }
}

/// One subscription: where its updates go.
pub struct Subscriber<P: ServerWire> {
    subscription: P::Id,
    outbox: Outbox<P>,
}

impl<P: ServerWire> Subscriber<P> {
    /// The subscription that request `subscription` opened, on `outbox`'s
    /// connection.
    #[must_use]
    pub const fn new(subscription: P::Id, outbox: Outbox<P>) -> Self {
        Self {
            subscription,
            outbox,
        }
    }

    /// Queues `update` without waiting. A queue that is full already says
    /// so before the update is encoded, so a client that stays behind costs
    /// its subscriptions' retries nothing.
    pub fn send(&self, update: P::Update) -> Delivery {
        let backlog = &self.outbox.backlog;
        if self.is_closed() {
            return Delivery::Closed;
        }
        if backlog.is_full() || self.outbox.frames.capacity() == 0 {
            return self.outbox.full();
        }
        let frame = P::update(self.subscription, update);
        let bytes = if matches!(P::OVERFLOW, Overflow::Coalesce { .. }) {
            encoded_len(&frame)
        } else {
            0
        };
        if matches!(P::OVERFLOW, Overflow::Coalesce { .. }) && !backlog.admit(bytes) {
            return self.outbox.full();
        }
        match self.outbox.frames.try_send(frame) {
            Ok(()) => Delivery::Sent,
            Err(error) => {
                backlog.written(bytes);
                match error {
                    mpsc::error::TrySendError::Full(_) => self.outbox.full(),
                    mpsc::error::TrySendError::Closed(_) => Delivery::Closed,
                }
            }
        }
    }

    /// Whether its client has gone.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.outbox.frames.is_closed()
            || (matches!(P::OVERFLOW, Overflow::Disconnect) && self.outbox.overflowed.load(Ordering::Acquire))
    }

    /// The connection it goes to.
    #[must_use]
    pub const fn connection(&self) -> ConnectionId {
        self.outbox.connection
    }

    /// Whether this is `subscription` on `connection`.
    #[must_use]
    pub fn is(&self, connection: ConnectionId, subscription: P::Id) -> bool {
        self.outbox.connection == connection && self.subscription == subscription
    }
}

/// The bytes of one connection's updates that wait to be written.
#[derive(Debug, Clone)]
struct Backlog {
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
    fn written(&self, bytes: usize) {
        if self.limit == usize::MAX {
            return;
        }
        let _counted = self
            .queued
            .try_update(Ordering::AcqRel, Ordering::Acquire, |queued| {
                Some(queued.saturating_sub(bytes))
            });
    }
}

/// The length of `frame` as the writer encodes it, counted without
/// keeping the bytes. An encoding error is handled by the writer; this counts
/// the prefix that serialized before that error.
fn encoded_len(frame: &impl serde::Serialize) -> usize {
    struct Count(usize);
    impl io::Write for Count {
        /// Counts `bytes` and returns their consumed length.
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        /// Completes the counting writer without I/O.
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    let _encoded = serde_json::to_writer(&mut count, frame);
    count.0
}

impl<P: ServerWire> Clone for Outbox<P> {
    /// Shares this connection's queue and accounting.
    fn clone(&self) -> Self {
        Self {
            connection: self.connection,
            frames: self.frames.clone(),
            backlog: self.backlog.clone(),
            overflow: self.overflow.clone(),
            overflowed: self.overflowed.clone(),
        }
    }
}
impl<P: ServerWire> Clone for Subscriber<P> {
    /// Shares this subscription's destination.
    fn clone(&self) -> Self {
        Self {
            subscription: self.subscription,
            outbox: self.outbox.clone(),
        }
    }
}
impl<P: ServerWire> fmt::Debug for Outbox<P> {
    /// Formats the connection in `f`, returning its formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Outbox").field(&self.connection).finish()
    }
}
impl<P: ServerWire> fmt::Debug for Subscriber<P> {
    /// Formats the connection in `f`, returning its formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Subscriber").field(&self.outbox).finish()
    }
}
