//! An established connection, as the byte stream ADR 0105's protocol runs on.
//!
//! Noise transport messages are at most 65535 bytes, so the adapter cuts what
//! the protocol writes into messages of at most [`PLAINTEXT_MOST`] bytes of
//! plaintext and joins them again on the way in. Each direction counts its
//! own nonces from 0 and closes rather than wraps.

use std::fmt;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, ready};

use ensemblr_core::fleet::MachineKey;
use snow::StatelessTransportState;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf, ReadHalf, WriteHalf, split};

use crate::PLAINTEXT_MOST;

/// The tag Noise's cipher adds to every transport message.
const TAG: usize = 16;

/// An established connection; its halves are what the daemon's `serve` and
/// the client's `Dial` take.
pub struct FleetStream<S> {
    inner: S,
    state: Arc<StatelessTransportState>,
    peer: MachineKey,
}

impl<S> FleetStream<S> {
    pub(crate) const fn new(
        inner: S,
        state: Arc<StatelessTransportState>,
        peer: MachineKey,
    ) -> Self {
        Self { inner, state, peer }
    }

    /// The other Machine's key, which its handshake proved.
    #[must_use]
    pub const fn peer(&self) -> MachineKey {
        self.peer
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> FleetStream<S> {
    /// The two directions, to read and write in separate tasks.
    #[must_use]
    pub fn into_split(self) -> (FleetReader<ReadHalf<S>>, FleetWriter<WriteHalf<S>>) {
        let (read, write) = split(self.inner);
        (
            FleetReader::new(read, Arc::clone(&self.state)),
            FleetWriter::new(write, self.state),
        )
    }
}

impl<S> fmt::Debug for FleetStream<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FleetStream")
            .field("peer", &self.peer)
            .finish_non_exhaustive()
    }
}

fn invalid(what: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

/// The read half: plaintext out of the messages that arrive.
pub struct FleetReader<R> {
    inner: R,
    state: Arc<StatelessTransportState>,
    nonce: u64,
    head: [u8; 2],
    head_filled: usize,
    /// The ciphertext's length once the header is in; 0 while it isn't.
    body_len: usize,
    body_filled: usize,
    wire: Vec<u8>,
    plain: Vec<u8>,
    plain_pos: usize,
    failed: bool,
}

impl<R> FleetReader<R> {
    fn new(inner: R, state: Arc<StatelessTransportState>) -> Self {
        Self {
            inner,
            state,
            nonce: 0,
            head: [0; 2],
            head_filled: 0,
            body_len: 0,
            body_filled: 0,
            wire: Vec::new(),
            plain: Vec::new(),
            plain_pos: 0,
            failed: false,
        }
    }

    fn fail(&mut self, what: &'static str) -> io::Error {
        self.failed = true;
        self.plain.clear();
        self.plain_pos = 0;
        invalid(what)
    }

    /// Decrypts the message that has just arrived into `plain`.
    fn open(&mut self) -> io::Result<()> {
        if self.nonce == u64::MAX {
            return Err(self.fail("the connection's nonces are used up"));
        }
        self.plain.resize(self.body_len, 0);
        let opened =
            self.state
                .read_message(self.nonce, &self.wire[..self.body_len], &mut self.plain);
        self.body_len = 0;
        self.body_filled = 0;
        match opened {
            Ok(0) => Err(self.fail("an empty Fleet message")),
            Ok(n) => {
                self.nonce += 1;
                self.plain.truncate(n);
                self.plain_pos = 0;
                Ok(())
            }
            Err(_) => Err(self.fail("a Fleet message failed its check")),
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for FleetReader<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            if this.failed {
                return Poll::Ready(Err(invalid("the Fleet stream failed before")));
            }
            if this.plain_pos < this.plain.len() {
                let take = (this.plain.len() - this.plain_pos).min(out.remaining());
                out.put_slice(&this.plain[this.plain_pos..this.plain_pos + take]);
                this.plain_pos += take;
                return Poll::Ready(Ok(()));
            }
            if out.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
            if this.body_len == 0 {
                let mut head = ReadBuf::new(&mut this.head[this.head_filled..]);
                ready!(Pin::new(&mut this.inner).poll_read(cx, &mut head))?;
                let got = head.filled().len();
                if got == 0 {
                    // The peer closed: cleanly between messages, not inside one.
                    return Poll::Ready(if this.head_filled == 0 {
                        Ok(())
                    } else {
                        Err(io::ErrorKind::UnexpectedEof.into())
                    });
                }
                this.head_filled += got;
                if this.head_filled == 2 {
                    this.head_filled = 0;
                    this.body_len = usize::from(u16::from_be_bytes(this.head));
                    if this.body_len == 0 {
                        return Poll::Ready(Err(this.fail("a Fleet message of length 0")));
                    }
                    this.wire.resize(this.body_len, 0);
                }
            } else {
                let mut body = ReadBuf::new(&mut this.wire[this.body_filled..this.body_len]);
                ready!(Pin::new(&mut this.inner).poll_read(cx, &mut body))?;
                let got = body.filled().len();
                if got == 0 {
                    return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into()));
                }
                this.body_filled += got;
                if this.body_filled == this.body_len {
                    this.open()?;
                }
            }
        }
    }
}

impl<R> fmt::Debug for FleetReader<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FleetReader")
            .field("nonce", &self.nonce)
            .finish_non_exhaustive()
    }
}

/// The write half: each write becomes one message, written whole.
pub struct FleetWriter<W> {
    inner: W,
    state: Arc<StatelessTransportState>,
    nonce: u64,
    /// The message being written: its length, then its ciphertext.
    out: Vec<u8>,
    out_pos: usize,
    /// The plaintext bytes `out` holds, owed to the caller of `poll_write`
    /// once it is out.
    owed: Option<usize>,
    failed: bool,
}

impl<W> FleetWriter<W> {
    fn new(inner: W, state: Arc<StatelessTransportState>) -> Self {
        Self {
            inner,
            state,
            nonce: 0,
            out: Vec::new(),
            out_pos: 0,
            owed: None,
            failed: false,
        }
    }

    /// Encrypts the front of `buf` into `out`, and says how much it took.
    fn seal(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.nonce == u64::MAX {
            return Err(invalid("the connection's nonces are used up"));
        }
        let take = buf.len().min(PLAINTEXT_MOST);
        self.out.clear();
        self.out.resize(2 + take + TAG, 0);
        let written = self
            .state
            .write_message(self.nonce, &buf[..take], &mut self.out[2..])
            .map_err(|_| invalid("a Fleet message could not be sealed"))?;
        let length = u16::try_from(written).map_err(|_| invalid("a Fleet message is too long"))?;
        self.out.truncate(2 + written);
        self.out[..2].copy_from_slice(&length.to_be_bytes());
        self.out_pos = 0;
        self.nonce += 1;
        Ok(take)
    }
}

impl<W: AsyncWrite + Unpin> FleetWriter<W> {
    /// Writes what `out` still holds.
    fn poll_drain(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        while self.out_pos < self.out.len() {
            match ready!(Pin::new(&mut self.inner).poll_write(cx, &self.out[self.out_pos..])) {
                Ok(0) => {
                    self.failed = true;
                    return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
                }
                Ok(n) => self.out_pos += n,
                Err(error) => {
                    self.failed = true;
                    return Poll::Ready(Err(error));
                }
            }
        }
        self.out.clear();
        self.out_pos = 0;
        Poll::Ready(Ok(()))
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for FleetWriter<W> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.failed {
            return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into()));
        }
        if this.owed.is_none() {
            if buf.is_empty() {
                return Poll::Ready(Ok(0));
            }
            this.owed = Some(this.seal(buf)?);
        }
        ready!(this.poll_drain(cx))?;
        Poll::Ready(Ok(this.owed.take().unwrap_or(0)))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.poll_drain(cx))?;
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        ready!(this.poll_drain(cx))?;
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

impl<W> fmt::Debug for FleetWriter<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FleetWriter")
            .field("nonce", &self.nonce)
            .finish_non_exhaustive()
    }
}
