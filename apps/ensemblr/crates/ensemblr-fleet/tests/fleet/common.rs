//! What the integration tests share: keys, a stream that counts and records,
//! a responder that a replayed first message got through to, and the
//! generator the generated lists and histories draw from.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::product::Channel;
use ensemblr_fleet::{FleetStream, MachineSecret, accept, connect};
use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf, duplex};

pub(crate) const CHANNEL: Channel = Channel::Release;

/// A xorshift, so what it generates is the same on every run.
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    /// The next number below `n`.
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// The next index below `len`.
    pub(crate) fn index(&mut self, len: usize) -> usize {
        usize::try_from(self.below(u64::try_from(len).unwrap_or(1))).unwrap_or(0)
    }
}

pub(crate) fn secret() -> MachineSecret {
    MachineSecret::generate().expect("a key")
}

/// A stream that counts the bytes read from it and records those written.
pub(crate) struct Tap<S> {
    inner: S,
    pub(crate) read: Arc<Mutex<usize>>,
    pub(crate) written: Arc<Mutex<Vec<u8>>>,
}

impl<S> Tap<S> {
    pub(crate) fn new(inner: S) -> Self {
        Self {
            inner,
            read: Arc::default(),
            written: Arc::default(),
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Tap<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(cx, buf);
        *self.read.lock().expect("lock") += buf.filled().len() - before;
        polled
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Tap<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let polled = Pin::new(&mut self.inner).poll_write(cx, data);
        if let Poll::Ready(Ok(n)) = &polled {
            self.written
                .lock()
                .expect("lock")
                .extend_from_slice(&data[..*n]);
        }
        polled
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// A completed handshake between two known keys.
pub(crate) struct Pair {
    pub(crate) caller: MachineKey,
    pub(crate) responder: MachineKey,
    pub(crate) caller_stream: FleetStream<DuplexStream>,
    pub(crate) responder_stream: FleetStream<DuplexStream>,
}

pub(crate) async fn pair() -> Pair {
    let (a, b) = (secret(), secret());
    let (caller, responder) = (a.public(), b.public());
    let (left, right) = duplex(1 << 16);
    let accepting =
        tokio::spawn(async move { accept(right, &b, CHANNEL, |key| *key == caller).await });
    let caller_stream = connect(left, &a, &responder, CHANNEL)
        .await
        .expect("connect");
    let (seen, responder_stream) = accepting.await.expect("task").expect("accept");
    assert_eq!(seen, caller);
    Pair {
        caller,
        responder,
        caller_stream,
        responder_stream,
    }
}

/// The first 114 bytes a caller sent: the preamble and IK's first message.
pub(crate) struct Recorded {
    pub(crate) bytes: Vec<u8>,
    pub(crate) responder: MachineSecret,
    pub(crate) caller: MachineKey,
}

pub(crate) async fn record() -> Recorded {
    let (a, b) = (secret(), secret());
    let (left, right) = duplex(1 << 16);
    let tap = Tap::new(left);
    let written = Arc::clone(&tap.written);
    let (caller, responder) = (a.public(), b.public());
    let accepting = tokio::spawn(async move {
        let done = accept(right, &b, CHANNEL, |_| true).await;
        (done, b)
    });
    connect(tap, &a, &responder, CHANNEL)
        .await
        .expect("connect");
    let (done, b) = accepting.await.expect("task");
    done.expect("accept");
    let bytes = written.lock().expect("lock").clone();
    assert_eq!(bytes.len(), 16 + 2 + 96, "the preamble and message 1");
    Recorded {
        bytes,
        responder: b,
        caller,
    }
}

/// A responder that a replay of `recorded` got through to: its stream, and the
/// replayer's raw end, which holds no key that could talk to it.
pub(crate) async fn replayed(recorded: &Recorded) -> (DuplexStream, FleetStream<DuplexStream>) {
    use tokio::io::AsyncWriteExt;
    let (mut replayer, right) = duplex(1 << 16);
    replayer.write_all(&recorded.bytes).await.expect("replay");
    let (seen, stream) = accept(right, &recorded.responder, CHANNEL, |_| true)
        .await
        .expect("a replayed first message is accepted: IK can't tell it apart");
    assert_eq!(seen, recorded.caller);
    (replayer, stream)
}
