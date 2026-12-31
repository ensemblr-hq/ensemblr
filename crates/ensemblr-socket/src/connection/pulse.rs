//! Finding out that a silent daemon is gone.
//!
//! A Machine that falls asleep closes nothing, so its connection looks like
//! one on which nothing happens. The reader asks the daemon for a sign of
//! life once nothing has arrived for a while, and ends when none comes.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, ReadBuf};
use tokio::time::{Instant, Sleep, sleep};

use super::Protocol;

/// When a quiet connection is asked for a sign of life, and how.
#[derive(Debug)]
pub struct Pulse<P: Protocol> {
    /// How long nothing arrives before the daemon is asked.
    pub quiet: Duration,
    /// How long the daemon then has to send something, whatever it is.
    pub patience: Duration,
    /// The request that asks. Its answer goes to nobody.
    pub ask: fn() -> P::Request,
}

/// A reader that fails with [`io::ErrorKind::TimedOut`] once its daemon has
/// been silent for the whole of a [`Pulse`]. It counts bytes, not frames: a
/// big frame on a slow link holds back the answer behind it.
pub(super) struct Watched<P: Protocol, R, S> {
    reader: R,
    pulse: Pulse<P>,
    /// Queues the request that asks.
    send: S,
    /// Whether the daemon was asked since something last arrived.
    asked: bool,
    /// Ends the quiet, or the patience once asked.
    limit: Pin<Box<Sleep>>,
}

impl<P: Protocol, R, S: Fn(P::Request)> Watched<P, R, S> {
    /// Watches `reader` as `pulse` says, asking through `send`. Needs a tokio
    /// runtime.
    pub(super) fn new(reader: R, pulse: Pulse<P>, send: S) -> Self {
        Self {
            reader,
            send,
            asked: false,
            limit: Box::pin(sleep(pulse.quiet)),
            pulse,
        }
    }
}

impl<P, R, S> AsyncRead for Watched<P, R, S>
where
    P: Protocol,
    R: AsyncRead + Unpin,
    S: Fn(P::Request) + Unpin,
{
    /// Reads into `buf`, waking `cx` for what arrives and for the limits.
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Poll::Ready(read) = Pin::new(&mut this.reader).poll_read(cx, buf) {
            this.asked = false;
            this.limit.as_mut().reset(Instant::now() + this.pulse.quiet);
            return Poll::Ready(read);
        }
        while this.limit.as_mut().poll(cx).is_ready() {
            if this.asked {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the daemon went silent",
                )));
            }
            this.asked = true;
            (this.send)((this.pulse.ask)());
            this.limit
                .as_mut()
                .reset(Instant::now() + this.pulse.patience);
        }
        Poll::Pending
    }
}
