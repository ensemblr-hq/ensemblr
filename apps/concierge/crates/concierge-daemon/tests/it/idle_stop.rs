//! A Task's Harness stops once the Task has nothing to do (ADR 0168): a
//! Run's as soon as its turn ends, a Chat's after its idle time. The next
//! message resumes the session. Driven through `concierge-client` with the
//! fake `claude` from phase 2, which after its scenario waits on stdin
//! like an idle `claude`, so only the daemon stops it.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::automation;
use crate::support::started_run;
use std::time::{Duration, Instant};

use crate::support::{Fake, HANDSHAKE, Harness, REPLY, alive, eventually, say};
use concierge_client::{Client, TaskStatus, TriggerSpec};
use concierge_core::{ApprovalMode, TaskId};

/// The Chat idle time of the tests that wait it out.
const CHAT_IDLE: Duration = Duration::from_secs(1);

/// An idle time no test reaches: a `claude` that stops has another reason.
const NEVER_IDLE: Duration = Duration::from_secs(3600);

/// A daemon whose Chats' `claude` stops after `chat_idle` with nothing to do.
fn harness(chat_idle: Duration) -> Harness {
    let scenario = format!("{HANDSHAKE}{REPLY}{REPLY}");
    Harness::with(&Fake {
        scenario: &scenario,
        chat_idle: Some(chat_idle),
        ..Fake::default()
    })
}

/// The session id that follows `flag` on a recorded command line.
pub(crate) fn session_after<'a>(invocation: &'a str, flag: &str) -> &'a str {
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
    let harness = harness(NEVER_IDLE);
    let client = harness.client().await;
    let automation = client
        .create_automation(automation("Receipts", TriggerSpec::LoginOrWake))
        .await
        .unwrap();

    let run = started_run(&client, automation.id).await;
    eventually(|| harness.started().len() == 1).await;
    let pid = harness.started()[0];

    eventually(|| !alive(pid)).await;
    assert_eq!(status(&client, run.task).await, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chats_claude_runs_until_its_idle_time_then_stops() {
    let harness = harness(CHAT_IDLE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let asked = Instant::now();
    say(&client, task.id, "hi").await;
    let pid = harness.started()[0];

    eventually(|| !alive(pid)).await;
    assert!(
        asked.elapsed() >= CHAT_IDLE,
        "a Chat's claude waits for a reply a while"
    );
    assert_eq!(status(&client, task.id).await, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_after_the_idle_stop_resumes_the_session() {
    let harness = harness(CHAT_IDLE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    say(&client, task.id, "hi").await;
    let first = harness.started()[0];
    eventually(|| !alive(first)).await;

    say(&client, task.id, "again").await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert_eq!(
        session_after(&invocations[1], "--resume="),
        session_after(&invocations[0], "--session-id="),
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_within_the_idle_time_goes_to_the_same_claude() {
    let harness = harness(NEVER_IDLE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    say(&client, task.id, "hi").await;
    say(&client, task.id, "again").await;

    assert_eq!(harness.started().len(), 1);
}
