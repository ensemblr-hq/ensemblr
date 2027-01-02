use std::cell::Cell;
use std::time::Duration;

use tokio::io::{DuplexStream, ReadHalf, WriteHalf, duplex, split};
use tokio::time::{Instant, sleep, timeout};

use super::{CallError, Connection, Incoming, Protocol, Pulse, lock};
use crate::frame::{MAX_FRAME, read_message, write_message};

/// A protocol of strings: a request is its text, and the daemon answers
/// with the same text.
enum Echo {}

impl Protocol for Echo {
    type Request = String;
    type Response = String;
    type Failure = String;
    type Update = String;
    type ClientFrame = (u64, String);
    type ServerFrame = (u64, String);

    fn frame(id: u64, request: String) -> (u64, String) {
        (id, request)
    }

    fn unsubscribe(subscription: u64) -> String {
        format!("unsubscribe {subscription}")
    }

    /// Maps a scripted daemon frame to the route under `id`.
    fn incoming((id, text): (u64, String)) -> Incoming<Self> {
        match text.as_str() {
            "ended" => Incoming::Ended {
                subscription: id,
                failure: "too large".into(),
            },
            "update" => Incoming::Update {
                subscription: id,
                update: text,
            },
            _ => Incoming::Response {
                id,
                outcome: Ok(text),
            },
        }
    }

    fn unsendable() -> String {
        "unsendable".to_owned()
    }
}

type Daemon = (ReadHalf<DuplexStream>, WriteHalf<DuplexStream>);

/// A connection, and the daemon's end of it.
fn connected() -> (Connection<Echo>, Daemon) {
    let (client, daemon) = duplex(64 * 1024);
    let (reader, writer) = split(client);
    (Connection::start(reader, writer), split(daemon))
}

/// How the tests' connections ask a quiet daemon for a sign of life.
const PULSE: Pulse<Echo> = Pulse {
    quiet: Duration::from_secs(15),
    patience: Duration::from_secs(25),
    ask: || "alive?".to_owned(),
    woken: Duration::from_secs(3),
    slept,
};

thread_local! {
    /// How long the test's Machine slept. Each test has its own thread.
    static SLEPT: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

/// The clock [`PULSE`] reads a wake from.
fn slept() -> Duration {
    SLEPT.get()
}

/// Puts the test's Machine to sleep for `time`. Tokio's clock stands still
/// meanwhile, as it does on a real one.
fn sleep_machine(time: Duration) {
    SLEPT.set(SLEPT.get() + time);
}

/// The longest a connection of [`PULSE`] that stays silent outlives a wake:
/// one look at the clock, then the patience of a Machine that woke.
const AFTER_A_WAKE: Duration = Duration::from_secs(4);

/// Every request `reader` received on a connection that is over.
async fn received(mut reader: ReadHalf<DuplexStream>) -> Vec<String> {
    let mut received = Vec::new();
    while let Ok(Some((_, text))) = read_message::<(u64, String), _>(&mut reader).await {
        received.push(text);
    }
    received
}

/// [`connected`], with [`PULSE`] on the connection.
fn watched() -> (Connection<Echo>, Daemon) {
    let (client, daemon) = duplex(64 * 1024);
    let (reader, writer) = split(client);
    (
        Connection::start_watched(reader, writer, PULSE),
        split(daemon),
    )
}

/// Answers every request with its own text.
async fn echo((mut reader, mut writer): Daemon) {
    while let Some(frame) = read_message::<(u64, String), _>(&mut reader).await.unwrap() {
        write_message(&mut writer, &frame).await.unwrap();
    }
}

/// Early retirement fails the opener; late retirement drains its prefix without echoing unsubscribe.
#[tokio::test]
async fn retirement_is_local_to_one_route() {
    let (connection, (mut reader, mut writer)) = connected();
    let early = connection.subscribe("open".into());
    tokio::pin!(early);
    let early_id = tokio::select! {
        result = &mut early => panic!("unexpected open {result:?}"),
        request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap().0,
    };
    write_message(&mut writer, &(early_id, "ended"))
        .await
        .unwrap();
    assert!(matches!(early.await, Err(CallError::Daemon(reason)) if reason == "too large"));
    let later = connection.subscribe("open again".into());
    tokio::pin!(later);
    let id = tokio::select! {
        result = &mut later => panic!("unexpected open {result:?}"),
        request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap().0,
    };
    write_message(&mut writer, &(id, "opened")).await.unwrap();
    let (mut live, _) = later.await.unwrap();
    write_message(&mut writer, &(id, "update")).await.unwrap();
    write_message(&mut writer, &(id, "ended")).await.unwrap();
    write_message(&mut writer, &(id, "update")).await.unwrap();
    assert_eq!(
        live.next(
            std::future::pending::<Result<(crate::Live<Echo>, ()), String>>,
            |_| false
        )
        .await
        .unwrap(),
        crate::Step::Update("update".into())
    );
    assert_eq!(
        live.next(
            std::future::pending::<Result<(crate::Live<Echo>, ()), String>>,
            |_| false
        )
        .await
        .unwrap(),
        crate::Step::Disconnected
    );
    let independent = connection.request("independent".into());
    tokio::pin!(independent);
    let request = tokio::select! {
        result = &mut independent => panic!("unexpected reply {result:?}"),
        request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap(),
    };
    assert_eq!(request.1, "independent");
    write_message(&mut writer, &request).await.unwrap();
    assert_eq!(independent.await.unwrap(), "independent");
}

/// Distinguishes a closed writer queue from a daemon that drops the reply after reading.
#[tokio::test]
async fn dispatch_rejection_is_distinct_from_losing_the_reply() {
    let (connection, (mut reader, writer)) = connected();
    let reply = connection.try_request("restart".into()).unwrap();
    let received = read_message::<(u64, String), _>(&mut reader).await.unwrap();
    assert_eq!(received.unwrap().1, "restart");
    drop((reader, writer));
    assert_eq!(reply.await, Err(CallError::Disconnected));
    assert!(matches!(
        connection.try_request("restart".into()),
        Err(CallError::Disconnected)
    ));
}

#[tokio::test]
async fn a_request_too_big_to_frame_fails_alone() {
    let (connection, daemon) = connected();
    tokio::spawn(echo(daemon));

    let refused = connection.request("x".repeat(MAX_FRAME as usize + 1)).await;
    let later = connection.request("later".to_owned()).await;

    assert_eq!(refused, Err(CallError::Daemon("unsendable".to_owned())));
    assert_eq!(later, Ok("later".to_owned()));
    assert!(!connection.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_request_given_up_on_stops_waiting_for_its_answer() {
    // The daemon reads nothing and answers nothing.
    let (connection, _daemon) = connected();

    let given_up = timeout(
        Duration::from_secs(1),
        connection.request("stuck".to_owned()),
    )
    .await;

    assert!(given_up.is_err(), "{given_up:?}");
    assert!(lock(&connection.routes).responses.is_empty());
}

/// A writer whose every write stays pending, and that says when it is
/// dropped.
struct Stalled(Option<tokio::sync::oneshot::Sender<()>>);

impl tokio::io::AsyncWrite for Stalled {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        _: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::task::Poll::Pending
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Pending
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Pending
    }
}

impl Drop for Stalled {
    fn drop(&mut self) {
        if let Some(dropped) = self.0.take() {
            let _gone = dropped.send(());
        }
    }
}

#[tokio::test]
async fn dropping_the_connection_lets_go_of_a_stalled_write() {
    let (dropped, writer_gone) = tokio::sync::oneshot::channel();
    let (client, _daemon) = duplex(64);
    let (reader, _) = split(client);
    let connection = Connection::<Echo>::start(reader, Stalled(Some(dropped)));
    let stuck = connection.request("stuck".to_owned());
    assert!(timeout(Duration::from_millis(50), stuck).await.is_err());

    drop(connection);

    assert!(
        timeout(crate::PATIENCE, writer_gone).await.is_ok(),
        "the writer kept its stream"
    );
}

#[tokio::test]
async fn a_closed_connection_ends_every_call() {
    let (connection, daemon) = connected();
    drop(daemon);

    connection.ended().await;

    assert!(connection.is_closed());
    assert_eq!(
        connection.request("late".to_owned()).await,
        Err(CallError::Disconnected)
    );
}

#[tokio::test(start_paused = true)]
async fn a_silent_daemon_is_asked_once_and_then_given_up_on() {
    let (connection, (mut reader, _writer)) = watched();
    let started = Instant::now();
    let waiting = connection.request("slow".to_owned());

    assert_eq!(waiting.await, Err(CallError::Disconnected));

    assert!(connection.is_closed());
    assert_eq!(started.elapsed(), PULSE.quiet + PULSE.patience);
    drop(connection);
    let mut asked = Vec::new();
    while let Ok(Some((_, text))) = read_message::<(u64, String), _>(&mut reader).await {
        asked.push(text);
    }
    assert_eq!(asked, ["slow", "alive?"]);
}

#[tokio::test(start_paused = true)]
async fn a_daemon_that_answers_stays_connected_however_long_nothing_happens() {
    let (connection, daemon) = watched();
    tokio::spawn(echo(daemon));

    sleep(Duration::from_hours(24)).await;

    assert!(!connection.is_closed());
    assert_eq!(
        connection.request("still there".to_owned()).await,
        Ok("still there".to_owned())
    );
}

/// A frame on a slow link takes longer than a silent daemon gets, and holds
/// back the answer behind it.
#[tokio::test(start_paused = true)]
async fn a_frame_still_arriving_is_a_sign_of_life() {
    use tokio::io::AsyncWriteExt as _;

    let (connection, (mut reader, mut writer)) = watched();
    let waiting = connection.request("big".to_owned());
    tokio::pin!(waiting);
    let (id, _) = tokio::select! {
        early = &mut waiting => panic!("answered early: {early:?}"),
        request = read_message::<(u64, String), _>(&mut reader) => request.unwrap().unwrap(),
    };
    let mut frame = Vec::new();
    write_message(&mut frame, &(id, "big")).await.unwrap();
    let sending = async {
        for byte in frame {
            sleep(PULSE.patience).await;
            writer.write_all(&[byte]).await.unwrap();
        }
    };

    let (answer, ()) = tokio::join!(waiting, sending);

    assert_eq!(answer, Ok("big".to_owned()));
    assert!(!connection.is_closed());
}

/// Reads `bytes` from `reader`, 16 KiB every five seconds.
async fn read_slowly(reader: &mut ReadHalf<DuplexStream>, bytes: usize) {
    use tokio::io::AsyncReadExt as _;

    let mut part = vec![0; 16 * 1024];
    for _ in 0..bytes / part.len() {
        sleep(Duration::from_secs(5)).await;
        reader.read_exact(&mut part).await.unwrap();
    }
}

/// An upload's part on a slow link goes out for minutes, with the question
/// behind it, and the daemon has nothing to say until it has the whole part.
#[tokio::test(start_paused = true)]
async fn a_request_still_leaving_is_no_silence() {
    let (connection, (mut reader, mut writer)) = watched();
    let started = Instant::now();
    let part = "x".repeat(1024 * 1024);
    let waiting = connection.request(part.clone());
    let daemon = async {
        let mut length = [0; 4];
        tokio::io::AsyncReadExt::read_exact(&mut reader, &mut length)
            .await
            .unwrap();
        let length = usize::try_from(u32::from_be_bytes(length)).unwrap();
        let slow = length - length % (16 * 1024);
        read_slowly(&mut reader, slow).await;
        let mut rest = vec![0; length - slow];
        tokio::io::AsyncReadExt::read_exact(&mut reader, &mut rest)
            .await
            .unwrap();
        let asked: (u64, String) = read_message(&mut reader).await.unwrap().unwrap();
        assert_eq!(asked.1, "alive?");
        write_message(&mut writer, &(1, "stored")).await.unwrap();
    };

    let (answer, ()) = tokio::join!(waiting, daemon);

    assert_eq!(answer, Ok("stored".to_owned()));
    assert!(started.elapsed() > (PULSE.quiet + PULSE.patience) * 4);
    assert!(!connection.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_daemon_that_falls_asleep_during_a_big_request_is_given_up_on() {
    let (connection, (mut reader, _writer)) = watched();
    let waiting = connection.request("x".repeat(1024 * 1024));
    let asleep = async {
        read_slowly(&mut reader, 256 * 1024).await;
        Instant::now()
    };

    let (answer, fell_asleep) = tokio::join!(waiting, asleep);

    assert_eq!(answer, Err(CallError::Disconnected));
    assert!(fell_asleep.elapsed() <= PULSE.quiet + PULSE.patience);
}

/// Someone typing into a terminal of a Machine that is gone.
#[tokio::test(start_paused = true)]
async fn requests_after_the_question_buy_a_silent_daemon_no_time() {
    let (connection, _daemon) = watched();
    let started = Instant::now();

    while !connection.is_closed() {
        let _unanswered = timeout(
            Duration::from_secs(1),
            connection.request("a key".to_owned()),
        )
        .await;
    }

    assert!(started.elapsed() <= PULSE.quiet + PULSE.patience + Duration::from_secs(1));
}

/// Text sent right after opening the lid goes out behind the question of the
/// wake, which therefore waits behind nothing.
#[tokio::test(start_paused = true)]
async fn a_big_request_after_the_question_buys_a_dead_link_no_time() {
    let (connection, _daemon) = watched();
    sleep(Duration::from_millis(1_500)).await;
    sleep_machine(Duration::from_mins(2));
    let woke = Instant::now();
    let pasting = async {
        sleep(Duration::from_secs(2)).await;
        connection.request("x".repeat(60 * 1024)).await
    };

    assert_eq!(pasting.await, Err(CallError::Disconnected));
    assert!(woke.elapsed() <= AFTER_A_WAKE, "{:?}", woke.elapsed());
}

/// A client keeps a connection that ended until it has a new one, which a
/// Machine that sleeps on puts off.
#[tokio::test(start_paused = true)]
async fn the_writer_is_gone_before_a_caller_hears_that_the_connection_ended() {
    let (dropped, mut writer_gone) = tokio::sync::oneshot::channel();
    let (client, _daemon) = duplex(64);
    let (reader, _) = split(client);
    let connection = Connection::<Echo>::start_watched(reader, Stalled(Some(dropped)), PULSE);

    assert_eq!(
        connection.request("stuck".to_owned()).await,
        Err(CallError::Disconnected)
    );

    assert_eq!(writer_gone.try_recv(), Ok(()));
    assert!(connection.is_closed());
}

#[tokio::test(start_paused = true)]
async fn a_daemon_silent_after_a_wake_is_given_up_on_at_once() {
    let (connection, (reader, _writer)) = watched();
    sleep(Duration::from_millis(2_500)).await;
    sleep_machine(Duration::from_mins(2));
    let woke = Instant::now();

    connection.ended().await;

    assert!(woke.elapsed() <= AFTER_A_WAKE, "{:?}", woke.elapsed());
    drop(connection);
    assert_eq!(received(reader).await, ["alive?"]);
}

#[tokio::test(start_paused = true)]
async fn a_question_from_before_the_sleep_is_asked_again_after_the_wake() {
    let (connection, (reader, _writer)) = watched();
    sleep(PULSE.quiet + Duration::from_secs(5)).await;
    sleep_machine(Duration::from_mins(2));
    let woke = Instant::now();

    connection.ended().await;

    assert!(woke.elapsed() <= AFTER_A_WAKE, "{:?}", woke.elapsed());
    drop(connection);
    assert_eq!(received(reader).await, ["alive?", "alive?"]);
}

/// Two answers, as what arrives first after a wake may have waited in a
/// relay since before the sleep.
#[tokio::test(start_paused = true)]
async fn a_daemon_that_answers_twice_after_a_wake_gets_the_usual_patience_again() {
    let (connection, (mut reader, mut writer)) = watched();
    sleep(Duration::from_millis(1_500)).await;
    sleep_machine(Duration::from_mins(2));
    for _ in 0..2 {
        let (id, asked): (u64, String) = read_message(&mut reader).await.unwrap().unwrap();
        assert_eq!(asked, "alive?");
        write_message(&mut writer, &(id, "alive")).await.unwrap();
    }
    let answered = Instant::now();
    connection.ended().await;

    assert_eq!(answered.elapsed(), PULSE.quiet + PULSE.patience);
}

/// The local daemon of a Fleet route hands on what it held from before the
/// sleep, after the question of the wake went out, and its link is dead.
#[tokio::test(start_paused = true)]
async fn a_byte_that_arrives_late_after_a_wake_does_not_restore_the_long_waits() {
    let (connection, (mut reader, mut writer)) = watched();
    sleep(Duration::from_millis(1_500)).await;
    sleep_machine(Duration::from_mins(2));
    let woke = Instant::now();
    let _asked: Option<(u64, String)> = read_message(&mut reader).await.unwrap();
    write_message(&mut writer, &(99, "held")).await.unwrap();

    connection.ended().await;

    assert!(
        woke.elapsed() <= Duration::from_secs(7),
        "{:?}",
        woke.elapsed()
    );
}

/// What the daemon sent before the sleep is read after the wake, and says
/// nothing about the daemon now.
#[tokio::test(start_paused = true)]
async fn bytes_left_from_before_the_sleep_do_not_hide_the_wake() {
    let (connection, (reader, mut writer)) = watched();
    sleep(Duration::from_millis(1_500)).await;
    sleep_machine(Duration::from_mins(2));
    let woke = Instant::now();
    write_message(&mut writer, &(99, "update")).await.unwrap();

    connection.ended().await;

    assert!(woke.elapsed() <= AFTER_A_WAKE, "{:?}", woke.elapsed());
    drop(connection);
    assert_eq!(received(reader).await, ["alive?"]);
}

/// What is ready at the wake was sent before the sleep and doesn't say the
/// upload behind it has left the buffers on the way.
#[tokio::test(start_paused = true)]
async fn bytes_left_from_before_the_sleep_do_not_count_as_hearing_of_an_upload() {
    let (connection, (mut reader, mut writer)) = watched();
    let uploading = connection.request("x".repeat(48 * 1024));
    let daemon = async {
        sleep(Duration::from_millis(1_500)).await;
        sleep_machine(Duration::from_mins(2));
        write_message(&mut writer, &(99, "update")).await.unwrap();
        sleep(Duration::from_secs(8)).await;
        let _upload: Option<(u64, String)> = read_message(&mut reader).await.unwrap();
        write_message(&mut writer, &(1, "stored")).await.unwrap();
    };

    let (answer, ()) = tokio::join!(uploading, daemon);

    assert_eq!(answer, Ok("stored".to_owned()));
}

#[tokio::test(start_paused = true)]
async fn clocks_that_drift_apart_are_no_wake() {
    let (connection, (reader, _writer)) = watched();
    let started = Instant::now();
    sleep(Duration::from_millis(1_500)).await;
    sleep_machine(Duration::from_secs(4));

    connection.ended().await;

    assert_eq!(started.elapsed(), PULSE.quiet + PULSE.patience);
    drop(connection);
    assert_eq!(received(reader).await, ["alive?"]);
}

/// An upload that was stuck in the writer when the Machine went to sleep, with
/// or without a question already behind it.
#[tokio::test(start_paused = true)]
async fn an_upload_stuck_through_a_sleep_ends_the_connection_after_the_wake() {
    for asleep_at in [Duration::from_secs(5), PULSE.quiet + Duration::from_secs(5)] {
        let (connection, (_reader, _writer)) = watched();
        let stuck = connection.request("x".repeat(1024 * 1024));
        let sleeping = async {
            sleep(asleep_at).await;
            sleep_machine(Duration::from_mins(2));
            Instant::now()
        };

        let (answer, woke) = tokio::join!(stuck, sleeping);

        assert_eq!(answer, Err(CallError::Disconnected));
        assert!(woke.elapsed() <= AFTER_A_WAKE, "{:?}", woke.elapsed());
    }
}

/// The connection that survived the sleep still carries the upload, so the
/// question behind it waits its turn as on any slow link, though the buffers
/// on the way take longer to empty than a wake's patience.
#[tokio::test(start_paused = true)]
async fn an_upload_that_moves_again_after_a_wake_stays_connected() {
    let (connection, (mut reader, mut writer)) = watched();
    let uploading = connection.request("x".repeat(512 * 1024));
    let daemon = async {
        sleep(Duration::from_millis(1_500)).await;
        sleep_machine(Duration::from_mins(2));
        let mut part = vec![0; 16 * 1024];
        let mut left = 4 + serde_json::to_vec(&(1_u64, "x".repeat(512 * 1024)))
            .unwrap()
            .len();
        while left > 0 {
            sleep(Duration::from_secs(1)).await;
            let size = left.min(part.len());
            tokio::io::AsyncReadExt::read_exact(&mut reader, &mut part[..size])
                .await
                .unwrap();
            left -= size;
        }
        write_message(&mut writer, &(1, "stored")).await.unwrap();
    };

    let (answer, ()) = tokio::join!(uploading, daemon);

    assert_eq!(answer, Ok("stored".to_owned()));
    assert!(!connection.is_closed());
}
