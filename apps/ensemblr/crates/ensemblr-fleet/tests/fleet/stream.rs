//! What crosses an established connection, and what a bad message does.

use std::io::{self, ErrorKind};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use ensemblr_fleet::{FleetReader, FleetStream, FleetWriter, PLAINTEXT_MOST, accept, connect};
use tokio::io::{
    AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf, ReadHalf, WriteHalf,
    duplex,
};
use tokio::time::timeout;

use crate::common::{CHANNEL, pair, record, replayed, secret};

type Reader = FleetReader<ReadHalf<DuplexStream>>;
type Writer = FleetWriter<WriteHalf<DuplexStream>>;

/// `len` bytes from a xorshift, so a swapped or dropped piece shows.
fn pattern(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[3]
        })
        .collect()
}

async fn halves() -> ((Reader, Writer), (Reader, Writer)) {
    let pair = pair().await;
    (
        pair.caller_stream.into_split(),
        pair.responder_stream.into_split(),
    )
}

#[test]
fn the_stream_and_its_halves_move_between_tasks() {
    fn send<T: Send>() {}
    send::<FleetStream<DuplexStream>>();
    send::<Reader>();
    send::<Writer>();
}

#[tokio::test]
async fn twenty_mib_cross_in_each_direction_byte_for_byte() {
    const LEN: usize = 20 * 1024 * 1024;
    let ((mut caller_in, mut caller_out), (mut responder_in, mut responder_out)) = halves().await;
    let (up, down) = (pattern(LEN, 1), pattern(LEN, 2));

    let (up_sent, down_sent) = (up.clone(), down.clone());
    let sending_up = tokio::spawn(async move {
        caller_out.write_all(&up_sent).await.expect("write up");
        caller_out.shutdown().await.expect("shutdown up");
    });
    let sending_down = tokio::spawn(async move {
        responder_out
            .write_all(&down_sent)
            .await
            .expect("write down");
        responder_out.shutdown().await.expect("shutdown down");
    });
    let reading_up = tokio::spawn(async move {
        let mut got = Vec::with_capacity(LEN);
        responder_in.read_to_end(&mut got).await.expect("read up");
        got
    });
    let reading_down = tokio::spawn(async move {
        let mut got = Vec::with_capacity(LEN);
        caller_in.read_to_end(&mut got).await.expect("read down");
        got
    });
    sending_up.await.expect("task");
    sending_down.await.expect("task");
    assert!(
        reading_up.await.expect("task") == up,
        "the bytes sent up arrived changed"
    );
    assert!(
        reading_down.await.expect("task") == down,
        "the bytes sent down arrived changed"
    );
}

#[tokio::test]
async fn one_write_is_one_message_of_at_most_the_most_and_reads_come_back_in_pieces() {
    let ((_, mut caller_out), (mut responder_in, _)) = halves().await;
    let big = pattern(PLAINTEXT_MOST * 2 + 5, 3);
    // A full message is 65537 bytes on the wire and the pipe holds 65536: the
    // write is acknowledged with its last byte still held, and only a flush
    // (or the next write) polls the writer again to send it.
    let (taken, got) = tokio::join!(
        async {
            let taken = caller_out.write(&big).await;
            caller_out.flush().await.expect("flush");
            taken
        },
        async {
            let mut got = vec![0_u8; PLAINTEXT_MOST];
            responder_in.read_exact(&mut got).await.map(|_| got)
        }
    );
    assert_eq!(taken.expect("write"), PLAINTEXT_MOST);
    assert_eq!(got.expect("read"), big[..PLAINTEXT_MOST]);

    // A reader that asks for less than a message gets it in pieces.
    caller_out.write_all(b"hello world").await.expect("write");
    let mut text = Vec::new();
    while text.len() < 11 {
        let mut piece = [0_u8; 3];
        let n = responder_in.read(&mut piece).await.expect("read");
        assert!(n > 0 && n <= 3);
        text.extend_from_slice(&piece[..n]);
    }
    assert_eq!(text, b"hello world");
}

#[tokio::test]
async fn a_write_is_not_held_back_waiting_for_a_flush() {
    let ((_, mut caller_out), (mut responder_in, _)) = halves().await;
    caller_out.write_all(b"hi").await.expect("write");
    let mut got = [0_u8; 2];
    timeout(Duration::from_secs(5), responder_in.read_exact(&mut got))
        .await
        .expect("the bytes left without a flush")
        .expect("read");
    assert_eq!(&got, b"hi");
}

#[tokio::test]
async fn an_empty_write_sends_nothing() {
    let ((_, mut caller_out), (mut responder_in, _)) = halves().await;
    assert_eq!(caller_out.write(&[]).await.expect("write"), 0);
    caller_out.write_all(b"x").await.expect("write");
    let mut got = [0_u8; 1];
    responder_in.read_exact(&mut got).await.expect("read");
    assert_eq!(&got, b"x");
}

#[tokio::test]
async fn a_close_between_messages_is_the_end_of_the_stream() {
    let ((mut caller_in, caller_out), (responder_in, mut responder_out)) = halves().await;
    drop(responder_in);
    responder_out.write_all(b"last").await.expect("write");
    responder_out.shutdown().await.expect("shutdown");
    let mut got = Vec::new();
    caller_in.read_to_end(&mut got).await.expect("a clean end");
    assert_eq!(got, b"last");
    drop(caller_out);
}

/// A responder reading `bytes` that a replayer, which holds no key, sends it:
/// the read ends with an error, never with a byte, and stays ended.
async fn assert_refused(bytes: &[u8], close_after: bool, kind: ErrorKind) {
    let recorded = record().await;
    let (mut replayer, stream) = replayed(&recorded).await;
    let (mut reader, _writer) = stream.into_split();
    replayer.write_all(bytes).await.expect("write");
    if close_after {
        replayer.shutdown().await.expect("shutdown");
    }
    let mut got = [0_u8; 16];
    let error = reader
        .read(&mut got)
        .await
        .expect_err("an error, not bytes");
    assert_eq!(error.kind(), kind, "{error}");
    assert_eq!(got, [0_u8; 16], "no byte came out");
    let again = reader.read(&mut got).await;
    assert!(again.is_err(), "a failed stream stays failed");
}

#[tokio::test]
async fn a_length_of_zero_ends_the_stream_with_an_error() {
    assert_refused(&[0, 0], false, ErrorKind::InvalidData).await;
}

#[tokio::test]
async fn ciphertext_that_fails_its_tag_ends_the_stream_with_an_error() {
    let mut forged = 40_u16.to_be_bytes().to_vec();
    forged.extend_from_slice(&pattern(40, 4));
    assert_refused(&forged, false, ErrorKind::InvalidData).await;
}

#[tokio::test]
async fn a_message_shorter_than_its_tag_ends_the_stream_with_an_error() {
    assert_refused(&[0, 3, 1, 2, 3], false, ErrorKind::InvalidData).await;
}

#[tokio::test]
async fn a_close_inside_a_message_is_an_error_not_an_end() {
    let mut cut = 100_u16.to_be_bytes().to_vec();
    cut.extend_from_slice(&[1; 10]);
    assert_refused(&cut, true, ErrorKind::UnexpectedEof).await;
    assert_refused(&[0], true, ErrorKind::UnexpectedEof).await;
}

/// A stream whose writes return Pending, accepting nothing, until `open`.
struct Gated {
    inner: DuplexStream,
    open: Arc<AtomicBool>,
}

impl AsyncRead for Gated {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for Gated {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.open.load(Ordering::Relaxed) {
            Pin::new(&mut self.inner).poll_write(cx, data)
        } else {
            Poll::Pending
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[tokio::test]
async fn a_write_that_returned_pending_leaves_no_trace_when_another_buffer_follows() {
    let (a, b) = (secret(), secret());
    let (caller, responder) = (a.public(), b.public());
    let (left, right) = duplex(1 << 16);
    let open = Arc::new(AtomicBool::new(true));
    let gated = Gated {
        inner: left,
        open: Arc::clone(&open),
    };
    let accepting =
        tokio::spawn(async move { accept(right, &b, CHANNEL, |key| *key == caller).await });
    let stream = connect(gated, &a, &responder, CHANNEL)
        .await
        .expect("connect");
    let (_, responder_stream) = accepting.await.expect("task").expect("accept");
    let (_, mut writer) = stream.into_split();
    let (mut reader, _) = responder_stream.into_split();

    let mut cx = Context::from_waker(Waker::noop());
    open.store(false, Ordering::Relaxed);
    // The first write is sealed and acknowledged; its drain is held back.
    let first = Pin::new(&mut writer).poll_write(&mut cx, b"first");
    assert!(matches!(first, Poll::Ready(Ok(5))), "{first:?}");
    // The second finds the first still undrained: Pending, nothing accepted.
    let second = Pin::new(&mut writer).poll_write(&mut cx, b"never accepted");
    assert!(second.is_pending(), "{second:?}");

    // The caller gives up on it, opens the way and writes something else.
    open.store(true, Ordering::Relaxed);
    writer.write_all(b"third").await.expect("write");
    writer.flush().await.expect("flush");
    writer.shutdown().await.expect("shutdown");

    let mut got = Vec::new();
    reader.read_to_end(&mut got).await.expect("read");
    assert_eq!(got, b"firstthird");
}
