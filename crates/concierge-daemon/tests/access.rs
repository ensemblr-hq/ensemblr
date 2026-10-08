//! Choosing and changing a Task's Access level, driven through
//! `concierge-client` with the fake `claude` from phase 2. Nothing here
//! starts a `claude` below Full access, so it holds with or without a
//! sandbox.

mod support;

use concierge_client::{Entry, EntryKind, TaskStatus, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode};
use support::{HANDSHAKE, Harness, turn_finished, updates_until};

/// Takes a message, starts answering and then waits for an interrupt, which
/// it obeys.
const ANSWERS_UNTIL_STOPPED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

fn access_changes(history: &[Entry]) -> Vec<AccessLevel> {
    history
        .iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::AccessChanged { access } => Some(access),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_reports_the_level_it_was_created_at() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let task = client
        .create_task_with(
            AccessLevel::FolderAccess,
            ApprovalMode::Ask,
            None,
            Vec::new(),
        )
        .await
        .unwrap();

    assert_eq!(task.access, AccessLevel::FolderAccess);
    let subscription = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(subscription.state().task.access, AccessLevel::FolderAccess);
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::FolderAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_created_without_a_level_has_full_access() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.access, AccessLevel::FullAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn setting_the_level_a_task_already_has_changes_nothing() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    client
        .set_access_level(task.id, AccessLevel::FullAccess)
        .await
        .unwrap();

    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(access_changes(&history), []);
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::FullAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_the_level_is_recorded_and_subscribers_see_it() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::TaskChanged { task } if task.access == AccessLevel::HomeAccess
        )
    })
    .await;
    assert!(
        updates.iter().any(|update| matches!(
            update,
            Update::Entry { entry }
                if entry.kind == EntryKind::AccessChanged { access: AccessLevel::HomeAccess }
        )),
        "{updates:?}"
    );
    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(access_changes(&history), [AccessLevel::HomeAccess]);
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::HomeAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_archived_task_can_change_level() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client.archive(task.id).await.unwrap();

    client
        .set_access_level(task.id, AccessLevel::Sandboxed)
        .await
        .unwrap();

    let listed = client.list_tasks(true).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::Sandboxed);
    assert!(listed[0].archived);
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_the_level_stops_a_claude_that_is_working() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ANSWERS_UNTIL_STOPPED}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client.send_message(task.id, "start").await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    // No message follows: below Full access a `claude` needs a sandbox.
    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);
    assert_eq!(listed[0].access, AccessLevel::HomeAccess);
}
