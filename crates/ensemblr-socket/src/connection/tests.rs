use std::time::Duration;

use tokio::io::{DuplexStream, ReadHalf, WriteHalf, duplex, split};
use tokio::time::timeout;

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
};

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
    let started = tokio::time::Instant::now();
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

    tokio::time::sleep(Duration::from_hours(24)).await;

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
            tokio::time::sleep(PULSE.patience).await;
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
        tokio::time::sleep(Duration::from_secs(5)).await;
        reader.read_exact(&mut part).await.unwrap();
    }
}

/// An upload's part on a slow link goes out for minutes, with the question
/// behind it, and the daemon has nothing to say until it has the whole part.
#[tokio::test(start_paused = true)]
async fn a_request_still_leaving_is_no_silence() {
    let (connection, (mut reader, mut writer)) = watched();
    let started = tokio::time::Instant::now();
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
        tokio::time::Instant::now()
    };

    let (answer, fell_asleep) = tokio::join!(waiting, asleep);

    assert_eq!(answer, Err(CallError::Disconnected));
    assert!(fell_asleep.elapsed() <= PULSE.quiet + PULSE.patience);
}

/// Someone typing into a terminal of a Machine that is gone.
#[tokio::test(start_paused = true)]
async fn requests_after_the_question_buy_a_silent_daemon_no_time() {
    let (connection, _daemon) = watched();
    let started = tokio::time::Instant::now();

    while !connection.is_closed() {
        let _unanswered = timeout(
            Duration::from_secs(1),
            connection.request("a key".to_owned()),
        )
        .await;
    }

    assert!(started.elapsed() <= PULSE.quiet + PULSE.patience + Duration::from_secs(1));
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
