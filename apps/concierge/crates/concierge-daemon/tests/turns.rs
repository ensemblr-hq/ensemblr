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

use concierge_client::{
    Author, Client, Entry, EntryKind, PermissionAnswer, TaskStatus, TaskSubscription, TurnOutcome,
    Update,
};
use concierge_core::{ApprovalMode, TaskId};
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

#[tokio::test(flavor = "multi_thread")]
async fn an_error_subtype_fails_the_turn_and_one_the_daemon_doesnt_know_completes_it() {
    // Neither result says `is_error`.
    let harness = Harness::start(&format!(
        "{HANDSHAKE}<\n{}<\n{}",
        r#"> {"type":"result","subtype":"error_max_turns","is_error":false,"session_id":"{{session_id}}"}
"#,
        r#"> {"type":"result","subtype":"error_something_new","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    let first = updates_until(&mut subscription, turn_finished).await;
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    let second = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        first.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Failed {
                message: "Claude took as many steps as it may.".to_owned()
            }
        })
    );
    assert_eq!(
        second.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
}

/// A failed Result settles the Task before its Harness exits.
#[tokio::test(flavor = "multi_thread")]
async fn task_actor_keeps_the_settled_status_when_the_harness_exits_after_a_result() {
    let result = r#"> {"type":"result","subtype":"error_max_turns","is_error":true,"session_id":"{{session_id}}"}
"#;
    let harness = Harness::start(&format!("{HANDSHAKE}<\n{result}exit 1\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    let updates = send_and_finish(&client, &mut subscription, task.id, "hello").await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Failed {
                message: "Claude took as many steps as it may.".to_owned(),
            },
        })
    );
    updates_until(&mut subscription, is_idle).await;

    let exit = timeout(
        Duration::from_secs(1),
        updates_until(&mut subscription, failed),
    )
    .await;
    assert!(exit.is_err(), "{exit:?}");
}

/// An idle Harness that exits well after a failed Result reports that it stopped.
#[tokio::test(flavor = "multi_thread")]
async fn task_actor_reports_an_idle_harness_exit_after_the_failed_result_window() {
    let result = r#"> {"type":"result","subtype":"error_max_turns","is_error":true,"session_id":"{{session_id}}"}
"#;
    let harness = Harness::start(&format!("{HANDSHAKE}<\n{result}sleep 6\nexit 1\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    send_and_finish(&client, &mut subscription, task.id, "hello").await;
    updates_until(&mut subscription, is_idle).await;
    let exit = updates_until(&mut subscription, failed).await;
    assert!(matches!(
        exit.last(),
        Some(Update::Status { status: TaskStatus::Failed { message } })
            if message.starts_with("Claude stopped. Send a message to start it again.")
    ));
}

/// Ends the turn, then takes a second to exit without reading what was
/// written meanwhile.
const EXITS_AFTER_A_SECOND: &str = "sleep 1\nexit 0\n";

/// Sends `text` to `task` and returns the updates up to the end of the
/// turn.
async fn send_and_finish(
    client: &Client,
    subscription: &mut TaskSubscription,
    task: TaskId,
    text: &str,
) -> Vec<Update> {
    let sent = client.send_message(task, text, Vec::new()).await;
    assert!(sent.is_ok(), "{sent:?}");
    updates_until(subscription, turn_finished).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_its_claude_exited_without_reading_goes_to_the_next_claude_once() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{EXITS_AFTER_A_SECOND}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    send_and_finish(&client, &mut subscription, task.id, "hello").await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));

    let again = send_and_finish(&client, &mut subscription, task.id, "again").await;

    assert_eq!(
        again.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{again:?}"
    );
    assert_eq!(written(&harness, "again"), 1);
    assert_eq!(harness.started().len(), 2, "{:?}", harness.invocations());
    assert!(harness.invocations()[1].contains("--resume="));
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let sent = history
        .iter()
        .filter(|entry| {
            matches!(
                &entry.kind,
                EntryKind::Message { author: Author::User, text, .. } if text == "again"
            )
        })
        .count();
    assert_eq!(sent, 1, "{history:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_its_claude_read_before_it_crashed_is_not_sent_again() {
    // The second message is read, and so replayed, before `claude` dies.
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}<\nexit 1\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    send_and_finish(&client, &mut subscription, task.id, "hello").await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));

    let again = send_and_finish(&client, &mut subscription, task.id, "again").await;
    let once_more = send_and_finish(&client, &mut subscription, task.id, "once more").await;

    assert!(
        matches!(
            again.last(),
            Some(Update::TurnFinished {
                outcome: TurnOutcome::Failed { .. }
            })
        ),
        "{again:?}"
    );
    assert_eq!(
        once_more.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{once_more:?}"
    );
    assert_eq!(written(&harness, "again"), 1);
    assert_eq!(written(&harness, "once more"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_again_whose_claude_exits_unread_too_fails_the_turn() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{EXITS_AFTER_A_SECOND}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    send_and_finish(&client, &mut subscription, task.id, "hello").await;
    // The next `claude` exits a second after it starts, unread too.
    harness.play(&format!("{HANDSHAKE}{EXITS_AFTER_A_SECOND}"));

    let again = send_and_finish(&client, &mut subscription, task.id, "again").await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    let once_more = send_and_finish(&client, &mut subscription, task.id, "once more").await;

    assert!(
        matches!(
            again.last(),
            Some(Update::TurnFinished {
                outcome: TurnOutcome::Failed { .. }
            })
        ),
        "{again:?}"
    );
    assert_eq!(
        once_more.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{once_more:?}"
    );
    // No `claude` read it: the third got "once more" first.
    assert_eq!(written(&harness, "again"), 0);
    assert_eq!(written(&harness, "once more"), 1);
}

/// Whether the Task failed.
fn failed(update: &Update) -> bool {
    matches!(
        update,
        Update::Status {
            status: TaskStatus::Failed { .. }
        }
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_written_after_the_one_claude_replayed_goes_to_the_next_claude_if_it_exits_unread()
 {
    // Both messages are written before `claude` reads the first; it answers
    // that one and exits without reading the second.
    let harness = Harness::start(&format!(
        "{HANDSHAKE}sleep 2\n{STARTS_ANSWERING}{COMPLETES}{EXITS_AFTER_A_SECOND}"
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    for text in ["first", "second"] {
        let sent = client.send_message(task.id, text, Vec::new()).await;
        assert!(sent.is_ok(), "{sent:?}");
    }
    let first = updates_until(&mut subscription, turn_finished).await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));

    let second = updates_until(&mut subscription, turn_finished).await;

    assert!(!first.iter().any(failed), "{first:?}");
    assert_eq!(
        second.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{second:?}"
    );
    assert_eq!(harness.started().len(), 2, "{:?}", harness.invocations());
    assert!(harness.invocations()[1].contains("--resume="));
    assert_eq!(written(&harness, "first"), 1);
    assert_eq!(written(&harness, "second"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_turn_whose_claude_exits_before_it_read_the_message_does_not_send_it_again()
{
    // `claude` reads the message without replaying it, takes the
    // interrupt, then exits.
    let harness = Harness::start(&format!("{HANDSHAKE}<!\n<\n{ACKNOWLEDGES}exit 0\n"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while written(&harness, "hello") == 0 {
        assert!(Instant::now() < deadline, "{:?}", harness.stdin());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    timeout(PATIENCE, client.interrupt(task.id))
        .await
        .expect("an answer to the interrupt in time")
        .unwrap();
    let ended = updates_until(&mut subscription, turn_finished).await;

    assert!(
        !ended.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{ended:?}"
    );
    assert_eq!(harness.started().len(), 1, "{:?}", harness.invocations());
    assert_eq!(written(&harness, "hello"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_after_a_stop_reaches_the_next_claude_when_the_stopped_one_exits() {
    // `claude` takes the interrupt and exits without ending its turn, a
    // moment after the message sent meanwhile.
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}<\n{ACKNOWLEDGES}sleep 1\nexit 0\n"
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
    harness.play(&format!("{HANDSHAKE}{REPLY}"));

    client
        .send_message(task.id, "are you there?", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    updates_until(&mut subscription, is_idle).await;

    assert_eq!(harness.started().len(), 2, "{:?}", harness.invocations());
    assert_eq!(written(&harness, "are you there?"), 1);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(answered(&history));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_drops_an_unread_message_even_when_the_turn_completes_and_stops_what_claude_runs_after()
 {
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}<!\n<\n{ACKNOWLEDGES}{COMPLETES}\
         > {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n\
         <\n{ACKNOWLEDGES}{COMPLETES}{REPLY}"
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

    client.interrupt(task.id).await.unwrap();
    updates_until(&mut subscription, interrupted).await;
    updates_until(&mut subscription, is_idle).await;
    interrupted_again(&harness).await;
    let after = send_and_finish(&client, &mut subscription, task.id, "third").await;

    assert_eq!(
        after
            .iter()
            .filter(|update| matches!(update, Update::TurnFinished { .. }))
            .collect::<Vec<_>>(),
        [&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }],
        "{after:?}"
    );
    assert_eq!(written(&harness, "second"), 1);
}

/// Waits until `claude` has been written its second interrupt, the one for a
/// run it started by itself.
async fn interrupted_again(harness: &Harness) {
    let deadline = Instant::now() + PATIENCE;
    while interrupts(harness) < 2 {
        assert!(Instant::now() < deadline, "{:#?}", harness.stdin());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Claude Code ends a turn it was interrupted in.
const STOPPED_TURN: &str = r#"> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_an_unasked_run_ends_is_written_once_it_has() {
    let directory = tempfile::tempdir().unwrap();
    let gate = directory.path().join("open");
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}<\n{ACKNOWLEDGES}{STOPPED_TURN}\
         > {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n\
         <\n{ACKNOWLEDGES}\
         run (while [ ! -e '{gate}' ]; do sleep 0.05; done; \
         printf '%s\\n' '{{\"type\":\"result\",\"subtype\":\"error_during_execution\",\"is_error\":true,\"session_id\":\"s\"}}') &\n\
         <\n> {{\"type\":\"assistant\",\"message\":{{\"id\":\"m2\",\"content\":[{{\"type\":\"text\",\"text\":\"Second\"}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n{COMPLETES}",
        gate = gate.display()
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "first", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_text).await;
    client.interrupt(task.id).await.unwrap();
    updates_until(&mut subscription, interrupted).await;
    interrupted_again(&harness).await;

    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    assert_eq!(written(&harness, "second"), 0);
    fs::write(&gate, "").unwrap();
    let after = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        after.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{after:?}"
    );
    assert_eq!(written(&harness, "second"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permission_request_waiting_at_a_stop_cant_be_allowed_afterwards() {
    let directory = tempfile::tempdir().unwrap();
    let gate = directory.path().join("open");
    let harness = Harness::start(&format!(
        "{HANDSHAKE}{STARTS_ANSWERING}\
         > {{\"type\":\"control_request\",\"request_id\":\"perm-1\",\"request\":{{\"subtype\":\"can_use_tool\",\"tool_name\":\"Write\",\"input\":{{\"file_path\":\"/tmp/made.txt\",\"content\":\"made\"}},\"tool_use_id\":\"toolu_w\"}}}}\n\
         <\n{ACKNOWLEDGES}<\nrun while [ ! -e '{gate}' ]; do sleep 0.05; done\n{STOPPED_TURN}",
        gate = gate.display()
    ));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Make a file", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    client.interrupt(task.id).await.unwrap();

    let allowed = client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await;
    fs::write(&gate, "").unwrap();
    updates_until(&mut subscription, interrupted).await;

    assert!(allowed.is_err(), "{allowed:?}");
    let behaviours: Vec<String> = harness
        .stdin()
        .iter()
        .filter(|line| line["response"]["request_id"] == "perm-1")
        .map(|line| line["response"]["response"]["behavior"].to_string())
        .collect();
    assert_eq!(behaviours, ["\"deny\""]);
}

/// How many interrupts the daemon has written to `claude`.
fn interrupts(harness: &Harness) -> usize {
    harness
        .stdin()
        .iter()
        .filter(|line| line["request"]["subtype"] == "interrupt")
        .count()
}

/// Kills the `claude` that plays it first, and only that one.
const KILLED_THE_FIRST_TIME: &str = "run [ -e \"$FAKE_CLAUDE_STDIN.once\" ] || { : >\"$FAKE_CLAUDE_STDIN.once\"; kill -KILL $PPID; }\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_message_for_a_claude_that_exited_as_it_started_goes_to_the_next_claude() {
    // The first `claude` is killed as soon as it has started, so the
    // message that waited for it finds it gone; the next one answers.
    let harness = Harness::start(&format!("{HANDSHAKE}{KILLED_THE_FIRST_TIME}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    let turn = send_and_finish(&client, &mut subscription, task.id, "hello").await;

    assert_eq!(
        turn.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{turn:?}"
    );
    assert_eq!(harness.started().len(), 2, "{:?}", harness.invocations());
    assert_eq!(written(&harness, "hello"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_the_next_claude_starts_goes_to_it_after_the_ones_sent_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{EXITS_AFTER_A_SECOND}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    send_and_finish(&client, &mut subscription, task.id, "hello").await;
    // The next `claude` takes a few seconds to start.
    harness.play(&format!("sleep 3\n{HANDSHAKE}<\n{REPLY}"));
    let sent = client.send_message(task.id, "again", Vec::new()).await;
    assert!(sent.is_ok(), "{sent:?}");
    let deadline = Instant::now() + PATIENCE;
    while harness.started().len() < 2 {
        assert!(Instant::now() < deadline, "{:?}", harness.invocations());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let later = send_and_finish(&client, &mut subscription, task.id, "later").await;
    let after = updates_until(&mut subscription, is_idle).await;

    assert_eq!(
        later.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{later:?}"
    );
    assert!(!after.iter().any(failed), "{after:?}");
    let messages: Vec<String> = harness
        .stdin()
        .iter()
        .filter(|line| line["type"] == "user")
        .map(ToString::to_string)
        .collect();
    let again = messages.iter().position(|line| line.contains("again"));
    let later = messages.iter().position(|line| line.contains("later"));
    assert!(again.is_some() && again < later, "{messages:?}");
    assert_eq!(written(&harness, "again"), 1);
    assert_eq!(written(&harness, "later"), 1);
}
