//! A permission request through `concierge-client`: asked, answered,
//! refused, auto-approved or left waiting, with the fake `claude` from
//! phase 2 playing each scenario.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{
    ClientError, EntryKind, FailureKind, PermissionAnswer, Resolution, TaskStatus, Update,
};
use concierge_core::ApprovalMode;
use serde_json::Value;
use support::{
    HANDSHAKE, Harness, PATIENCE, eventually, in_auto_mode, turn_finished, updates_until,
};
use tokio::time::{sleep, timeout};

/// Reads the message, asks to write a file, reads the answer and ends the
/// turn.
const ASKS_TO_WRITE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","display_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"description":"note.txt","tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, asks to delete a directory, reads the answer and
/// ends the turn.
const ASKS_TO_DELETE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"rm -rf /tmp/x"},"tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, calls Write and asks to, reads the answer, gets the
/// call's result as an error and ends the turn.
const CALLS_WRITE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"call-1","name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"tool_use_id":"call-1"}}
<
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"call-1","content":"Not there.","is_error":true}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

fn the_answer_to(harness: &Harness, request: &str) -> Value {
    harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == request)
        .unwrap_or_else(|| panic!("no answer to {request} in {:?}", harness.stdin()))
}

#[tokio::test(flavor = "multi_thread")]
async fn in_ask_mode_a_write_waits_for_a_clients_answer() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, |update| {
        *update
            == Update::Status {
                status: TaskStatus::AwaitingApproval,
            }
    })
    .await;
    let prompt = updates
        .iter()
        .find_map(|update| match update {
            Update::PermissionRequested { prompt } => Some(prompt),
            _ => None,
        })
        .unwrap();
    assert_eq!(prompt.tool, "Write");
    assert_eq!(prompt.description.as_deref(), Some("note.txt"));
    client
        .answer_permission(task.id, prompt.request.clone(), PermissionAnswer::Allow)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(updates.contains(&Update::PermissionResolved {
        request: "perm-1".to_owned(),
        resolution: Resolution::Allowed,
    }));
    assert_eq!(
        the_answer_to(&harness, "perm-1")["response"]["response"]["behavior"],
        "allow"
    );
    // Nobody watched for nothing: a client was subscribed the whole time.
    assert_eq!(harness.notices.notices(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_reaches_claude_with_its_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let answer = PermissionAnswer::Deny {
        message: Some("Not there.".to_owned()),
    };
    client
        .answer_permission(task.id, "perm-1", answer)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let answer = the_answer_to(&harness, "perm-1");
    assert_eq!(answer["response"]["response"]["behavior"], "deny");
    assert_eq!(answer["response"]["response"]["message"], "Not there.");
    let error = client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownPermissionRequest),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_the_user_refused_records_as_refused_not_as_a_failure() {
    let harness = Harness::start(&format!("{HANDSHAKE}{CALLS_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let answer = PermissionAnswer::Deny {
        message: Some("Not there.".to_owned()),
    };
    client
        .answer_permission(task.id, "perm-1", answer)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let result = history
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::ToolResult {
                call,
                failed,
                refused,
                ..
            } if call == "call-1" => Some((*failed, *refused)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no result for call-1 in {history:?}"));
    assert_eq!(result, (true, true));
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_mode_a_write_goes_ahead_without_asking() {
    let (harness, updates) = in_auto_mode(ASKS_TO_WRITE, turn_finished).await;

    assert!(
        !updates
            .iter()
            .any(|update| matches!(update, Update::PermissionRequested { .. }))
    );
    assert_eq!(
        the_answer_to(&harness, "perm-1")["response"]["response"]["behavior"],
        "allow"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_nobody_watches_waits_and_raises_a_notification() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    let notices = timeout(PATIENCE, async {
        loop {
            let notices = harness.notices.notices();
            if !notices.is_empty() {
                return notices;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].task, task.id);
    assert_eq!(notices[0].title.as_deref(), Some("write a note"));
    assert_eq!(notices[0].action, "Write: note.txt");
    // It still waits for whoever comes along.
    let (_, mut subscription) = client.attach(task.id).await.unwrap();
    assert_eq!(subscription.state().prompts.len(), 1);
    assert_eq!(
        subscription.state().task.status,
        TaskStatus::AwaitingApproval
    );
    client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_to_auto_allows_what_was_waiting() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;

    client
        .set_approval_mode(task.id, ApprovalMode::Auto)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(updates.contains(&Update::PermissionResolved {
        request: "perm-1".to_owned(),
        resolution: Resolution::Allowed,
    }));
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].approval_mode, ApprovalMode::Auto);
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_mode_a_permanent_delete_still_asks() {
    let (_harness, updates) = in_auto_mode(ASKS_TO_DELETE, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;

    assert!(matches!(
        updates.last(),
        Some(Update::PermissionRequested { prompt }) if prompt.tool == "Bash"
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_request_raises_a_notification_when_its_last_watcher_leaves() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    assert_eq!(harness.notices.notices(), []);

    drop(subscription);
    drop(client);
    eventually(|| !harness.notices.notices().is_empty()).await;

    let notices = harness.notices.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].task, task.id);
    assert_eq!(notices[0].action, "Write: note.txt");
}
