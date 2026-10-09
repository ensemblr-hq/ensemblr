//! How the daemon follows Claude's turns when messages arrive while one
//! runs, and an interrupt Claude never answers, driven through
//! `concierge-client` with the fake `claude` from phase 2.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{ClientError, FailureKind, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use support::{HANDSHAKE, Harness, PATIENCE, eventually, turn_finished, updates_until};
use tokio::time::timeout;

/// The start of a turn: Claude takes a message and starts answering.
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

fn is_idle(update: &Update) -> bool {
    *update
        == Update::Status {
            status: TaskStatus::Idle,
        }
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_claude_merges_into_the_turn_it_is_on_leave_the_task_idle_after_its_result() {
    // Claude takes both messages sent mid-turn and answers all three with
    // one result.
    let harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}<\n<\n{COMPLETES}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    client
        .send_message(task.id, "third", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, is_idle).await;

    assert!(
        updates.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{updates:?}"
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_claude_has_not_taken_keeps_the_task_working_until_its_own_result() {
    // The first turn ends while the second message waits unread; Claude
    // takes it in a turn of its own.
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}sleep 2\n{COMPLETES}{STARTS_ANSWERING}{COMPLETES}"
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    let second_turn = updates_until(&mut subscription, turn_finished).await;
    let after = updates_until(&mut subscription, is_idle).await;

    assert!(!second_turn.iter().any(is_idle), "{second_turn:?}");
    assert_eq!(
        after,
        [Update::Status {
            status: TaskStatus::Idle
        }]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupt_claude_never_acknowledges_fails_and_leaves_the_task_answering() {
    let harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    let interrupted = timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time");
    eventually(|| {
        harness
            .stdin()
            .iter()
            .any(|line| line["request"]["subtype"] == "interrupt")
    })
    .await;
    let again = timeout(Duration::from_secs(2), client.subscribe_task(task.id))
        .await
        .expect("the subscription in time")
        .unwrap();

    assert!(
        matches!(
            &interrupted,
            Err(ClientError::Daemon(failure))
                if failure.kind == FailureKind::Internal && failure.message.contains("acknowledge")
        ),
        "{interrupted:?}"
    );
    assert_eq!(again.state().task.status, TaskStatus::Working);
}
