//! Choosing and changing a Task's Access level, driven through
//! `concierge-client` with the fake `claude` from phase 2. Nothing here
//! starts a `claude` below Full access, so the sandbox is a stand-in that
//! never runs.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{
    ClientError, Entry, EntryKind, FailureKind, NoticeRemedy, TaskStatus, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode};
use support::{Fake, HANDSHAKE, Harness, turn_finished, updates_until};

/// Takes a message, starts answering and then waits for an interrupt, which
/// it obeys.
const ANSWERS_UNTIL_STOPPED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon with a sandbox, so every level can be chosen. The stand-in is
/// never run here.
fn harness(scenario: &str) -> Harness {
    Harness::with(&Fake {
        scenario,
        sandbox: true,
        ..Fake::default()
    })
}

fn access_changes(history: &[Entry]) -> Vec<AccessLevel> {
    history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::AccessChanged { access, .. } => Some(*access),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_reports_the_level_it_was_created_at() {
    let harness = harness(HANDSHAKE);
    let client = harness.client().await;

    let task = client
        .create_task_at(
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
    let harness = harness(HANDSHAKE);
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.access, AccessLevel::FullAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn setting_the_level_a_task_already_has_changes_nothing() {
    let harness = harness(HANDSHAKE);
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
    let harness = harness(HANDSHAKE);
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
                if matches!(
                    entry.kind,
                    EntryKind::AccessChanged { access: AccessLevel::HomeAccess, .. }
                )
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
    let harness = harness(HANDSHAKE);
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
async fn lowering_the_level_stops_a_claude_that_is_working_and_says_why() {
    let harness = harness(&format!("{HANDSHAKE}{ANSWERS_UNTIL_STOPPED}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "start", Vec::new())
        .await
        .unwrap();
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
    let (history, _) = client.attach(task.id).await.unwrap();
    let notices: Vec<(&str, Option<&NoticeRemedy>)> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Notice { text, remedy } => Some((text.as_str(), remedy.as_ref())),
            _ => None,
        })
        .collect();
    assert_eq!(
        notices,
        [(
            "Claude stopped because the Access level went down to Home access.",
            Some(&NoticeRemedy::Continue)
        )]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_sandbox_a_task_cannot_be_created_below_full_access() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;

    let error = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure)
            if failure.kind == FailureKind::SandboxUnavailable
                && failure.message.contains("Full access still run")),
        "{error:?}"
    );
    let tasks = client.list_tasks(true).await.unwrap();
    assert!(matches!(tasks.as_slice(), []), "{tasks:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_sandbox_the_level_cannot_be_lowered_but_can_be_raised() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let error = client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure)
            if failure.kind == FailureKind::SandboxUnavailable),
        "{error:?}"
    );
    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(access_changes(&history), []);
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::FullAccess);
    client
        .set_access_level(task.id, AccessLevel::FullAccess)
        .await
        .unwrap();
}
