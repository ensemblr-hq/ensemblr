//! A Task's Harness stops once the Task has nothing to do (ADR 0168): a
//! Run's as soon as its turn ends, a Chat's after its idle time. The next
//! message resumes the session. Driven through `concierge-client` with the
//! fake `claude` from phase 2, which after its scenario waits on stdin
//! like an idle `claude`, so only the daemon stops it.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::process::Command;
use std::time::Duration;

use concierge_client::{AutomationSpec, Client, TaskStatus, TriggerSpec};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use support::{Fake, HANDSHAKE, Harness, REPLY, eventually, turn_finished, updates_until};

/// The Chat idle time these tests run with: long enough to see the
/// `claude` still running after its turn, short enough to wait out.
const CHAT_IDLE: Duration = Duration::from_secs(1);

fn harness() -> Harness {
    let scenario = format!("{HANDSHAKE}{REPLY}{REPLY}");
    Harness::with(&Fake {
        scenario: &scenario,
        chat_idle: Some(CHAT_IDLE),
        ..Fake::default()
    })
}

/// Whether process `pid` runs. A process that exited and wasn't reaped yet
/// doesn't.
fn alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps to run");
    let state = String::from_utf8_lossy(&output.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

/// Sends `text` to `task` and waits for the turn to end.
async fn converse(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// The session id that follows `flag` on a recorded command line.
fn session_after<'a>(invocation: &'a str, flag: &str) -> &'a str {
    let (_, rest) = invocation
        .split_once(flag)
        .unwrap_or_else(|| panic!("{flag} on {invocation}"));
    rest.split_whitespace().next().unwrap()
}

async fn status(client: &Client, task: TaskId) -> TaskStatus {
    let (_, subscription) = client.attach(task).await.unwrap();
    subscription.state().task.status.clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runs_claude_stops_once_its_turn_ends() {
    let harness = harness();
    let client = harness.client().await;
    let automation = client
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::LoginOrWake,
            machines: None,
        })
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();
    eventually(|| harness.started().len() == 1).await;
    let pid = harness.started()[0];

    // Well before a Chat's idle time would let it go.
    tokio::time::timeout(CHAT_IDLE / 2, eventually(|| !alive(pid)))
        .await
        .expect("the Run's claude to stop as its turn ends");
    assert_eq!(status(&client, run.task).await, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chats_claude_runs_until_its_idle_time_then_stops() {
    let harness = harness();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    converse(&client, task.id, "hi").await;
    let pid = harness.started()[0];
    tokio::time::sleep(CHAT_IDLE / 4).await;
    assert!(alive(pid), "a Chat's claude waits for a reply a while");

    eventually(|| !alive(pid)).await;
    assert_eq!(status(&client, task.id).await, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_after_the_idle_stop_resumes_the_session() {
    let harness = harness();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    converse(&client, task.id, "hi").await;
    let first = harness.started()[0];
    eventually(|| !alive(first)).await;

    converse(&client, task.id, "again").await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert_eq!(
        session_after(&invocations[1], "--resume="),
        session_after(&invocations[0], "--session-id="),
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_within_the_idle_time_goes_to_the_same_claude() {
    let harness = harness();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    converse(&client, task.id, "hi").await;
    converse(&client, task.id, "again").await;

    assert_eq!(harness.started().len(), 1);
}
