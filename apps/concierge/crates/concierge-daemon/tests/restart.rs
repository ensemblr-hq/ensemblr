//! Restarting the daemon at a client's request (ADR 0025): it waits for the
//! Tasks that work, or stops them at once, and exits with the status that
//! makes its service manager start the upgraded binary.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use concierge_client::{Client, TaskStatus, Update};
use concierge_core::ApprovalMode;
use concierge_daemon::RESTART_EXIT_STATUS;
use support::{HANDSHAKE, Harness, PATIENCE, eventually, updates_until};
use tokio::process::Command;
use tokio::time::{sleep, timeout};

/// Claude takes a message and starts answering.
const STARTS_ANSWERING: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// The end of a turn that went well.
const COMPLETES: &str = r#"> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

fn is_text(update: &Update) -> bool {
    matches!(update, Update::Text { .. })
}

/// A scenario whose turn works for two seconds, then ends.
fn two_second_turn() -> String {
    format!("{HANDSHAKE}{STARTS_ANSWERING}sleep 2\n{COMPLETES}")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_with_no_task_working_is_due_at_once() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let waiting = client.restart_daemon(false).await.unwrap();

    assert_eq!(waiting, 0);
    timeout(PATIENCE, harness.daemon().restart_due())
        .await
        .expect("a restart nothing holds up");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_waits_until_the_task_that_works_is_idle() {
    let harness = Harness::start(&two_second_turn());
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    let waiting = client.restart_daemon(false).await.unwrap();
    let early = timeout(Duration::from_millis(500), harness.daemon().restart_due()).await;
    timeout(PATIENCE, harness.daemon().restart_due())
        .await
        .expect("a restart once the turn ends");

    assert_eq!(waiting, 1);
    assert!(early.is_err(), "it restarted in the middle of a turn");
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn once_a_restart_is_due_no_new_turn_starts_to_be_cut_off() {
    let harness = Harness::start(&two_second_turn());
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client.restart_daemon(false).await.unwrap();

    timeout(PATIENCE, harness.daemon().restart_due())
        .await
        .expect("a restart nothing holds up");
    let refused = client.send_message(task.id, "too late", Vec::new()).await;

    assert!(refused.is_err(), "a turn started after the restart was due");
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_connects_while_a_restart_waits_sees_it() {
    let harness = Harness::start(&two_second_turn());
    let client = harness.client().await;
    assert_eq!(client.daemon_restart_status().await.unwrap(), None);
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    client.restart_daemon(false).await.unwrap();

    let later = harness.client().await;
    let pending = later.daemon_restart_status().await.unwrap();
    later.cancel_daemon_restart().await.unwrap();

    assert_eq!(pending, Some(1));
    assert_eq!(later.daemon_restart_status().await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_restart_never_comes() {
    let harness = Harness::start(&two_second_turn());
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    client.restart_daemon(false).await.unwrap();

    client.cancel_daemon_restart().await.unwrap();
    let listed = loop {
        let listed = client.list_tasks(false).await.unwrap();
        if listed[0].status == TaskStatus::Idle {
            break listed;
        }
        sleep(Duration::from_millis(50)).await;
    };

    assert_eq!(listed[0].status, TaskStatus::Idle);
    let due = timeout(Duration::from_secs(1), harness.daemon().restart_due()).await;
    assert!(due.is_err(), "a cancelled restart happened anyway");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_now_doesnt_wait_and_the_task_resumes_afterwards() {
    // Claude never finishes this turn.
    let mut harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    let session = harness
        .arguments()
        .into_iter()
        .find_map(|argument| argument.strip_prefix("--session-id=").map(str::to_owned))
        .unwrap();
    drop(subscription);

    let waiting = client.restart_daemon(true).await.unwrap();
    timeout(PATIENCE, harness.daemon().restart_due())
        .await
        .expect("a restart that doesn't wait");
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let listed = client.list_tasks(false).await.unwrap();
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();

    assert_eq!(waiting, 0);
    assert_eq!(listed[0].status, TaskStatus::Idle);
    eventually(|| harness.arguments().contains(&format!("--resume={session}"))).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_process_exits_with_the_restart_status() {
    let directory = tempfile::tempdir().unwrap();
    let path = |name: &str| directory.path().join(name);
    for name in ["home", "run", "data", "config"] {
        fs::create_dir(path(name)).unwrap();
    }
    fs::set_permissions(path("run"), fs::Permissions::from_mode(0o700)).unwrap();
    // A port nothing else holds, so the webhook server doesn't depend on the
    // machine's.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut daemon = Command::new(env!("CARGO_BIN_EXE_concierge-daemon"))
        .env_clear()
        .env("HOME", path("home"))
        .env("XDG_RUNTIME_DIR", path("run"))
        .env("XDG_DATA_HOME", path("data"))
        .env("XDG_CONFIG_HOME", path("config"))
        .env("PATH", "/usr/bin:/bin")
        .env("CONCIERGE_WEBHOOK_PORT", port.to_string())
        .env("CONCIERGE_WARM_SPARE", "0")
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    // macOS keeps the socket in the data directory and ignores XDG.
    let socket = if cfg!(target_os = "macos") {
        path("home").join("Library/Application Support/Concierge/daemon.sock")
    } else {
        path("run").join("concierge").join("daemon.sock")
    };
    let client = timeout(PATIENCE, async {
        loop {
            if let Ok(client) = Client::connect(&socket, "restart test").await {
                break client;
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("a daemon that listens");

    client.restart_daemon(false).await.unwrap();
    let status = timeout(PATIENCE, daemon.wait())
        .await
        .expect("a daemon that exits")
        .unwrap();

    assert_eq!(status.code(), Some(i32::from(RESTART_EXIT_STATUS)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_update_feed_observes_and_persists_the_machine_preference() {
    let mut harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let mut feed = client.subscribe_updates().await.unwrap();
    assert!(feed.snapshot().automatic_updates);
    client.set_automatic_updates(false).await.unwrap();
    let off = timeout(PATIENCE, feed.next()).await.unwrap().unwrap();
    assert!(!off.automatic_updates);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    assert!(
        !client
            .subscribe_updates()
            .await
            .unwrap()
            .snapshot()
            .automatic_updates
    );
}
