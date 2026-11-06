//! Turns a crash cuts off: a Task's `claude` killed mid-turn, and a daemon
//! that died while a Task worked. The history keeps a faithful record of
//! both, driven through `concierge-client` with the fake `claude`.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{Entry, EntryKind, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use concierge_event::{Author, Event, TaskActivity};
use concierge_store::Store;
use support::{HANDSHAKE, Harness, updates_until};

/// Claude takes a message and calls Bash, which doesn't finish.
const CALLS_BASH: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"tool_use","id":"call-1","name":"Bash","input":{"command":"sleep 60"}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// What a page of a Task's history says, oldest first, but for its
/// creation.
fn kinds(mut entries: Vec<Entry>) -> Vec<EntryKind> {
    entries.reverse();
    entries
        .into_iter()
        .map(|entry| entry.kind)
        .filter(|kind| !matches!(kind, EntryKind::Created))
        .collect()
}

fn notices(history: &[EntryKind]) -> Vec<&str> {
    history
        .iter()
        .filter_map(|kind| match kind {
            EntryKind::Notice { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_killed_claude_fails_its_open_calls_and_says_the_turn_failed() {
    let harness = Harness::start(&format!("{HANDSHAKE}{CALLS_BASH}run kill -KILL $PPID\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "count the files", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Failed { .. }
            }
        )
    })
    .await;

    let reason = "Claude stopped. Send a message to start it again. (stopped by a signal)";
    assert!(updates.contains(&Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: reason.to_owned(),
        },
    }));
    let history = kinds(client.history(task.id, None, 100).await.unwrap().entries);
    assert!(history.contains(&EntryKind::ToolResult {
        call: "call-1".to_owned(),
        output: reason.to_owned(),
        failed: true,
        refused: false,
    }));
    assert_eq!(
        notices(&history),
        [format!("The turn failed: {reason}").as_str()]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_a_dead_daemon_left_unfinished_is_recorded_cut_off_once() {
    let mut harness = Harness::start(HANDSHAKE);
    let task = harness
        .client()
        .await
        .create_task(ApprovalMode::Auto)
        .await
        .unwrap()
        .id;
    harness.stop().await;
    // What a daemon killed mid-turn leaves: the turn up to its last call,
    // and its mark of the Task at work.
    {
        let mut store = Store::open(harness.data().join("concierge.db")).unwrap();
        let asked = store
            .append(Event::from(TaskActivity::Message {
                task,
                author: Author::User,
                text: "count the files".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                subagent: None,
            }))
            .unwrap();
        store
            .append(Event::from(TaskActivity::ToolCalled {
                task,
                call: "call-1".to_owned(),
                tool: "Bash".to_owned(),
                input: "{}".to_owned(),
                subagent: None,
            }))
            .unwrap();
        let since = asked.at.to_packed().to_string();
        store
            .append_with_meta([], &[(format!("at-work:{task}").as_str(), since.as_str())])
            .unwrap();
    }

    harness.restart();
    let client = harness.client().await;
    let history = kinds(client.history(task, None, 100).await.unwrap().entries);

    assert!(history.contains(&EntryKind::ToolResult {
        call: "call-1".to_owned(),
        output: "Concierge stopped before this step finished.".to_owned(),
        failed: true,
        refused: false,
    }));
    assert_eq!(
        notices(&history),
        ["Send a message to continue. Concierge stopped while Claude was working."]
    );
    // Nothing runs in it, and its next message resumes the session.
    assert_eq!(
        client.list_tasks(false).await.unwrap()[0].status,
        TaskStatus::Idle
    );

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    assert_eq!(
        kinds(client.history(task, None, 100).await.unwrap().entries),
        history
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_stops_cleanly_mid_turn_leaves_nothing_cut_off() {
    let scenario = format!(
        r#"{HANDSHAKE}{CALLS_BASH}<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
> {{"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{{{session_id}}}}"}}
"#
    );
    let mut harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "count the files", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Entry { entry } if matches!(entry.kind, EntryKind::ToolCall { .. }))
    })
    .await;

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let history = kinds(client.history(task.id, None, 100).await.unwrap().entries);

    assert_eq!(notices(&history), Vec::<&str>::new());
    assert!(
        !history
            .iter()
            .any(|kind| matches!(kind, EntryKind::ToolResult { .. }))
    );
}
