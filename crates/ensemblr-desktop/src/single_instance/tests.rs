use std::fs::File;

use tokio::sync::mpsc;

use super::*;

/// Long enough that only a hang runs into it, however busy the machine.
const PATIENCE: Duration = Duration::from_secs(60);

/// Owns the single instance in `directory`, refusing `refuse` and handing
/// every other line on, or fails the test.
async fn own(
    directory: &Path,
    refuse: &'static str,
) -> (Listening, mpsc::UnboundedReceiver<String>) {
    let (lines, received) = mpsc::unbounded_channel();
    let accept = move |line: String| {
        if line == refuse {
            return Err(format!("{refuse} isn't something it does"));
        }
        lines.send(line).map_err(|_closed| "quitting".to_owned())
    };
    match claim(directory, None, PATIENCE, accept).await {
        Claim::Owner(listening) => (listening, received),
        other => panic!("expected to own the single instance, got {other:?}"),
    }
}

/// Sends `bytes` as a client would, and reads the owner's answer.
async fn send_raw(directory: &Path, bytes: &[u8]) -> String {
    let mut stream = UnixStream::connect(directory.join(SOCKET)).await.unwrap();
    stream.write_all(bytes).await.unwrap();
    let mut answer = String::new();
    timeout(PATIENCE, stream.read_to_string(&mut answer))
        .await
        .expect("the owner answers")
        .unwrap();
    answer
}

/// A second launch's claim that must not be taken.
fn never(_line: String) -> Result<(), String> {
    Err("a second launch never owns it".to_owned())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_launch_hands_the_owner_its_line() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut lines) = own(directory.path(), "").await;

    let second = claim(
        directory.path(),
        Some(r#"{"activate":"main"}"#),
        PATIENCE,
        never,
    )
    .await;

    assert!(matches!(second, Claim::Forwarded), "{second:?}");
    let line = timeout(PATIENCE, lines.recv()).await.unwrap().unwrap();
    assert_eq!(line, r#"{"activate":"main"}"#);
    assert_eq!(listening.socket(), directory.path().join(SOCKET));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launch_with_nothing_to_say_only_finds_the_owner() {
    let directory = tempfile::tempdir().unwrap();
    let (_listening, mut lines) = own(directory.path(), "").await;

    let again = claim(directory.path(), None, PATIENCE, never).await;

    assert!(matches!(again, Claim::Forwarded), "{again:?}");
    assert!(lines.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_the_owner_refuses_comes_back_as_its_reason() {
    let directory = tempfile::tempdir().unwrap();
    let (_listening, mut lines) = own(directory.path(), "frobnicate").await;

    let second = claim(directory.path(), Some("frobnicate\n"), PATIENCE, never).await;

    let Claim::Refused(reason) = second else {
        panic!("expected a refusal, got {second:?}");
    };
    assert!(reason.contains("frobnicate"), "{reason}");
    assert!(lines.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_past_the_limit_is_cut_off() {
    let directory = tempfile::tempdir().unwrap();
    let (_listening, mut lines) = own(directory.path(), "").await;
    // Exactly what the owner reads before it stops, so nothing is left
    // unread when it closes the stream.
    let flood = vec![b'x'; usize::try_from(MAX_LINE_BYTES).unwrap() + 1];

    let answer = send_raw(directory.path(), &flood).await;

    assert!(answer.contains("too long"), "{answer}");
    assert!(lines.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_never_finishes_its_line_is_given_up_on() {
    let directory = tempfile::tempdir().unwrap();
    let (_listening, _lines) = own(directory.path(), "").await;
    let mut stream = UnixStream::connect(directory.path().join(SOCKET))
        .await
        .unwrap();
    stream.write_all(b"{\"activate\":").await.unwrap();

    let mut answer = String::new();
    timeout(READ_PATIENCE + PATIENCE, stream.read_to_string(&mut answer))
        .await
        .expect("the owner gives up and answers")
        .unwrap();

    assert!(answer.contains("took too long"), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_socket_left_by_a_crashed_app_is_replaced() {
    let directory = tempfile::tempdir().unwrap();
    // A socket file nobody listens on, and no lock held.
    let stale = std::os::unix::net::UnixListener::bind(directory.path().join(SOCKET)).unwrap();
    drop(stale);

    let (_listening, mut lines) = own(directory.path(), "").await;
    let second = claim(directory.path(), Some("main"), PATIENCE, never).await;

    assert!(matches!(second, Claim::Forwarded), "{second:?}");
    assert_eq!(lines.recv().await.unwrap(), "main");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_held_by_something_that_doesnt_answer_refuses_the_line() {
    let directory = tempfile::tempdir().unwrap();
    let squatter = File::create(directory.path().join(LOCK)).unwrap();
    squatter.lock().unwrap();

    let claimed = claim(
        directory.path(),
        Some("main"),
        Duration::from_millis(300),
        never,
    )
    .await;

    assert!(matches!(claimed, Claim::Refused(_)), "{claimed:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_user_can_reach_the_socket() {
    let parent = tempfile::tempdir().unwrap();
    let directory = parent.path().join("ensemblr");
    let (_listening, _lines) = own(&directory, "").await;

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&directory), 0o700);
    assert_eq!(mode(&directory.join(SOCKET)), 0o600);
    assert_eq!(mode(&directory.join(LOCK)), 0o600);
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_free_again_once_the_owner_is_gone() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, _lines) = own(directory.path(), "").await;

    drop(listening);

    assert!(!directory.path().join(SOCKET).exists());
    let again = claim(directory.path(), None, PATIENCE, never).await;
    assert!(matches!(again, Claim::Owner(_)), "{again:?}");
}
