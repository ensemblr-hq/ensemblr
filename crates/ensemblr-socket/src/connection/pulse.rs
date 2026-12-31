//! Finding out that a silent daemon is gone.
//!
//! A Machine that falls asleep closes nothing, so its connection looks like
//! one on which nothing happens. The reader asks the daemon for a sign of
//! life once nothing has arrived for a while, and ends when none comes.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep, sleep};

use super::{Protocol, lock};

/// When a quiet connection is asked for a sign of life, and how.
#[derive(Debug)]
pub struct Pulse<P: Protocol> {
    /// How long nothing arrives before the daemon is asked.
    pub quiet: Duration,
    /// How long the daemon then has to send something, whatever it is. What
    /// was queued before the question has to go out first, so this counts
    /// from the last byte written up to the end of the question. Written
    /// means taken by the stream, whose buffers may still hold it.
    pub patience: Duration,
    /// The request that asks. Its answer goes to nobody.
    pub ask: fn() -> P::Request,
}

/// The question on its way out, as the writer tells the reader: a big request
/// on a slow link holds the question up behind it, which says nothing about
/// the daemon.
#[derive(Debug, Default)]
pub(super) struct Question(Mutex<Option<Leaving>>);

/// A question that was queued.
#[derive(Debug)]
struct Leaving {
    /// Its request's id.
    id: u64,
    /// When something last moved ahead of it, or it went out.
    moved: Instant,
    /// Whether all of it went out.
    sent: bool,
}

impl Question {
    /// The request under `id` asks, and is about to be queued.
    pub(super) fn ask(&self, id: u64) {
        *lock(&self.0) = Some(Leaving {
            id,
            moved: Instant::now(),
            sent: false,
        });
    }

    /// All of the request under `id` went out.
    pub(super) fn sent(&self, id: u64) {
        if let Some(leaving) = lock(&self.0).as_mut().filter(|leaving| leaving.id == id) {
            leaving.sent = true;
        }
    }

    /// Some bytes went out. Those after the question don't count: a daemon
    /// that is gone still takes what fits in the buffers on the way.
    fn moved(&self) {
        if let Some(leaving) = lock(&self.0).as_mut().filter(|leaving| !leaving.sent) {
            leaving.moved = Instant::now();
        }
    }

    /// When the wait for the answer started; `None` before the first question.
    fn waiting_since(&self) -> Option<Instant> {
        lock(&self.0).as_ref().map(|leaving| leaving.moved)
    }
}

/// A writer that tells a [`Question`] what goes out.
pub(super) struct Paced<W> {
    /// Where the bytes go.
    pub(super) writer: W,
    /// The question they may be ahead of.
    pub(super) question: Arc<Question>,
}

impl<W: AsyncWrite + Unpin> AsyncWrite for Paced<W> {
    /// Writes from `buf`, waking `cx` when there is room, and tells the
    /// question.
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let written = Pin::new(&mut this.writer).poll_write(cx, buf);
        if let Poll::Ready(Ok(1..)) = written {
            this.question.moved();
        }
        written
    }

    /// Flushes the writer, waking `cx` when it can go on.
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().writer).poll_flush(cx)
    }

    /// Shuts the writer down, waking `cx` when it can go on.
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().writer).poll_shutdown(cx)
    }
}

/// A reader that fails with [`io::ErrorKind::TimedOut`] once its daemon has
/// been silent for the whole of a [`Pulse`]. It counts bytes, not frames: a
/// big frame on a slow link holds back the answer behind it.
pub(super) struct Watched<P: Protocol, R, S> {
    reader: R,
    pulse: Pulse<P>,
    /// Queues the request that asks.
    send: S,
    /// What [`Paced`] says of that request.
    question: Arc<Question>,
    /// Whether the daemon was asked since something last arrived.
    asked: bool,
    /// Ends the quiet, or the patience once asked.
    limit: Pin<Box<Sleep>>,
}

impl<P: Protocol, R, S: Fn(P::Request)> Watched<P, R, S> {
    /// Watches `reader` as `pulse` says, asking through `send`, which
    /// announces each request to `question`. Needs a tokio runtime.
    pub(super) fn new(reader: R, pulse: Pulse<P>, question: Arc<Question>, send: S) -> Self {
        Self {
            reader,
            send,
            question,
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
            let now = Instant::now();
            if !this.asked {
                this.asked = true;
                (this.send)((this.pulse.ask)());
            }
            let since = this.question.waiting_since().unwrap_or(now);
            let limit = since + this.pulse.patience;
            if limit <= now {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the daemon went silent",
                )));
            }
            this.limit.as_mut().reset(limit);
        }
        Poll::Pending
    }
}
