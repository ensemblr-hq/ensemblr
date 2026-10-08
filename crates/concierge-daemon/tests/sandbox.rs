//! Tasks below Full access: their `claude` runs through the sandbox, with
//! the settings it needs, and a change of level resumes the same Claude
//! Code session in the new sandbox.
//!
//! The sandbox here is a stand-in for bubblewrap that writes down its
//! arguments and runs `claude` unconfined; `concierge-sandbox`'s escape
//! tests run the real one.

mod support;

use concierge_client::{Entry, EntryKind, TaskStatus, Update};
use concierge_core::{AccessLevel, ApprovalMode};
use support::{Fake, HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

/// The `claude` settings file a sandboxed `claude` is pointed at.
const SETTINGS: &str = "--settings=/run/concierge/session/settings.json";

/// Like [`REPLY`], with an MCP server that failed to start.
const REPLY_WITH_FAILED_SERVER: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}","mcp_servers":[{"name":"notes","status":"failed"},{"name":"mail","status":"connected"}]}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

fn sandboxed(scenario: &str) -> Harness {
    Harness::with(&Fake {
        scenario,
        sandbox: true,
        ..Fake::default()
    })
}

fn notices(history: &[Entry]) -> Vec<String> {
    history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Notice { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn raising_a_task_from_folder_access_to_home_access_keeps_the_conversation() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY}"));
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
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "hello").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
    let first = harness.arguments();
    let session = first
        .iter()
        .find_map(|argument| argument.strip_prefix("--session-id="))
        .expect("a new session")
        .to_owned();
    assert!(first.contains(&SETTINGS.to_owned()), "{first:?}");
    assert_eq!(harness.working_directory(), harness.scratch(task.id));
    let sandbox = harness
        .sandbox_arguments()
        .expect("claude ran in the sandbox");
    assert!(sandbox.contains(&"--unshare-net".to_owned()), "{sandbox:?}");

    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    client.send_message(task.id, "and again").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let second = harness.arguments();
    assert!(
        second.contains(&format!("--resume={session}")),
        "{second:?}"
    );
    assert!(second.contains(&SETTINGS.to_owned()));
    assert_eq!(harness.working_directory(), harness.home());
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let replies = history
        .iter()
        .filter(|entry| matches!(&entry.kind, EntryKind::Message { text, .. } if text == "Hello"))
        .count();
    assert_eq!(replies, 2);
    assert!(history.iter().any(|entry| matches!(
        entry.kind,
        EntryKind::AccessChanged {
            access: AccessLevel::HomeAccess
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn full_access_runs_claude_without_the_sandbox() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "hello").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(harness.sandbox_arguments(), None);
    assert!(
        !harness
            .arguments()
            .iter()
            .any(|argument| argument.starts_with("--settings"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_level_below_full_access_without_a_sandbox_fails_with_what_to_change() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client
        .create_task_with(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "hello").await.unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Failed { .. }
            }
        )
    })
    .await;

    assert!(matches!(
        updates.last(),
        Some(Update::Status { status: TaskStatus::Failed { message } })
            if message.contains("sandbox") && message.contains("Full access still run")
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_mcp_server_that_fails_in_the_sandbox_leaves_one_notice_naming_the_exception() {
    let harness = sandboxed(&format!(
        "{HANDSHAKE}{REPLY_WITH_FAILED_SERVER}{REPLY_WITH_FAILED_SERVER}"
    ));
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
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    for message in ["hello", "again"] {
        client.send_message(task.id, message).await.unwrap();
        updates_until(&mut subscription, turn_finished).await;
    }

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let notices = notices(&history);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("\"notes\""), "{}", notices[0]);
    assert!(notices[0].contains("sandbox.json"), "{}", notices[0]);
    assert!(notices[0].contains("Folder access"), "{}", notices[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn at_full_access_a_failed_mcp_server_is_claude_codes_business() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY_WITH_FAILED_SERVER}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "hello").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert_eq!(notices(&history), Vec::<String>::new());
}
