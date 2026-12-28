//! The daemon driven through `concierge-client`, with the fake `claude`
//! from phase 2 playing each scenario.

use crate::support::welcomed;
use crate::support::{daemon_without_claude, is_failed};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::support::{
    Fake, Gate, HANDSHAKE, Harness, PATIENCE, REPLY, answering, eventually, next, sent,
    streamed_text, turn_finished, updates_until,
};
use concierge_client::{
    Answer, AnswerId, Author, ClientError, Entry, EntryKind, FailureKind, Resolution, TaskEvent,
    TaskListEvent, TaskStatus, TurnOutcome, Update,
};
use concierge_core::ApprovalMode;
use concierge_daemon::{Config, Daemon, SocketError, StartError};
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{ClientFrame, PROTOCOL_VERSION, Request, RequestId};
use serde_json::{Value, json};
use tokio::net::UnixStream;
use tokio::time::{sleep, timeout};

/// Reads the message and dies with "boom".
const CRASHES: &str = "<\nstderr boom\nexit 3\n";

fn messages(history: &[Entry]) -> Vec<(Author, &str)> {
    history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { author, text, .. } => Some((*author, text.as_str())),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_streams_a_reply_that_lands_in_history() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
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
    first
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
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
        Update::Entry { entry } if matches!(&entry.kind, EntryKind::Message { author: Author::Claude, text, .. } if text == "Hello")
    )));
}

/// The answers `updates` say started. Returns their ids, in order.
fn answers_started(updates: &[Update]) -> Vec<AnswerId> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::AnswerStarted { answer } => Some(*answer),
            _ => None,
        })
        .collect()
}

/// Whether `entry` is a message of Claude's.
fn is_claudes(entry: &Entry) -> bool {
    matches!(
        entry.kind,
        EntryKind::Message {
            author: Author::Claude,
            ..
        }
    )
}

/// The scenario's lines that start the message `id` and stream `deltas` of it.
/// Returns them.
fn streamed(id: &str, deltas: &[&str]) -> String {
    let event = |event: Value| {
        let line = json!({"type": "stream_event", "event": event, "parent_tool_use_id": null});
        format!("> {line}\n")
    };
    let start = event(json!({"type": "message_start", "message": {"id": id, "content": []}}));
    let deltas = deltas.iter().map(|text| {
        event(json!({
            "type": "content_block_delta",
            "index": 0,
            "delta": {"type": "text_delta", "text": text},
        }))
    });
    std::iter::once(start).chain(deltas).collect()
}

/// The scenario's line that completes the message `id` as `text`. Returns it.
fn said(id: &str, text: &str) -> String {
    let message = json!({"id": id, "content": [{"type": "text", "text": text}]});
    let line = json!({"type": "assistant", "message": message, "parent_tool_use_id": null});
    format!("> {line}\n")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_names_the_answer_being_written() {
    let gate = Gate::new();
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
{}{}{}{}> {{"type":"result","subtype":"success","is_error":false,"result":"Hello"}}
<
"#,
        streamed("m0", &["Cut off"]),
        streamed("m1", &["Hel"]),
        gate.wait(),
        said("m1", "Hello"),
    );
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Ask, "hello").await;
    let updates = updates_until(
        &mut subscription,
        |update| matches!(update, Update::Text { delta } if delta == "Hel"),
    )
    .await;
    let hello = *answers_started(&updates).last().unwrap();

    let writing = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(writing.state().partial.as_deref(), Some("Hel"));
    let named = Answer {
        id: hello,
        entries: Vec::new(),
    };
    assert_eq!(writing.state().answers, [named]);
    gate.open();
    updates_until(&mut subscription, turn_finished).await;

    let after = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(after.state().partial, None);
    assert_eq!(after.state().answers, []);
}

/// How many updates overflow the queue of a client that reads none of them.
const TOO_MANY_TO_QUEUE: usize = 1100;

/// How many answers stream after the one a client that fell behind shows.
const LATER_ANSWERS: usize = 70;

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_fell_behind_learns_what_became_of_its_answer_however_many_followed() {
    let gate = Gate::new();
    let later: String = (0..LATER_ANSWERS)
        .map(|number| {
            let id = format!("later{number}");
            streamed(&id, &["Yes"]) + &said(&id, "Yes")
        })
        .collect();
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
{}{}{}{later}> {{"type":"result","subtype":"success","is_error":false,"result":"Yes"}}
<
"#,
        gate.wait(),
        streamed("m1", &vec!["a"; TOO_MANY_TO_QUEUE]),
        said("m1", &"a".repeat(TOO_MANY_TO_QUEUE)),
    );
    let harness = Harness::start(&scenario);
    let (client, task, mut behind) = sent(&harness, ApprovalMode::Ask, "hello").await;
    let mut list = client.subscribe_task_list().await.unwrap();
    gate.open();
    timeout(PATIENCE, async {
        loop {
            if let TaskListEvent::Changed(changed) = list.next().await.unwrap()
                && changed.id == task.id
                && changed.status == TaskStatus::Idle
            {
                return;
            }
        }
    })
    .await
    .expect("the turn ends in time");

    let mut updates = Vec::new();
    while let TaskEvent::Update(update) = next(&mut behind).await {
        updates.push(update);
    }
    let started = answers_started(&updates);
    let TaskEvent::Resubscribed(state) = next(&mut behind).await else {
        panic!("the subscription comes back");
    };

    assert_eq!(started.len(), 1);
    let history = client
        .history_until(task.id, state.last_entry)
        .await
        .unwrap();
    let first = history
        .iter()
        .find(|entry| is_claudes(entry))
        .expect("the answer has its entry");
    let became = Answer {
        id: started[0],
        entries: vec![first.id],
    };
    assert_eq!(state.answers, [became]);
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_the_next_message_resumes_the_same_claude_session() {
    let mut harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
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
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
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

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, is_failed).await;

    let Some(Update::Status {
        status: TaskStatus::Failed { message },
    }) = updates.last()
    else {
        unreachable!()
    };
    assert_eq!(
        message,
        "Claude stopped. Send a message to start it again. (exit code 3: boom)"
    );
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
    let (task, mut subscription) =
        answering(&client, ApprovalMode::Ask, "count to a million").await;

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
    let error = client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap_err();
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
    assert_eq!(event, TaskListEvent::Changed(task));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_task_is_refused_by_name() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let missing = "0190f0e2-6c1e-7b1a-9f00-00000000dead".parse().unwrap();

    let error = client
        .send_message(missing, "hello", Vec::new())
        .await
        .unwrap_err();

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
    let other = harness.directory.path().join("other");
    // A database there that can't be opened: the socket's lock is checked
    // first, so the store of a daemon already running is never touched.
    std::fs::create_dir_all(other.join("concierge.db")).unwrap();
    let config = Config::new(
        harness.socket(),
        other,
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
    let (daemon, client) = daemon_without_claude(directory.path()).await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, is_failed).await;

    assert!(matches!(
        updates.last(),
        Some(Update::Status { status: TaskStatus::Failed { message } }) if message.starts_with("Install ")
    ));
    drop(subscription);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupt_claude_never_answers_holds_up_no_other_request() {
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"Hel"}}}},"parent_tool_use_id":null}}
"#
    );
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let (task, _subscription) = answering(&client, ApprovalMode::Ask, "hello").await;

    let interrupting = client.interrupt(task.id);
    let listing = async {
        eventually(|| {
            harness
                .stdin()
                .iter()
                .any(|line| line["request"]["subtype"] == "interrupt")
        })
        .await;
        timeout(PATIENCE, client.list_tasks(false)).await
    };
    let listed = tokio::select! {
        interrupted = interrupting => panic!("claude never answers the interrupt, yet {interrupted:?}"),
        listed = listing => listed,
    };

    assert_eq!(listed.expect("the list in time").unwrap().len(), 1);
}

/// Until the daemon stops taking requests: its answers have nowhere
/// to go.
#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_stops_in_time_while_a_client_never_reads() {
    let mut harness = Harness::start(HANDSHAKE);
    let stream = welcomed(&harness, "a client that never reads").await;
    let (_unread, mut requests) = stream.into_split();
    let written = Arc::new(AtomicU64::new(0));
    let writing = tokio::spawn({
        let written = Arc::clone(&written);
        async move {
            for id in 1..=20_000 {
                let frame = ClientFrame {
                    id: RequestId(id),
                    request: Request::ListTasks { archived: false },
                };
                if write_message(&mut requests, &frame).await.is_err() {
                    return;
                }
                written.store(id, Ordering::Relaxed);
            }
        }
    });

    timeout(PATIENCE, async {
        loop {
            let before = written.load(Ordering::Relaxed);
            sleep(Duration::from_millis(500)).await;
            if written.load(Ordering::Relaxed) == before {
                return;
            }
        }
    })
    .await
    .unwrap();
    timeout(Duration::from_secs(10), harness.stop())
        .await
        .expect("the daemon to stop in time");

    writing.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crash_while_a_request_waits_withdraws_it_and_fails_the_task() {
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"control_request","request_id":"perm-1","request":{{"subtype":"can_use_tool","tool_name":"Write","input":{{"file_path":"/home/user/note.txt"}},"tool_use_id":"call-1"}}}}
sleep 1
stderr boom
exit 3
"#
    );
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "write a note", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, is_failed).await;

    let withdrawn = updates
        .iter()
        .position(|update| {
            *update
                == Update::PermissionResolved {
                    request: "perm-1".to_owned(),
                    resolution: Resolution::Withdrawn,
                }
        })
        .expect("the request to be withdrawn");
    let requested = updates
        .iter()
        .position(|update| matches!(update, Update::PermissionRequested { .. }))
        .unwrap();
    assert!(requested < withdrawn, "{updates:?}");
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Failed { .. }
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_sent_while_claude_starts_are_all_answered() {
    let harness = Harness::start(&format!("sleep 1\n{HANDSHAKE}{REPLY}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    let finished = Cell::new(0);
    let updates = updates_until(&mut subscription, |update| {
        if turn_finished(update) {
            finished.set(finished.get() + 1);
        }
        finished.get() == 2
    })
    .await;

    let outcomes: Vec<&Update> = updates.iter().filter(|u| turn_finished(u)).collect();
    assert!(
        outcomes.iter().all(|update| **update
            == Update::TurnFinished {
                outcome: TurnOutcome::Completed
            }),
        "{outcomes:?}"
    );
    let written: Vec<Value> = harness
        .stdin()
        .into_iter()
        .filter(|line| line["type"] == "user")
        .collect();
    assert_eq!(written.len(), 2, "{written:?}");
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_resume_fails_the_task_with_claude_codes_reason() {
    let scenario = format!("{HANDSHAKE}{REPLY}");
    let mut harness = Harness::with(&Fake {
        scenario: &scenario,
        other_account: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    drop(subscription);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let Some(Update::TurnFinished {
        outcome: TurnOutcome::Failed { message },
    }) = updates.last()
    else {
        panic!("{updates:?}");
    };
    assert!(
        message.contains("Failed to resume session: This session was started with another account"),
        "{message}"
    );
    assert!(!message.contains("the other way"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resume_refused_after_a_taken_id_is_the_only_reason_shown() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        other_account: true,
        id_in_use: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let Some(Update::TurnFinished {
        outcome: TurnOutcome::Failed { message },
    }) = updates.last()
    else {
        panic!("{updates:?}");
    };
    assert!(
        message.contains("Failed to resume session: This session was started with another account"),
        "{message}"
    );
    assert!(!message.contains("the other way"), "{message}");
    assert!(!message.contains("already in use"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_claude_cannot_resume_starts_over_under_the_same_id() {
    let scenario = format!("{HANDSHAKE}{REPLY}");
    let mut harness = Harness::with(&Fake {
        scenario: &scenario,
        no_sessions: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    let first = harness.arguments();
    drop(subscription);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    let session = first
        .iter()
        .find(|argument| argument.starts_with("--session-id="))
        .unwrap();
    assert!(
        harness.arguments().contains(session),
        "{:?}",
        harness.arguments()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_after_a_crash_starts_claude_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{CRASHES}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_failed).await;

    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(streamed_text(&updates), "Hello");
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    let written = harness
        .stdin()
        .into_iter()
        .filter(|line| line["type"] == "user")
        .count();
    assert_eq!(written, 2);
}

/// Newest first: the answer came after the archive.
#[tokio::test(flavor = "multi_thread")]
async fn archiving_mid_answer_keeps_what_claude_says_as_it_stops() {
    let scenario = format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"Hel"}}}},"parent_tool_use_id":null}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
> {{"type":"assistant","message":{{"id":"m1","content":[{{"type":"text","text":"Hel"}}]}},"parent_tool_use_id":null}}
> {{"type":"result","subtype":"error_during_execution","is_error":true}}
"#
    );
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let (task, mut subscription) = answering(&client, ApprovalMode::Ask, "hello").await;

    client.archive(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, |update| {
        *update
            == Update::Status {
                status: TaskStatus::Idle,
            }
    })
    .await;

    assert!(updates.contains(&Update::TurnFinished {
        outcome: TurnOutcome::Interrupted
    }));
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let archived = history
        .iter()
        .position(|entry| entry.kind == EntryKind::Archived)
        .unwrap();
    let answer = history
        .iter()
        .position(|entry| {
            matches!(&entry.kind, EntryKind::Message { author: Author::Claude, text, .. } if text == "Hel")
        })
        .expect("Claude's last words in history");
    assert!(answer < archived, "{history:?}");
    let listed = client.list_tasks(true).await.unwrap();
    assert!(listed[0].archived);
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_finds_a_word_from_an_earlier_message_and_names_its_task_and_entry() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "summarise the quarterly invoices", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let hits = client.search("invoices", 10).await.unwrap();

    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].task, task.id);
    let (history, _) = client.attach(task.id).await.unwrap();
    assert!(history.iter().any(|entry| entry.id == hits[0].entry));
    assert!(hits[0].snippet.iter().any(|part| matches!(
        part,
        concierge_client::SnippetPart::Match(word) if word.eq_ignore_ascii_case("invoices")
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_search_for_a_word_nobody_wrote_or_for_nothing_finds_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(client.search("zeppelin", 10).await.unwrap().len(), 0);
    assert_eq!(client.search("", 10).await.unwrap().len(), 0);
    assert_eq!(client.search("   ", 10).await.unwrap().len(), 0);
}
