//! The daemon driven through `concierge-client`, with the fake `claude`
//! from phase 2 playing each scenario.

mod support;

use std::time::Duration;

use concierge_client::{
    Author, ClientError, Entry, EntryKind, FailureKind, PermissionAnswer, Resolution, TaskEvent,
    TaskStatus, TurnOutcome, Update,
};
use concierge_core::ApprovalMode;
use concierge_daemon::{Config, Daemon, SocketError, StartError};
use concierge_protocol::PROTOCOL_VERSION;
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use serde_json::Value;
use support::{
    HANDSHAKE, Harness, PATIENCE, REPLY, next, streamed_text, turn_finished, updates_until,
};
use tokio::net::UnixStream;
use tokio::time::{sleep, timeout};

/// Reads the message, asks to write a file, reads the answer and ends the
/// turn.
const ASKS_TO_WRITE: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","display_name":"Write","input":{"file_path":"/home/user/note.txt","content":"hi"},"description":"note.txt","tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

fn messages(history: &[Entry]) -> Vec<(Author, &str)> {
    history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { author, text } => Some((*author, text.as_str())),
            _ => None,
        })
        .collect()
}

fn the_answer_to(harness: &Harness, request: &str) -> Value {
    harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == request)
        .unwrap_or_else(|| panic!("no answer to {request} in {:?}", harness.stdin()))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_streams_a_reply_that_lands_in_history() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client.send_message(task.id, "hello").await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(streamed_text(&updates), "Hello");
    assert!(updates.contains(&Update::TurnFinished {
        outcome: TurnOutcome::Completed
    }));
    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(
        messages(&history),
        [(Author::User, "hello"), (Author::Claude, "Hello")]
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].title.as_deref(), Some("hello"));
    assert_eq!(listed[0].status, TaskStatus::Idle);
    let arguments = harness.arguments();
    assert!(
        arguments.iter().any(|a| a.starts_with("--session-id=")),
        "{arguments:?}"
    );
    assert!(
        arguments.contains(&"--permission-mode=default".to_owned()),
        "{arguments:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_comes_back_mid_answer_sees_the_history_and_the_rest_of_it() {
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"stream_event","event":{{"type":"message_start","message":{{"id":"m1","content":[]}}}},"parent_tool_use_id":null}}
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"Hel"}}}},"parent_tool_use_id":null}}
sleep 2
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"lo"}}}},"parent_tool_use_id":null}}
> {{"type":"assistant","message":{{"id":"m1","content":[{{"type":"text","text":"Hello"}}]}},"parent_tool_use_id":null}}
> {{"type":"result","subtype":"success","is_error":false,"result":"Hello"}}
"#
    );
    let harness = Harness::start(&scenario);

    let first = harness.client().await;
    let task = first.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = first.subscribe_task(task.id).await.unwrap();
    first.send_message(task.id, "hello").await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    // The first client goes away mid-answer.
    drop(subscription);
    drop(first);

    let second = harness.client().await;
    let (history, mut subscription) = second.attach(task.id).await.unwrap();
    let partial = subscription.state().partial.clone().unwrap_or_default();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(messages(&history), [(Author::User, "hello")]);
    assert_eq!(format!("{partial}{}", streamed_text(&updates)), "Hello");
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::Entry { entry } if matches!(&entry.kind, EntryKind::Message { author: Author::Claude, text } if text == "Hello")
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_the_next_message_resumes_the_same_claude_session() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client.send_message(task.id, "first").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
    let session = harness
        .arguments()
        .into_iter()
        .find_map(|argument| argument.strip_prefix("--session-id=").map(str::to_owned))
        .unwrap();
    drop(subscription);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client.send_message(task.id, "second").await.unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert!(
        harness.arguments().contains(&format!("--resume={session}")),
        "{:?}",
        harness.arguments()
    );
    let (history, _) = client.attach(task.id).await.unwrap();
    assert_eq!(
        messages(&history),
        [
            (Author::User, "first"),
            (Author::Claude, "Hello"),
            (Author::User, "second"),
            (Author::Claude, "Hello"),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subscription_comes_back_by_itself_after_the_daemon_restarts() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    harness.stop().await;
    assert_eq!(next(&mut subscription).await, TaskEvent::Disconnected);
    harness.restart();

    assert!(matches!(
        next(&mut subscription).await,
        TaskEvent::Resubscribed(state) if state.task.id == task.id
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crashed_claude_puts_the_task_in_an_error_state() {
    let harness = Harness::start(&format!("{HANDSHAKE}<\nstderr boom\nexit 3\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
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

    let Some(Update::Status {
        status: TaskStatus::Failed { message },
    }) = updates.last()
    else {
        unreachable!()
    };
    assert_eq!(message, "Claude exited with code 3: boom");
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Failed { .. }
        }
    )));
    let listed = client.list_tasks(false).await.unwrap();
    assert!(matches!(listed[0].status, TaskStatus::Failed { .. }));
}

#[tokio::test(flavor = "multi_thread")]
async fn in_ask_mode_a_write_waits_for_a_clients_answer() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "write a note").await.unwrap();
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

    client.send_message(task.id, "write a note").await.unwrap();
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
async fn in_auto_mode_a_write_goes_ahead_without_asking() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ASKS_TO_WRITE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client.send_message(task.id, "write a note").await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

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

    client.send_message(task.id, "write a note").await.unwrap();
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
    client.send_message(task.id, "write a note").await.unwrap();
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
async fn interrupting_ends_the_turn_as_interrupted() {
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"Hel"}}}},"parent_tool_use_id":null}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
> {{"type":"result","subtype":"error_during_execution","is_error":true}}
"#
    );
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "count to a million")
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_archived_task_leaves_the_list_and_takes_no_messages() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    client.archive(task.id).await.unwrap();

    assert_eq!(client.list_tasks(false).await.unwrap(), []);
    assert!(client.list_tasks(true).await.unwrap()[0].archived);
    let error = client.send_message(task.id, "hello").await.unwrap_err();
    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::Archived),
        "{error:?}"
    );
    client.unarchive(task.id).await.unwrap();
    assert_eq!(client.list_tasks(false).await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_task_list_subscription_sees_new_tasks() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    assert_eq!(list.tasks(), []);

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let event = timeout(PATIENCE, list.next()).await.unwrap().unwrap();
    assert_eq!(event, concierge_client::TaskListEvent::Changed(task));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_task_is_refused_by_name() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let missing = "0190f0e2-6c1e-7b1a-9f00-00000000dead".parse().unwrap();

    let error = client.send_message(missing, "hello").await.unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::UnknownTask),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_on_another_protocol_version_is_told_so_and_let_go() {
    let harness = Harness::start(HANDSHAKE);
    let mut stream = UnixStream::connect(harness.socket()).await.unwrap();

    let hello = Hello {
        protocol: PROTOCOL_VERSION + 1,
        client: "a newer concierge".to_owned(),
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(&mut stream).await.unwrap();

    let Some(HelloReply::Rejected { protocol, reason }) = reply else {
        panic!("expected a rejection, got {reply:?}");
    };
    assert_eq!(protocol, PROTOCOL_VERSION);
    assert!(
        reason.contains(&format!("version {}", PROTOCOL_VERSION + 1)),
        "{reason}"
    );
    let after: Option<Value> = read_message(&mut stream).await.unwrap();
    assert_eq!(after, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_daemon_on_the_same_socket_refuses_to_start() {
    let harness = Harness::start(HANDSHAKE);
    let config = Config::new(
        harness.socket(),
        harness.directory.path().join("other.db"),
        harness.directory.path().join("home"),
        None,
    );

    let error = Daemon::start(config).unwrap_err();

    assert!(
        matches!(error, StartError::Socket(SocketError::InUse(_))),
        "{error:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_claude_a_message_fails_the_task_with_what_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("home")).unwrap();
    let socket = directory.path().join("concierge").join("daemon.sock");
    let config = Config::new(
        &socket,
        directory.path().join("concierge.db"),
        directory.path().join("home"),
        None,
    );
    let daemon = Daemon::start(config).unwrap();
    let client = concierge_client::Client::connect(&socket, "tests")
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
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
        Some(Update::Status { status: TaskStatus::Failed { message } }) if message.contains("Install it")
    ));
    drop(subscription);
    daemon.shutdown().await;
}
