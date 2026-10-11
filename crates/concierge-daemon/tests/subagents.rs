//! Subagents driven through `concierge-client`: the fake `claude` plays
//! what Claude Code 2.1.296 sends for Subagents it starts in the
//! background (`concierge-claude`'s `subagents.jsonl` recording), and the
//! Task's history, status and Stop have to follow them.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{Entry, EntryKind, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use serde_json::Value;
use support::{HANDSHAKE, Harness, updates_until};

/// The `Agent` call `call`, made by Claude, with a description.
fn agent_call(call: &str, description: &str) -> String {
    format!(
        r#"> {{"type":"assistant","message":{{"id":"m-{call}","content":[{{"type":"tool_use","id":"{call}","name":"Agent","input":{{"description":"{description}","subagent_type":"general-purpose","prompt":"Do it"}}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}
"#
    )
}

/// Claude Code says it started the Subagent of `call` under `id`.
fn started(id: &str, call: &str) -> String {
    format!(
        r#"> {{"type":"system","subtype":"task_started","task_id":"{id}","tool_use_id":"{call}","description":"Read","subagent_type":"general-purpose","task_type":"local_agent","session_id":"{{{{session_id}}}}"}}
"#
    )
}

/// The result of `call` that only says its Subagent went on in the
/// background.
fn launched(call: &str, id: &str) -> String {
    format!(
        r#"> {{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{call}","content":[{{"type":"text","text":"Async agent launched successfully.\nagentId: {id}"}}]}}]}},"tool_use_result":{{"isAsync":true,"status":"async_launched","agentId":"{id}"}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}
"#
    )
}

/// The Subagent of `parent` reads a file and says what it holds.
fn subagent_reads(parent: &str, call: &str, says: &str) -> String {
    format!(
        r#"> {{"type":"assistant","message":{{"id":"m-{call}","content":[{{"type":"tool_use","id":"{call}","name":"Read","input":{{"file_path":"/tmp/a.txt"}}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":"{parent}"}}
> {{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","tool_use_id":"{call}","content":"{says}"}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":"{parent}"}}
> {{"type":"assistant","message":{{"id":"m-{call}-said","content":[{{"type":"text","text":"It says {says}"}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":"{parent}"}}
"#
    )
}

/// Claude Code says the Subagent `id` of `call` ended with `status`.
fn ended(id: &str, call: &str, status: &str, summary: &str) -> String {
    format!(
        r#"> {{"type":"system","subtype":"task_notification","task_id":"{id}","tool_use_id":"{call}","status":"{status}","summary":"{summary}","session_id":"{{{{session_id}}}}"}}
"#
    )
}

/// A whole turn Claude Code starts by itself: Claude says `text`.
fn turn_saying(text: &str) -> String {
    format!(
        r#"> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"assistant","message":{{"id":"m-{text}","content":[{{"type":"text","text":"{text}"}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}
> {{"type":"result","subtype":"success","is_error":false,"result":"{text}","session_id":"{{{{session_id}}}}"}}
"#
    )
}

/// The user's message, and the start of the turn it begins.
const MESSAGE: &str =
    "<\n> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// Claude says it started them, and its turn ends.
const STARTED_THEM: &str = r#"> {"type":"assistant","message":{"id":"m-started","content":[{"type":"text","text":"started"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"started","session_id":"{{session_id}}"}
"#;

/// Two Subagents start at once and run on after Claude's turn ends; the
/// first ends, Claude Code starts a turn to say so, then the second does.
fn two_in_parallel() -> String {
    [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Read alpha"),
        agent_call("toolu_b", "Read beta"),
        started("a1", "toolu_a"),
        started("a2", "toolu_b"),
        launched("toolu_a", "a1"),
        launched("toolu_b", "a2"),
        STARTED_THEM.to_owned(),
        subagent_reads("toolu_a", "toolu_ra", "alpha"),
        ended("a1", "toolu_a", "completed", "It says alpha"),
        turn_saying("Alpha is done"),
        subagent_reads("toolu_b", "toolu_rb", "beta"),
        ended("a2", "toolu_b", "completed", "It says beta"),
        turn_saying("Both are done"),
    ]
    .concat()
}

/// The Subagents each `SubagentsChanged` among `updates` said run.
fn running(updates: &[Update]) -> Vec<Vec<String>> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::SubagentsChanged { running } => Some(running.clone()),
            _ => None,
        })
        .collect()
}

/// Every update up to the `n`th end of a turn.
fn nth_turn_finished(n: usize) -> impl Fn(&Update) -> bool {
    let seen = std::cell::Cell::new(0);
    move |update| {
        if matches!(update, Update::TurnFinished { .. }) {
            seen.set(seen.get() + 1);
        }
        seen.get() == n
    }
}

/// The calls among `entries`, and the Subagent each is part of.
fn calls(entries: &[Entry]) -> Vec<(String, Option<String>)> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::ToolCall { call, .. } => Some((call.clone(), entry.subagent.clone())),
            _ => None,
        })
        .collect()
}

/// The result of `call` among `entries`.
fn result_of<'a>(entries: &'a [Entry], call: &str) -> Option<&'a Entry> {
    entries.iter().find(
        |entry| matches!(&entry.kind, EntryKind::ToolResult { call: answered, .. } if answered == call),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn subagents_run_beside_the_turn_keep_the_task_at_work_and_end_with_their_answers() {
    let scenario = two_in_parallel();
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Read both files", Vec::new())
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, nth_turn_finished(3)).await;

    assert_eq!(
        running(&updates),
        [
            vec!["toolu_a".to_owned()],
            vec!["toolu_a".to_owned(), "toolu_b".to_owned()],
            vec!["toolu_b".to_owned()],
            Vec::new(),
        ]
    );
    // Working from the message until the second Subagent ended: the first
    // turn's end doesn't make the Task idle while they run.
    let statuses: Vec<&TaskStatus> = updates
        .iter()
        .filter_map(|update| match update {
            Update::Status { status } => Some(status),
            _ => None,
        })
        .collect();
    let first_idle = updates
        .iter()
        .position(|update| {
            matches!(
                update,
                Update::Status {
                    status: TaskStatus::Idle
                }
            )
        })
        .unwrap();
    let last_ended = updates
        .iter()
        .rposition(
            |update| matches!(update, Update::SubagentsChanged { running } if running.is_empty()),
        )
        .unwrap();
    assert!(first_idle > last_ended, "{updates:#?}");
    assert_eq!(statuses.first(), Some(&&TaskStatus::Working));
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_steps_are_in_history_under_its_call_and_its_answer_is_the_calls_result() {
    let scenario = two_in_parallel();
    let mut harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Read both files", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, nth_turn_finished(3)).await;
    drop(subscription);
    drop(client);

    // Read from the store by a daemon that started again.
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let entries = client.history(task.id, None, 500).await.unwrap().entries;
    let entries: Vec<Entry> = entries.into_iter().rev().collect();

    assert_eq!(
        calls(&entries),
        [
            ("toolu_a".to_owned(), None),
            ("toolu_b".to_owned(), None),
            ("toolu_ra".to_owned(), Some("toolu_a".to_owned())),
            ("toolu_rb".to_owned(), Some("toolu_b".to_owned())),
        ]
    );
    let read = result_of(&entries, "toolu_ra").unwrap();
    assert_eq!(read.subagent.as_deref(), Some("toolu_a"));
    let said = entries
        .iter()
        .find(|entry| matches!(&entry.kind, EntryKind::Message { text, .. } if text == "It says alpha"))
        .unwrap();
    assert_eq!(said.subagent.as_deref(), Some("toolu_a"));
    for (call, answer) in [("toolu_a", "It says alpha"), ("toolu_b", "It says beta")] {
        let result = result_of(&entries, call).unwrap();
        assert_eq!(result.subagent, None);
        assert!(
            matches!(&result.kind, EntryKind::ToolResult { output, failed: false, .. } if output == answer),
            "{result:?}"
        );
    }
    // The launch notice Claude Code says not to show stays out.
    assert!(!entries.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::ToolResult { output, .. } if output.contains("Async agent launched")
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_is_started_so_that_it_forwards_what_subagents_write() {
    let harness = Harness::start(&format!("{HANDSHAKE}{MESSAGE}{STARTED_THEM}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    assert!(
        harness
            .arguments()
            .contains(&"--forward-subagent-text".to_owned()),
        "{:?}",
        harness.arguments()
    );
}

/// One Subagent runs on after the turn; then the fake reads one request,
/// answers it, and plays `after`.
fn one_left_running(after: &str) -> String {
    [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Slow one"),
        started("a1", "toolu_a"),
        launched("toolu_a", "a1"),
        STARTED_THEM.to_owned(),
        "<\n".to_owned(),
        r#"> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#
        .to_owned(),
        after.to_owned(),
    ]
    .concat()
}

/// The requests that stop something among what the daemon wrote to
/// `claude`.
fn stop_requests(stdin: &[Value]) -> Vec<Value> {
    stdin
        .iter()
        .filter(|line| line["type"] == "control_request")
        .map(|line| line["request"].clone())
        .filter(|request| request["subtype"] == "stop_task" || request["subtype"] == "interrupt")
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_stops_a_subagent_that_runs_after_the_turn_and_it_ends_without_a_result() {
    let scenario = one_left_running(&ended("a1", "toolu_a", "stopped", "Slow one"));
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Take your time", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Idle
            }
        )
    })
    .await;

    assert_eq!(running(&updates), [Vec::<String>::new()]);
    assert_eq!(
        stop_requests(&harness.stdin()),
        [serde_json::json!({"subtype": "stop_task", "task_id": "a1"})]
    );
    let entries = client.history(task.id, None, 500).await.unwrap().entries;
    assert!(result_of(&entries, "toolu_a").is_none(), "{entries:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_that_doesnt_stop_stops_with_its_claude() {
    let scenario = one_left_running("");
    let harness = Harness::start(&scenario);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Take your time", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Idle
            }
        )
    })
    .await;

    assert_eq!(running(&updates), [Vec::<String>::new()]);
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }
    )));
    // Stopped, so the next message starts it again.
    let tasks = client.list_tasks(false).await.unwrap();
    assert_eq!(tasks[0].status, TaskStatus::Idle);
}
