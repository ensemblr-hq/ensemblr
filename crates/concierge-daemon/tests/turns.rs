//! How the daemon follows Claude's turns when messages arrive while one
//! runs, and an interrupt that doesn't end the turn, driven through
//! `concierge-client` with the fake `claude` from phase 2.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::time::Duration;

use concierge_client::{Author, Entry, EntryKind, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use support::{HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{Instant, timeout};

/// The start of a turn: Claude takes a message and starts answering.
const STARTS_ANSWERING: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// Claude Code takes an interrupt.
const ACKNOWLEDGES: &str = r#"> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"still_queued":[]}}}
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

/// Whether the process is gone. A killed process that nobody has reaped yet
/// is a zombie, which counts as gone.
fn ended(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| {
        stat.rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('Z'))
    })
}

fn interrupted(update: &Update) -> bool {
    *update
        == Update::TurnFinished {
            outcome: TurnOutcome::Interrupted,
        }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupt_claude_never_acknowledges_stops_claude_and_ends_the_turn() {
    let harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    let answer = timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time");
    let updates = updates_until(&mut subscription, is_idle).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert!(updates.iter().any(interrupted), "{updates:?}");
    assert!(
        harness
            .stdin()
            .iter()
            .any(|line| line["request"]["subtype"] == "interrupt")
    );
    assert!(harness.started().iter().all(|&pid| ended(pid)));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_acknowledged_interrupt_whose_turn_never_ends_stops_claude_and_the_next_message_resumes()
{
    // Claude Code takes the interrupt, as it does when it runs no turn,
    // and no result follows.
    let harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}<\n{ACKNOWLEDGES}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;

    let asked = Instant::now();
    let answer = timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time");
    let updates = updates_until(&mut subscription, is_idle).await;
    let stopped_after = asked.elapsed();
    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    client
        .send_message(task.id, "again", Vec::new())
        .await
        .unwrap();
    let next_turn = updates_until(&mut subscription, turn_finished).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert!(updates.iter().any(interrupted), "{updates:?}");
    assert!(stopped_after < Duration::from_secs(15), "{stopped_after:?}");
    let started = harness.started();
    assert_eq!(started.len(), 2, "{:?}", harness.invocations());
    assert!(ended(started[0]));
    assert!(harness.invocations()[1].contains("--resume="));
    assert!(
        next_turn.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{next_turn:?}"
    );
}

/// The end of a turn Claude Code was interrupted in.
const INTERRUPTED: &str = r#"> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#;

/// How many messages `text` the daemon wrote to any `claude`.
fn written(harness: &Harness, text: &str) -> usize {
    harness
        .stdin()
        .iter()
        .filter(|line| line["type"] == "user" && line.to_string().contains(text))
        .count()
}

/// Whether Claude's answer "Hello" is in `history`.
fn answered(history: &[Entry]) -> bool {
    history.iter().any(|entry| {
        matches!(
            &entry.kind,
            EntryKind::Message { author: Author::Claude, text, .. } if text == "Hello"
        )
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_an_interrupted_turn_never_ends_goes_to_the_claude_that_replaces_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{STARTS_ANSWERING}<\n{ACKNOWLEDGES}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time")
        .unwrap();
    harness.play(&format!("{HANDSHAKE}{REPLY}"));

    client
        .send_message(task.id, "are you there?", Vec::new())
        .await
        .unwrap();
    let stopped = updates_until(&mut subscription, turn_finished).await;
    let next_turn = updates_until(&mut subscription, turn_finished).await;
    let after = updates_until(&mut subscription, is_idle).await;

    assert!(stopped.iter().any(interrupted), "{stopped:?}");
    assert!(!next_turn.iter().any(is_idle), "{next_turn:?}");
    assert!(
        next_turn.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{next_turn:?}"
    );
    assert_eq!(
        after,
        [Update::Status {
            status: TaskStatus::Idle
        }]
    );
    let started = harness.started();
    assert_eq!(started.len(), 2, "{:?}", harness.invocations());
    assert!(harness.invocations()[1].contains("--resume="));
    assert_eq!(written(&harness, "are you there?"), 1);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(answered(&history));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_an_interrupted_turn_winds_down_goes_to_the_same_claude_once_it_ends()
{
    // The interrupted turn ends a moment after the interrupt, and Claude
    // then answers the message sent meanwhile.
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}<\n{ACKNOWLEDGES}sleep 1\n{INTERRUPTED}{REPLY}"
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time")
        .unwrap();

    client
        .send_message(task.id, "are you there?", Vec::new())
        .await
        .unwrap();
    let stopped = updates_until(&mut subscription, turn_finished).await;
    let next_turn = updates_until(&mut subscription, turn_finished).await;
    updates_until(&mut subscription, is_idle).await;

    assert!(stopped.iter().any(interrupted), "{stopped:?}");
    assert!(!next_turn.iter().any(is_idle), "{next_turn:?}");
    assert!(
        next_turn.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{next_turn:?}"
    );
    assert_eq!(harness.started().len(), 1, "{:?}", harness.invocations());
    assert_eq!(written(&harness, "are you there?"), 1);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(answered(&history));
}
