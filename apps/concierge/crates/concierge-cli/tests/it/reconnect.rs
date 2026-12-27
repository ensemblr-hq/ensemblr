//! What `concierge attach` prints of an answer when its connection drops in the
//! middle of it, against an in-process daemon behind a socket the test cuts.

#![expect(
    clippy::expect_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::path::{Path, PathBuf};
use std::process::Stdio;

use concierge_client::{TaskEvent, TaskStatus, TaskSubscription, Update};
use tokio::io::{AsyncReadExt, copy_bidirectional};
use tokio::net::{UnixListener, UnixStream};
use tokio::process::Command;
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;

use crate::support::{HANDSHAKE, Harness, PATIENCE, task_with_message, text};

/// The two text blocks of the one message Claude answers with. Each becomes an
/// entry of the history.
const BLOCKS: [&str; 2] = ["Hello, ", "world"];

/// A turn that answers with [`BLOCKS`]: `before` streams at once, and the rest
/// once the file `gate` exists. Returns the scenario.
fn two_block_turn(before: &str, gate: &Path) -> String {
    let [first, second] = BLOCKS;
    let whole = BLOCKS.concat();
    let after = whole
        .strip_prefix(before)
        .expect("`before` starts the answer");
    let session = r#""session_id":"{{session_id}}""#;
    let delta = |text: &str| {
        format!(
            r#"> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{text}"}}}},{session},"parent_tool_use_id":null}}"#
        )
    };
    [
        "<".to_owned(),
        format!(r#"> {{"type":"system","subtype":"init",{session}}}"#),
        format!(
            r#"> {{"type":"stream_event","event":{{"type":"message_start","message":{{"id":"m1","content":[]}}}},{session},"parent_tool_use_id":null}}"#
        ),
        delta(before),
        format!(
            "run until [ -e '{}' ]; do sleep 0.02; done",
            gate.display()
        ),
        delta(after),
        format!(
            r#"> {{"type":"assistant","message":{{"id":"m1","content":[{{"type":"text","text":"{first}"}},{{"type":"text","text":"{second}"}}]}},{session},"parent_tool_use_id":null}}"#
        ),
        format!(
            r#"> {{"type":"result","subtype":"success","is_error":false,"result":"{whole}",{session}}}"#
        ),
        String::new(),
    ]
    .join("\n")
}

/// Passes every connection made to the socket `at` on to the one at `daemon`,
/// until the task it returns is cut.
fn relay(at: &Path, daemon: PathBuf) -> JoinHandle<()> {
    let listener = UnixListener::bind(at).expect("the relay binds its socket");
    tokio::spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((mut client, _)) = listener.accept().await {
            let daemon = daemon.clone();
            connections.spawn(async move {
                if let Ok(mut server) = UnixStream::connect(daemon).await {
                    let _closed = copy_bidirectional(&mut client, &mut server).await;
                }
            });
        }
    })
}

/// Drops the connections of `relay`, whose socket is `at`, and takes no more.
async fn cut(relay: JoinHandle<()>, at: &Path) {
    relay.abort();
    assert!(relay.await.is_err(), "the relay ran until it was cut");
    std::fs::remove_file(at).expect("the relay's socket goes");
}

/// Waits until the Task of `subscription` is idle.
async fn wait_until_idle(subscription: &mut TaskSubscription) {
    let idle = TaskEvent::Update(Update::Status {
        status: TaskStatus::Idle,
    });
    let waited = timeout(PATIENCE, async {
        while subscription.next().await.expect("the daemon is up") != idle {}
    });
    waited.await.expect("the Task goes idle");
}

/// Attaches to a Task whose answer has streamed as far as `before`, cuts the
/// connection there, and brings it back once the turn is over. Returns all that
/// `concierge attach` put on stdout.
async fn stdout_when_cut_after(before: &str) -> String {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let gate = directory.path().join("gate");
    let socket = directory.path().join("relay.sock");
    let harness = Harness::start(&format!("{HANDSHAKE}{}", two_block_turn(before, &gate)));
    let client = harness.client().await;
    let started = |update: &Update| matches!(update, Update::Text { .. });
    let (task, mut subscription) = task_with_message(&client, "hello", started).await;

    let up = relay(&socket, harness.socket());
    let mut attached = Command::new(env!("CARGO_BIN_EXE_concierge"))
        .arg("--socket")
        .arg(&socket)
        .args(["attach", &task.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("concierge starts");
    let mut stdout = attached.stdout.take().expect("stdout is piped");
    let mut printed = vec![0; format!("> hello\n\n{before}").len()];
    let first = timeout(PATIENCE, stdout.read_exact(&mut printed)).await;
    first
        .expect("the start of the answer comes in time")
        .expect("stdout stays open");

    cut(up, &socket).await;
    std::fs::write(&gate, "").expect("the gate opens");
    wait_until_idle(&mut subscription).await;
    let _up_again = relay(&socket, harness.socket());
    let rest = timeout(PATIENCE, stdout.read_to_end(&mut printed)).await;
    rest.expect("concierge ends in time")
        .expect("stdout can be read");
    let status = attached.wait().await.expect("concierge ends");
    assert!(status.success(), "{before:?}: {status:?}");
    harness.stop().await;
    text(&printed)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_of_two_entries_is_one_line_wherever_the_connection_drops() {
    for before in ["Hel", "Hello, ", "Hello, wo"] {
        assert_eq!(
            stdout_when_cut_after(before).await,
            "> hello\n\nHello, world\n",
            "cut after {before:?}"
        );
    }
}
