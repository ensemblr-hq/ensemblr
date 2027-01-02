//! Finding out that a silent daemon is gone.
//!
//! A Machine that falls asleep closes nothing, so its connection looks like
//! one on which nothing happens. The reader asks the daemon for a sign of
//! life once nothing has arrived for a while, and ends when none comes. It
//! asks too when its own Machine woke from a sleep, and then waits less.

use std::io;
use std::mem;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use ensemblr_host::awake::SLEEP;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep, sleep};

use super::{Protocol, lock};

/// How often a watched connection is woken to look for a wake, and so how late
/// it notices one on which nothing arrives.
const TICK: Duration = Duration::from_secs(1);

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
    /// How long the daemon has to send something once this Machine woke from
    /// a sleep, counted as [`Self::patience`] is. It is also how long a woken
    /// connection stays quiet before it is asked again, until the daemon
    /// answered twice. A question behind a big upload keeps
    /// [`Self::patience`].
    pub woken: Duration,
    /// The clock a wake is read from: `ensemblr_host::awake::slept`.
    pub slept: fn() -> Duration,
}

/// How much written since the daemon was last heard counts as an upload that
/// may still sit in the buffers on the way, with the question behind it. A key
/// press, a message or a question is far smaller.
const BUFFERED: usize = 32 * 1024;

/// How many questions asked after a wake have to be answered before the daemon
/// gets the usual waits again: what arrives first may have waited in a relay
/// since before the sleep.
const ANSWERS_AFTER_A_WAKE: u8 = 2;

/// The question on its way out, as the writer tells the reader: a big request
/// on a slow link holds the question up behind it, which says nothing about
/// the daemon.
#[derive(Debug, Default)]
pub(super) struct Question {
    /// The last question queued.
    leaving: Mutex<Option<Leaving>>,
    /// The bytes written since the daemon was last heard.
    unheard: AtomicUsize,
}

/// A question that was queued.
#[derive(Debug)]
struct Leaving {
    /// Its request's id.
    id: u64,
    /// When something last moved ahead of it, or it went out.
    moved: Instant,
    /// `None` until all of it went out, then whether more than [`BUFFERED`]
    /// had been written since the daemon was last heard: what is written
    /// later is behind the question, not ahead of it.
    behind_upload: Option<bool>,
}

impl Question {
    /// The request under `id` asks, and is about to be queued.
    pub(super) fn ask(&self, id: u64) {
        *lock(&self.leaving) = Some(Leaving {
            id,
            moved: Instant::now(),
            behind_upload: None,
        });
    }

    /// All of the request under `id` went out.
    pub(super) fn sent(&self, id: u64) {
        if let Some(leaving) = lock(&self.leaving)
            .as_mut()
            .filter(|leaving| leaving.id == id)
        {
            leaving.behind_upload = Some(self.unheard.load(Ordering::Relaxed) > BUFFERED);
        }
    }

    /// `bytes` went out. Those after the question don't move it on: a daemon
    /// that is gone still takes what fits in the buffers on the way.
    fn moved(&self, bytes: usize) {
        self.unheard.fetch_add(bytes, Ordering::Relaxed);
        if let Some(leaving) = lock(&self.leaving)
            .as_mut()
            .filter(|leaving| leaving.behind_upload.is_none())
        {
            leaving.moved = Instant::now();
        }
    }

    /// The daemon answered for what was written before.
    fn heard(&self) {
        self.unheard.store(0, Ordering::Relaxed);
    }

    /// Whether the question went out behind so much that it may still wait in
    /// the buffers on the way. A question the writer can't get out doesn't
    /// count: nothing is taking what is ahead of it.
    fn is_buffered(&self) -> bool {
        lock(&self.leaving)
            .as_ref()
            .is_some_and(|leaving| leaving.behind_upload == Some(true))
    }

    /// When the wait for the answer started; `None` before the first question.
    fn waiting_since(&self) -> Option<Instant> {
        lock(&self.leaving).as_ref().map(|leaving| leaving.moved)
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
        if let Poll::Ready(Ok(bytes @ 1..)) = written {
            this.question.moved(bytes);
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
    /// How many answers the daemon still owes since this Machine woke, until
    /// which it gets the waits of a wake.
    doubt: u8,
    /// Ends the quiet, or the patience once asked.
    limit: Pin<Box<Sleep>>,
    /// Wakes the reader to look at [`Pulse::slept`].
    tick: Pin<Box<Sleep>>,
    /// What [`Pulse::slept`] last said.
    slept: Duration,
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
            doubt: 0,
            limit: Box::pin(sleep(pulse.quiet)),
            tick: Box::pin(sleep(TICK)),
            slept: (pulse.slept)(),
            pulse,
        }
    }

    /// Asks the daemon for a sign of life.
    fn ask(&mut self) {
        self.asked = true;
        (self.send)((self.pulse.ask)());
    }

    /// How long the daemon has for the question that is out: a wake's
    /// patience while it is in doubt, unless the question may wait behind an
    /// upload in the buffers.
    fn patience(&self) -> Duration {
        if self.doubt == 0 || self.question.is_buffered() {
            self.pulse.patience
        } else {
            self.pulse.woken
        }
    }

    /// Something arrived. It ends the wait for an answer, and counts as one of
    /// the answers a woken daemon owes if a question was out. Bytes read while
    /// a wake is still to be noticed were sent before the sleep, so they don't
    /// say that what was written has arrived. Returns how long the connection
    /// may now stay quiet.
    fn heard(&mut self) -> Duration {
        if mem::take(&mut self.asked) {
            self.doubt = self.doubt.saturating_sub(1);
        }
        if self.doubt > 0 {
            return self.pulse.woken;
        }
        if (self.pulse.slept)().saturating_sub(self.slept) < SLEEP {
            self.question.heard();
        }
        self.pulse.quiet
    }
}

impl<P, R, S> AsyncRead for Watched<P, R, S>
where
    P: Protocol,
    R: AsyncRead + Unpin,
    S: Fn(P::Request) + Unpin,
{
    /// Reads into `buf`, waking `cx` for what arrives, for the limits and for
    /// the next look at the clock.
    ///
    /// # Remarks
    ///
    /// The clock is read only once the reader has nothing more, so what
    /// arrived before a sleep and is read after the wake doesn't answer the
    /// question the wake raises. The question is asked even when one is out
    /// already: a connection that didn't survive the sleep took that one with
    /// it.
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Poll::Ready(read) = Pin::new(&mut this.reader).poll_read(cx, buf) {
            let quiet = this.heard();
            this.limit.as_mut().reset(Instant::now() + quiet);
            return Poll::Ready(read);
        }
        while this.tick.as_mut().poll(cx).is_ready() {
            this.tick.as_mut().reset(Instant::now() + TICK);
        }
        let slept = (this.pulse.slept)();
        if slept.saturating_sub(mem::replace(&mut this.slept, slept)) >= SLEEP {
            this.doubt = ANSWERS_AFTER_A_WAKE;
            this.ask();
            let limit = Instant::now() + this.patience();
            this.limit.as_mut().reset(limit);
        }
        while this.limit.as_mut().poll(cx).is_ready() {
            let now = Instant::now();
            if !this.asked {
                this.ask();
            }
            let since = this.question.waiting_since().unwrap_or(now);
            let limit = since + this.patience();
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
