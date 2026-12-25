use super::*;
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::sync::mpsc;

#[derive(Debug, Serialize, Deserialize)]
enum Message {
    Answer(u64, String),
    Update(u64, String),
    Ended(u64),
    Progress(String),
}
struct Wire<const DISCONNECT: bool = false>;
impl<const DISCONNECT: bool> ServerWire for Wire<DISCONNECT> {
    type Id = u64;
    type Frame = Message;
    type Outcome = String;
    type Update = String;
    const OVERFLOW: Overflow = if DISCONNECT {
        Overflow::Disconnect
    } else {
        Overflow::Coalesce { bytes: 1024 }
    };
    /// Answers `id` with `value`.
    fn answer(id: u64, value: String) -> Message {
        Message::Answer(id, value)
    }
    /// Updates `id` with `value`.
    fn update(id: u64, value: String) -> Message {
        if value.starts_with("progress:") {
            Message::Progress(value)
        } else {
            Message::Update(id, value)
        }
    }
    /// Finds the route of `frame`.
    fn kind(frame: &Message) -> Kind<u64> {
        match frame {
            Message::Answer(id, _) | Message::Ended(id) => Kind::Answer(*id),
            Message::Update(id, _) => Kind::Update(*id),
            Message::Progress(_) => Kind::Progress,
        }
    }
    /// Fails `id` alone.
    fn failed(id: u64) -> Message {
        Message::Answer(id, "too large".into())
    }
    /// Ends subscription `id` alone.
    fn ended(id: u64) -> Message {
        Message::Ended(id)
    }
}
struct Dispatch(Outbox<Wire>);
impl Requests for Dispatch {
    type Frame = u64;
    /// Answers `frame` through a task in `jobs`.
    fn start(&mut self, frame: u64, jobs: &mut JoinSet<()>) -> impl Future<Output = bool> + Send {
        let outbox = self.0.clone();
        jobs.spawn(async move {
            outbox.respond(frame, "ok".into()).await;
        });
        std::future::ready(true)
    }
    /// Finishes `jobs` for a clean `reason`, asking to drain their replies.
    async fn finish(self, mut jobs: JoinSet<()>, reason: End) -> bool {
        if reason == End::WriterGone {
            jobs.abort_all();
        }
        while jobs.join_next().await.is_some() {}
        true
    }
}

/// A too-large update explicitly retires its route while independent replies still arrive.
#[tokio::test]
async fn only_the_oversized_route_ends() {
    let (writer, mut reader) = duplex(1024);
    let (tx, rx) = mpsc::channel(4);
    let outbox = Outbox::<Wire>::new(ConnectionId(1), tx);
    let (_closing, closed) = oneshot::channel();
    let (reported, mut reports) = mpsc::unbounded_channel();
    let task = tokio::spawn(write_loop::<Wire>(
        writer,
        rx,
        closed,
        outbox.clone(),
        move |event| {
            reported.send(event).unwrap();
        },
    ));
    assert_eq!(
        Subscriber::new(1, outbox.clone()).send("x".repeat(frame::MAX_FRAME as usize)),
        Delivery::Sent
    );
    outbox.respond(2, "small".into()).await;
    let first: Message = frame::read_message(&mut reader).await.unwrap().unwrap();
    assert!(matches!(first, Message::Ended(1)));
    assert!(matches!(reports.recv().await, Some(Written::TooLarge(1))));
    let next: Message = frame::read_message(&mut reader).await.unwrap().unwrap();
    assert!(matches!(next, Message::Answer(2, text) if text == "small"));
    outbox
        .respond(3, "x".repeat(frame::MAX_FRAME as usize))
        .await;
    let failed: Message = frame::read_message(&mut reader).await.unwrap().unwrap();
    assert!(matches!(failed, Message::Answer(3, text) if text == "too large"));
    assert!(matches!(reports.recv().await, Some(Written::TooLarge(3))));
    outbox.respond(4, "still connected".into()).await;
    let next: Message = frame::read_message(&mut reader).await.unwrap().unwrap();
    assert!(matches!(next, Message::Answer(4, text) if text == "still connected"));
    task.abort();
}

/// A partial header survives completions of previous jobs.
#[tokio::test]
async fn partial_frames_survive_pressure() {
    let (read, mut input) = duplex(1024);
    let (write, mut output) = duplex(1024);
    let (_stop, stopping) = watch::channel(false);
    let task = tokio::spawn(serve::<Wire, _>(
        read,
        write,
        ConnectionId(1),
        stopping,
        Dispatch,
        |_| {},
    ));
    for id in 0..256_u64 {
        frame::write_message(&mut input, &id).await.unwrap();
    }
    input.write_all(&[0, 0]).await.unwrap();
    for _ in 0..256 {
        let _: Message = frame::read_message(&mut output).await.unwrap().unwrap();
    }
    input.write_all(&[0, 3, b'2', b'5', b'6']).await.unwrap();
    let next: Message = frame::read_message(&mut output).await.unwrap().unwrap();
    assert!(matches!(next, Message::Answer(256, _)));
    drop(input);
    task.await.unwrap();
}

/// A stopped peer cannot hold the requested drain beyond one second.
#[tokio::test(start_paused = true)]
async fn drain_bounds_a_blocked_write() {
    let (read, mut input) = duplex(32);
    let (write, mut output) = duplex(1);
    let (stop, stopping) = watch::channel(false);
    let task = tokio::spawn(serve::<Wire, _>(
        read,
        write,
        ConnectionId(1),
        stopping,
        Dispatch,
        |_| {},
    ));
    frame::write_message(&mut input, &1_u64).await.unwrap();
    let _byte = output.read_u8().await.unwrap();
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
}

/// The hello deadline includes a blocked welcome and releases its registration guard.
#[tokio::test(start_paused = true)]
async fn hello_is_bounded() {
    let (mut input, mut hello) = duplex(32);
    frame::write_message(&mut input, &1_u32).await.unwrap();
    let (mut writer, _reader) = duplex(1);
    let guard = std::sync::Arc::new(());
    let registered = guard.clone();
    let result = greet(
        &mut hello,
        &mut writer,
        Duration::from_secs(5),
        1,
        |number: &u32| *number,
        |_| ("welcome", registered),
        |_| "refused",
    )
    .await;
    assert!(matches!(result, Err(GreetError::Timeout)));
    assert_eq!(std::sync::Arc::strong_count(&guard), 1);
}

/// The byte reservation includes an active write and is returned after it completes.
#[tokio::test]
async fn reservations_are_refunded() {
    let (writer, mut reader) = duplex(1);
    let (tx, rx) = mpsc::channel(4096);
    let outbox = Outbox::<Wire>::new(ConnectionId(1), tx);
    let subscriber = Subscriber::new(1, outbox.clone());
    let (_closing, closed) = oneshot::channel();
    let (sent, mut reports) = mpsc::unbounded_channel();
    assert_eq!(subscriber.send("x".repeat(2048)), Delivery::Sent);
    assert_eq!(subscriber.send("small".into()), Delivery::Full);
    let task = tokio::spawn(write_loop::<Wire>(
        writer,
        rx,
        closed,
        outbox,
        move |event| {
            sent.send(event).unwrap();
        },
    ));
    let _header = reader.read_u8().await.unwrap();
    assert_eq!(subscriber.send("small".into()), Delivery::Full);
    let mut rest = [0; 3];
    reader.read_exact(&mut rest).await.unwrap();
    let length = u32::from_be_bytes([0, rest[0], rest[1], rest[2]]) as usize;
    let mut body = vec![0; length];
    reader.read_exact(&mut body).await.unwrap();
    assert!(matches!(
        reports.recv().await,
        Some(Written::UpdateBytes(_))
    ));
    assert_eq!(subscriber.send("small".into()), Delivery::Sent);
    task.abort();
}

/// A failed writer interrupts a start blocked behind the outgoing queue.
#[tokio::test]
async fn writer_failure_interrupts_dispatch() {
    struct Blocked(Outbox<Wire>);
    impl Requests for Blocked {
        type Frame = u64;
        /// Fills the queue with replies for `frame`; no independent jobs are needed.
        async fn start(&mut self, frame: u64, _jobs: &mut JoinSet<()>) -> bool {
            for _ in 0..8192 {
                self.0.respond(frame, "reply".into()).await;
            }
            true
        }
        /// Cancels pending `jobs` after `reason` and declines a drain.
        fn finish(self, mut jobs: JoinSet<()>, _reason: End) -> impl Future<Output = bool> {
            jobs.abort_all();
            std::future::ready(false)
        }
    }
    let (read, mut input) = duplex(32);
    let (write, output) = duplex(1);
    let (_stop, stopping) = watch::channel(false);
    let task = tokio::spawn(serve::<Wire, _>(
        read,
        write,
        ConnectionId(1),
        stopping,
        Blocked,
        |_| {},
    ));
    frame::write_message(&mut input, &1_u64).await.unwrap();
    drop(output);
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
}

/// The reader stops at 256 independent jobs and resumes only when a job finishes.
#[tokio::test(start_paused = true)]
async fn requests_stop_at_the_limit() {
    struct Gated {
        started: mpsc::UnboundedSender<u64>,
        permits: std::sync::Arc<tokio::sync::Semaphore>,
    }
    impl Requests for Gated {
        type Frame = u64;
        /// Records `frame` before making a job in `jobs` wait for one permit.
        fn start(
            &mut self,
            frame: u64,
            jobs: &mut JoinSet<()>,
        ) -> impl Future<Output = bool> + Send {
            self.started.send(frame).unwrap();
            let permits = self.permits.clone();
            jobs.spawn(async move {
                permits.acquire().await.unwrap().forget();
            });
            std::future::ready(true)
        }
        /// Aborts `jobs` for `reason` and declines a drain.
        fn finish(self, mut jobs: JoinSet<()>, _reason: End) -> impl Future<Output = bool> + Send {
            jobs.abort_all();
            std::future::ready(false)
        }
    }
    let (read, mut input) = duplex(4096);
    let (write, _output) = duplex(1);
    let (stop, stopping) = watch::channel(false);
    let permits = std::sync::Arc::new(tokio::sync::Semaphore::new(0));
    let (started, mut starts) = mpsc::unbounded_channel();
    let gate = permits.clone();
    let task = tokio::spawn(serve::<Wire, _>(
        read,
        write,
        ConnectionId(1),
        stopping,
        |_| Gated {
            started,
            permits: gate,
        },
        |_| {},
    ));
    for id in 0..257_u64 {
        frame::write_message(&mut input, &id).await.unwrap();
    }
    for id in 0..256_u64 {
        assert_eq!(starts.recv().await, Some(id));
    }
    assert!(
        tokio::time::timeout(Duration::from_secs(1), starts.recv())
            .await
            .is_err()
    );
    permits.add_permits(1);
    assert_eq!(starts.recv().await, Some(256));
    stop.send(true).unwrap();
    task.await.unwrap();
}

/// A full disconnect-policy queue remains closed even if its buffered prefix is consumed.
#[test]
fn overflow_permanently_closes_the_subscriber() {
    let (tx, mut rx) = mpsc::channel(1);
    let outbox = Outbox::<Wire<true>>::new(ConnectionId(1), tx);
    let subscriber = Subscriber::new(1, outbox);
    assert_eq!(subscriber.send("one".into()), Delivery::Sent);
    assert_eq!(subscriber.send("two".into()), Delivery::Closed);
    assert!(rx.try_recv().is_ok());
    assert!(subscriber.is_closed());
    assert_eq!(subscriber.send("three".into()), Delivery::Closed);
}

/// A failed dispatch lane ends the transport instead of leaving its request waiting.
#[tokio::test]
async fn dispatch_failure_ends_the_connection() {
    struct Refusing;
    impl Requests for Refusing {
        type Frame = u64;
        /// Declines `frame` without starting any `jobs` and ends the connection.
        fn start(
            &mut self,
            _frame: u64,
            _jobs: &mut JoinSet<()>,
        ) -> impl Future<Output = bool> + Send {
            std::future::ready(false)
        }
        /// Ends `jobs` for `reason` without draining a failed dispatch.
        fn finish(self, mut jobs: JoinSet<()>, _reason: End) -> impl Future<Output = bool> + Send {
            jobs.abort_all();
            std::future::ready(false)
        }
    }
    let (read, mut input) = duplex(32);
    let (write, mut output) = duplex(32);
    let (_stop, stopping) = watch::channel(false);
    let task = tokio::spawn(serve::<Wire, _>(
        read,
        write,
        ConnectionId(1),
        stopping,
        |_| Refusing,
        |_| {},
    ));
    frame::write_message(&mut input, &1_u64).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .unwrap()
        .unwrap();
    assert!(output.read_u8().await.is_err());
}

/// Oversized advisory progress refunds its reservation without retiring the pending answer.
#[tokio::test]
async fn oversized_progress_leaves_the_answer_pending() {
    let (writer, mut reader) = duplex(1024);
    let (tx, rx) = mpsc::channel(4);
    let outbox = Outbox::<Wire>::new(ConnectionId(1), tx);
    let subscriber = Subscriber::new(1, outbox.clone());
    let (_closing, closed) = oneshot::channel();
    let (reported, mut reports) = mpsc::unbounded_channel();
    assert_eq!(
        subscriber.send(format!(
            "progress:{}",
            "x".repeat(frame::MAX_FRAME as usize)
        )),
        Delivery::Sent
    );
    let task = tokio::spawn(write_loop::<Wire>(
        writer,
        rx,
        closed,
        outbox.clone(),
        move |event| {
            reported.send(event).unwrap();
        },
    ));
    outbox.respond(1, "finished".into()).await;
    let next: Message = frame::read_message(&mut reader).await.unwrap().unwrap();
    assert!(matches!(next, Message::Answer(1, text) if text == "finished"));
    assert!(reports.try_recv().is_err());
    assert_eq!(subscriber.send("small".into()), Delivery::Sent);
    task.abort();
}

/// Invalid hellos are refused before registration; an absent hello also reaches its deadline.
#[tokio::test(start_paused = true)]
async fn invalid_hellos_never_register() {
    for (body, expected) in [(b"invalid".as_slice(), 2_u32), (b"9".as_slice(), 3)] {
        let (mut client, mut reader) = duplex(32);
        frame::write_frame(&mut client, body).await.unwrap();
        let (mut writer, mut reply) = duplex(32);
        let registered = std::cell::Cell::new(false);
        let result = greet(
            &mut reader,
            &mut writer,
            Duration::from_secs(5),
            1,
            |number: &u32| *number,
            |_| {
                registered.set(true);
                (1_u32, ())
            },
            |refused| match refused {
                Refused::Malformed => 2,
                Refused::Version(_) => 3,
            },
        )
        .await;
        assert!(matches!(result, Err(GreetError::Refused)));
        assert!(!registered.get());
        assert_eq!(
            frame::read_message::<u32, _>(&mut reply).await.unwrap(),
            Some(expected)
        );
    }
    let (_client, mut reader) = duplex(32);
    let (mut writer, _reply) = duplex(32);
    let result = greet(
        &mut reader,
        &mut writer,
        Duration::from_secs(5),
        1,
        |number: &u32| *number,
        |_| (1_u32, ()),
        |_| 0_u32,
    )
    .await;
    assert!(matches!(result, Err(GreetError::Timeout)));
}

/// A stop raised while the reader reaches the end of its stream is still a stop.
#[tokio::test]
async fn a_stop_that_arrives_with_the_hang_up_is_a_stop() {
    /// Raises the stop in the same poll that reports the end of the stream.
    struct StopsAtTheEnd(watch::Sender<bool>);
    impl AsyncRead for StopsAtTheEnd {
        /// Raises the stop, then reads nothing, which ends the stream.
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _cx: &mut std::task::Context<'_>,
            _buf: &mut tokio::io::ReadBuf<'_>,
        ) -> std::task::Poll<std::io::Result<()>> {
            self.0.send_replace(true);
            std::task::Poll::Ready(Ok(()))
        }
    }
    struct Told(oneshot::Sender<End>);
    impl Requests for Told {
        type Frame = u64;
        /// Accepts no `_frame`; the stream carries none.
        fn start(
            &mut self,
            _frame: u64,
            _jobs: &mut JoinSet<()>,
        ) -> impl Future<Output = bool> + Send {
            std::future::ready(false)
        }
        /// Passes `reason` to the test, dropping `_jobs`.
        fn finish(self, _jobs: JoinSet<()>, reason: End) -> impl Future<Output = bool> + Send {
            let _ = self.0.send(reason);
            std::future::ready(false)
        }
    }
    let (stop, stopping) = watch::channel(false);
    let (told, reason) = oneshot::channel();
    serve::<Wire, _>(
        StopsAtTheEnd(stop),
        tokio::io::sink(),
        ConnectionId(1),
        stopping,
        |_| Told(told),
        |_| {},
    )
    .await;
    assert_eq!(reason.await, Ok(End::Stopping));
}
