//! Tasks below Full access: their `claude` runs through the sandbox, with
//! the settings it needs, and a change of level resumes the same Claude
//! Code session in the new sandbox.
//!
//! The sandbox here is a stand-in for bubblewrap that writes down its
//! arguments and runs `claude` unconfined; `ensemblr-sandbox`'s escape
//! tests run the real one.
#![cfg(target_os = "linux")]

use std::fs;

use crate::support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use concierge_client::{
    ClientError, Entry, EntryKind, FailureKind, NoticeRemedy, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode};
use tokio::time::timeout;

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
            EntryKind::Notice { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn raising_a_task_from_folder_access_to_home_access_keeps_the_conversation() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY}"));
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
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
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
    client
        .send_message(task.id, "and again", Vec::new())
        .await
        .unwrap();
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
            access: AccessLevel::HomeAccess,
            ..
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_scratch_gets_claude_codes_configuration_and_it_is_no_output() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    // What a sandbox from before the Attachments were protected could leave.
    let scratch = harness.scratch(task.id);
    fs::create_dir_all(&scratch).unwrap();
    std::os::unix::fs::symlink(harness.home(), scratch.join("attachments")).unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert!(scratch.join(".claude").is_dir());
    assert!(scratch.join(".mcp.json").is_file());
    let attachments = fs::symlink_metadata(scratch.join("attachments")).unwrap();
    assert!(attachments.is_dir(), "{attachments:?}");
    assert_eq!(client.outputs(task.id).await.unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn full_access_runs_claude_without_the_sandbox() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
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
    assert_eq!(harness.sandbox_arguments(), None);
}

/// The first start waits before it answers the `initialize` request, so
/// `claude` is still starting while the test changes the Task's level; later
/// starts answer at once. The marker sits beside the scenario file because each
/// level gives `claude` its own working directory.
const SLOW_START: &str =
    "run mkdir \"$FAKE_CLAUDE_SCENARIO.slow-started\" 2>/dev/null && sleep 600\n";

/// Waits until the first `claude` of `harness` is inside [`SLOW_START`], so
/// that stopping it can't leave the slow start to the next one.
async fn slow_start_began(harness: &Harness) {
    let marker = harness.home().with_file_name("scenario.slow-started");
    eventually(|| marker.exists()).await;
}

/// Whether the process is gone. A killed process that nobody has reaped yet
/// is a zombie, which counts as gone.
fn ended(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| {
        stat.rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('Z'))
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_higher_level_while_claude_starts_starts_it_again_and_keeps_the_message() {
    let harness = sandboxed(&format!("{SLOW_START}{HANDSHAKE}{REPLY}"));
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
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    slow_start_began(&harness).await;
    let first = harness.started()[0];
    client
        .set_access_level(task.id, AccessLevel::HomeAccess)
        .await
        .unwrap();

    // Well before the slow start would have finished.
    timeout(PATIENCE, eventually(|| ended(first)))
        .await
        .expect("the first claude to be stopped with its start");
    // Nothing had reached Claude: the message waited for the start at the
    // new level, and its turn ran there.
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );

    let started = harness.started();
    assert_eq!(started.len(), 2, "{started:?}");
    let running: Vec<u32> = started.into_iter().filter(|pid| !ended(*pid)).collect();
    assert_eq!(running.len(), 1, "{running:?}");
    assert_eq!(harness.working_directory(), harness.home());
    assert!(
        harness
            .stdin()
            .iter()
            .any(|line| line["type"] == "user" && line.to_string().contains("hello")),
        "{:?}",
        harness.stdin()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lower_level_while_claude_starts_starts_it_again_and_keeps_the_message() {
    let harness = sandboxed(&format!("{SLOW_START}{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client
        .create_task_at(AccessLevel::HomeAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    slow_start_began(&harness).await;
    let first = harness.started()[0];

    client
        .set_access_level(task.id, AccessLevel::FolderAccess)
        .await
        .unwrap();

    timeout(PATIENCE, eventually(|| ended(first)))
        .await
        .expect("the first claude to be stopped with its start");
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(harness.started().len(), 2);
    // No turn was stopped, so the history has nothing to say about one.
    let (history, _) = client.attach(task.id).await.unwrap();
    assert!(
        !history
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Notice { .. })),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_mcp_server_that_fails_in_the_sandbox_leaves_one_notice_sending_the_user_to_connectors()
{
    let harness = sandboxed(&format!(
        "{HANDSHAKE}{REPLY_WITH_FAILED_SERVER}{REPLY_WITH_FAILED_SERVER}"
    ));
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
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    for message in ["hello", "again"] {
        client
            .send_message(task.id, message, Vec::new())
            .await
            .unwrap();
        updates_until(&mut subscription, turn_finished).await;
    }

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let notices = notices(&history);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("\"notes\""), "{}", notices[0]);
    assert!(notices[0].contains("sandbox.json"), "{}", notices[0]);
    assert!(notices[0].contains("Folder access"), "{}", notices[0]);
    assert!(
        notices[0].contains("Settings > Connectors"),
        "{}",
        notices[0]
    );
    let remedies: Vec<&NoticeRemedy> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Notice { remedy, .. } => remedy.as_ref(),
            _ => None,
        })
        .collect();
    assert_eq!(
        remedies,
        [&NoticeRemedy::Connectors {
            connectors: vec!["notes".to_owned()]
        }]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn at_full_access_a_failed_mcp_server_is_claude_codes_business() {
    let harness = sandboxed(&format!("{HANDSHAKE}{REPLY_WITH_FAILED_SERVER}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert_eq!(notices(&history), Vec::<String>::new());
}
