use std::fs::{self, File};
use std::time::Duration;

use concierge_core::Share;
use tokio::net::UnixStream;
use tokio::time::timeout;

use super::*;
use crate::command::{ShareRequest, ShareTarget};

/// How long a test waits for something that should be quick.
const QUICK: Duration = Duration::from_secs(5);

fn request(target: ShareTarget) -> ShareRequest {
    ShareRequest {
        share: Share::new()
            .with_file("/tmp/a.png")
            .with_link("https://example.com")
            .with_text("hello\nworld")
            .with_title("Example"),
        target,
    }
}

/// Owns the single instance in `directory`, or fails the test.
async fn own(directory: &Path) -> (Listening, mpsc::UnboundedReceiver<Received>) {
    match claim_in(directory, None, QUICK).await {
        Claim::Owner {
            connection,
            commands,
        } => (connection, commands),
        other => panic!("expected to own the single instance, got {other:?}"),
    }
}

/// Sends `bytes` to the owner in `directory` as a client would, and reads
/// its answer.
async fn send_raw(directory: &Path, bytes: &[u8]) -> String {
    let mut stream = connect(directory).await;
    stream.write_all(bytes).await.unwrap();
    let mut answer = String::new();
    timeout(QUICK, stream.read_to_string(&mut answer))
        .await
        .expect("the owner answers")
        .unwrap();
    answer
}

/// Opens a raw client connection to the owner in `directory`.
async fn connect(directory: &Path) -> UnixStream {
    UnixStream::connect(directory.join(SOCKET)).await.unwrap()
}

#[test]
fn every_forward_travels_as_one_line_and_comes_back() {
    let task = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
    for action in Action::ALL {
        let line = request_line(&Forward::Activate(action));

        assert_eq!(line.matches('\n').count(), 1, "{line}");
        assert_eq!(command_from_line(line.trim_end()), Ok(action.command()));
    }
    for target in [
        ShareTarget::Picker,
        ShareTarget::Task(task),
        ShareTarget::NewChat,
    ] {
        let sent = request(target);
        let line = request_line(&Forward::Share(sent.clone()));

        assert!(
            line.ends_with('\n') && line.matches('\n').count() == 1,
            "{line}"
        );
        assert_eq!(
            command_from_line(line.trim_end()),
            Ok(UiCommand::Share(Box::new(sent)))
        );
    }
}

#[test]
fn the_daemon_opens_a_task_by_its_id() {
    let task = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    assert_eq!(
        command_from_line(&format!(r#"{{"open_task":"{task}"}}"#)),
        Ok(UiCommand::OpenTask(task.parse().unwrap()))
    );
    assert!(
        command_from_line(r#"{"open_task":"nope"}"#)
            .unwrap_err()
            .contains("isn't a Task id")
    );
}

#[test]
fn the_owner_refuses_a_request_it_cant_take_and_says_why() {
    let refusals = [
        ("not json", "isn't JSON"),
        ("[1, 2]", "isn't JSON"),
        (r#"{"activate":"frobnicate"}"#, "frobnicate"),
        (r#"{"activate":7}"#, "action's name"),
        (r#"{"share":{}}"#, "nothing to share"),
        (r#"{"share":"text"}"#, "takes an object"),
        (r#"{"share":{"text":"hi","task":"nope"}}"#, "Task id"),
        (r#"{"other":true}"#, "asks for nothing"),
    ];
    for (line, reason) in refusals {
        let refused = command_from_line(line).unwrap_err();

        assert!(refused.contains(reason), "{line}: {refused}");
    }
}

#[test]
fn the_owner_checks_a_share_again() {
    let line = json!({
        "share": {
            "files": ["relative.txt", 7],
            "links": ["javascript:x"],
            "text": "hi\u{202E}",
            "other": 1,
        }
    })
    .to_string();

    let Ok(UiCommand::Share(checked)) = command_from_line(&line) else {
        panic!("expected a Share");
    };

    assert_eq!(checked.share.text(), "hi");
    assert_eq!(checked.share.files().len(), 0);
    assert_eq!(checked.share.links().len(), 0);
    assert_eq!(checked.target, ShareTarget::Picker);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_launch_owns_it_and_a_second_hands_it_the_request() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut commands) = own(directory.path()).await;

    let second = claim_in(
        directory.path(),
        Some(Forward::Activate(Action::QuickPanel)),
        FORWARD_PATIENCE,
    )
    .await;

    assert!(matches!(second, Claim::Forwarded), "{second:?}");
    let received = timeout(QUICK, commands.recv())
        .await
        .expect("the owner hears the request")
        .expect("the channel is open");
    assert_eq!(received.command, UiCommand::ToggleQuickPanel);
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_launch_hands_its_share_to_the_running_app() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut commands) = own(directory.path()).await;
    let sent = request(ShareTarget::NewChat);

    let second = claim_in(directory.path(), Some(Forward::Share(sent.clone())), QUICK).await;

    assert!(matches!(second, Claim::Forwarded), "{second:?}");
    let received = timeout(QUICK, commands.recv()).await.unwrap().unwrap();
    assert_eq!(received.command, UiCommand::Share(Box::new(sent)));
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_login_autostart_asks_a_running_app_for_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut commands) = own(directory.path()).await;

    let again = claim_in(directory.path(), None, QUICK).await;

    assert!(matches!(again, Claim::Forwarded), "{again:?}");
    assert!(commands.try_recv().is_err());
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_the_owner_refuses_comes_back_as_its_reason() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut commands) = own(directory.path()).await;

    let answer = send_raw(directory.path(), b"{\"activate\":\"frobnicate\"}\n").await;

    assert!(
        answer.ends_with('\n') && answer.contains("frobnicate"),
        "{answer}"
    );
    assert!(commands.try_recv().is_err());
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_past_the_limit_is_cut_off() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, mut commands) = own(directory.path()).await;
    // Exactly what the owner reads before it stops, so nothing is left
    // unread when it closes the stream.
    let flood = vec![b'x'; usize::try_from(MAX_LINE_BYTES).unwrap() + 1];

    let answer = send_raw(directory.path(), &flood).await;

    assert!(answer.contains("too long"), "{answer}");
    assert!(commands.try_recv().is_err());
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_never_finishes_its_request_is_given_up_on() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, _commands) = own(directory.path()).await;
    let mut stream = UnixStream::connect(directory.path().join(SOCKET))
        .await
        .unwrap();
    stream.write_all(b"{\"activate\":").await.unwrap();

    let mut answer = String::new();
    timeout(READ_PATIENCE + QUICK, stream.read_to_string(&mut answer))
        .await
        .expect("the owner gives up and answers")
        .unwrap();

    assert!(answer.contains("took too long"), "{answer}");
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_socket_left_by_a_crashed_app_is_replaced() {
    let directory = tempfile::tempdir().unwrap();
    // A socket file nobody listens on, and no lock held.
    let stale = std::os::unix::net::UnixListener::bind(directory.path().join(SOCKET)).unwrap();
    drop(stale);

    let (listening, mut commands) = own(directory.path()).await;
    let second = claim_in(
        directory.path(),
        Some(Forward::Activate(Action::Main)),
        QUICK,
    )
    .await;

    assert!(matches!(second, Claim::Forwarded), "{second:?}");
    assert_eq!(commands.recv().await.unwrap().command, UiCommand::OpenMain);
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lock_held_by_something_that_doesnt_answer_refuses_the_request() {
    let directory = tempfile::tempdir().unwrap();
    let squatter = File::create(directory.path().join(LOCK)).unwrap();
    squatter.lock().unwrap();

    let claim = claim_in(
        directory.path(),
        Some(Forward::Activate(Action::Main)),
        Duration::from_millis(300),
    )
    .await;

    assert!(matches!(claim, Claim::Refused(_)), "{claim:?}");
    drop(squatter);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_user_can_reach_the_socket() {
    let parent = tempfile::tempdir().unwrap();
    let directory = parent.path().join("Concierge");
    let (listening, _commands) = own(&directory).await;

    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&directory), 0o700);
    assert_eq!(mode(&directory.join(SOCKET)), 0o600);
    assert_eq!(mode(&directory.join(LOCK)), 0o600);
    drop(listening);
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_free_again_once_the_owner_is_gone() {
    let directory = tempfile::tempdir().unwrap();
    let (listening, _commands) = own(directory.path()).await;

    drop(listening);

    assert!(!directory.path().join(SOCKET).exists());
    let (again, _commands) = own(directory.path()).await;
    drop(again);
}
