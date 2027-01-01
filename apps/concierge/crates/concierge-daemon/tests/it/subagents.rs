//! Subagents driven through `concierge-client`: the fake `claude` plays
//! what Claude Code 2.1.296 sends for Subagents it starts in the
//! background (`ensemblr-claude`'s `subagents.jsonl` recording), and the
//! Task's history, status and Stop have to follow them.

use crate::support;
use crate::support::server::{Network, Server, open};
use crate::support::{HANDSHAKE, Harness, answering, sent, updates_until, wait_for_file};
use concierge_client::{Entry, EntryKind, PermissionAnswer, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use serde_json::Value;

/// The `Agent` call `call`, made by Claude, with a description.
pub(crate) fn agent_call(call: &str, description: &str) -> String {
    format!(
        r#"> {{"type":"assistant","message":{{"id":"m-{call}","content":[{{"type":"tool_use","id":"{call}","name":"Agent","input":{{"description":"{description}","subagent_type":"general-purpose","prompt":"Do it"}}}}]}},"session_id":"{{{{session_id}}}}","parent_tool_use_id":null}}
"#
    )
}

/// Claude Code says it started the Subagent of `call` under `id`.
pub(crate) fn started(id: &str, call: &str) -> String {
    format!(
        r#"> {{"type":"system","subtype":"task_started","task_id":"{id}","tool_use_id":"{call}","description":"Read","subagent_type":"general-purpose","task_type":"local_agent","session_id":"{{{{session_id}}}}"}}
"#
    )
}

/// The result of `call` that only says its Subagent went on in the
/// background.
pub(crate) fn launched(call: &str, id: &str) -> String {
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
pub(crate) fn ended(id: &str, call: &str, status: &str, summary: &str) -> String {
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

/// Claude Code takes the request just read.
const ACKNOWLEDGED: &str = r#"> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads a message, then Claude says `text` and ends the turn, with no
/// `init` first: as it does for one it reads while a run goes on.
fn turn_saying_after_a_message(text: &str) -> String {
    format!(
        r#"<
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

/// Two Subagents start at once and run on after Claude's turn ends. Both
/// end, then Claude Code starts a turn for each report, in the order
/// `subagents.jsonl` recorded.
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
        subagent_reads("toolu_b", "toolu_rb", "beta"),
        ended("a1", "toolu_a", "completed", "It says alpha"),
        ended("a2", "toolu_b", "completed", "It says beta"),
        turn_saying("Alpha is done"),
        turn_saying("Both are done"),
    ]
    .concat()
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
        ACKNOWLEDGED.to_owned(),
        after.to_owned(),
    ]
    .concat()
}

/// The calls of the Subagents that run after each change of them among
/// `updates`. One that only made a Subagent stoppable is left out.
fn running(updates: &[Update]) -> Vec<Vec<String>> {
    let mut changes: Vec<Vec<String>> = updates
        .iter()
        .filter_map(|update| match update {
            Update::SubagentsChanged { running } => {
                Some(running.iter().map(|each| each.call.clone()).collect())
            }
            _ => None,
        })
        .collect();
    changes.dedup();
    changes
}

/// The statuses among `updates`, in order.
fn statuses(updates: &[Update]) -> Vec<&TaskStatus> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Status { status } => Some(status),
            _ => None,
        })
        .collect()
}

/// Whether `update` says the Task went idle.
fn idle(update: &Update) -> bool {
    matches!(
        update,
        Update::Status {
            status: TaskStatus::Idle
        }
    )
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

/// Waits until the daemon has written `claude` at least `count` of the
/// requests that stop something, printing what it wrote if it doesn't in
/// time.
async fn until_stop_requests(harness: &Harness, count: usize) {
    let deadline = std::time::Instant::now() + support::PATIENCE;
    while stop_requests(&harness.stdin()).len() < count {
        assert!(
            std::time::Instant::now() < deadline,
            "{:#?}",
            harness.stdin()
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// The user messages among what the daemon wrote to `claude`.
fn user_messages(stdin: &[Value]) -> Vec<Value> {
    stdin
        .iter()
        .filter(|line| line["type"] == "user")
        .map(|line| line["message"]["content"][0]["text"].clone())
        .collect()
}

/// Neither the first turn's end nor the Subagents' end makes the Task
/// idle: the turns Claude Code starts for their reports are still to
/// come.
#[tokio::test(flavor = "multi_thread")]
async fn subagents_keep_the_task_at_work_until_claude_has_been_handed_every_report() {
    let harness = Harness::start(&two_in_parallel());
    let (_client, _task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Read both files").await;

    let updates = updates_until(&mut subscription, idle).await;

    assert_eq!(
        running(&updates),
        [
            vec!["toolu_a".to_owned()],
            vec!["toolu_a".to_owned(), "toolu_b".to_owned()],
            vec!["toolu_b".to_owned()],
            Vec::new(),
        ]
    );
    let turns: Vec<&TurnOutcome> = updates
        .iter()
        .filter_map(|update| match update {
            Update::TurnFinished { outcome } => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(turns, [&TurnOutcome::Completed; 3], "{updates:#?}");
    assert_eq!(
        statuses(&updates),
        [&TaskStatus::Working, &TaskStatus::Idle]
    );
}

/// Read from the store by a daemon that started again.
///
/// The launch notice Claude Code says not to show stays out.
#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_steps_are_in_history_under_its_call_and_its_answer_is_the_calls_result() {
    let mut harness = Harness::start(&two_in_parallel());
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Read both files").await;
    updates_until(&mut subscription, idle).await;
    drop(subscription);
    drop(client);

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
    assert!(!entries.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::ToolResult { output, .. } if output.contains("Async agent launched")
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_is_started_so_that_it_forwards_what_subagents_write() {
    let harness = Harness::start(&format!("{HANDSHAKE}{MESSAGE}{STARTED_THEM}"));
    let (_client, _task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Hi").await;
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    assert!(
        harness
            .arguments()
            .contains(&"--forward-subagent-text".to_owned()),
        "{:?}",
        harness.arguments()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_stops_a_subagent_that_runs_after_the_turn_and_the_run_for_its_report() {
    let scenario = one_left_running(
        &[
            ended("a1", "toolu_a", "stopped", "Slow one"),
            r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"assistant","message":{"id":"m-late","content":[{"type":"text","text":"It was stopped"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#
            .to_owned(),
        ]
        .concat(),
    );
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, idle).await;

    assert_eq!(running(&updates), [Vec::<String>::new()]);
    until_stop_requests(&harness, 2).await;
    assert_eq!(
        stop_requests(&harness.stdin()),
        [
            serde_json::json!({"subtype": "stop_task", "task_id": "a1"}),
            serde_json::json!({"subtype": "interrupt"}),
        ]
    );
    let entries = client.history(task.id, None, 500).await.unwrap().entries;
    assert!(result_of(&entries, "toolu_a").is_none(), "{entries:#?}");
    assert!(
        !format!("{entries:?}").contains("It was stopped"),
        "{entries:#?}"
    );
}

/// The server hangs after the first turn, so the next message's turn is
/// prepared and never starts.
#[tokio::test(flavor = "multi_thread")]
async fn stop_while_a_turn_is_prepared_stops_the_subagent_that_runs_on() {
    let server = Server::start(open()).await;
    let network = Network::to(&server).await;
    let harness = Harness::start(&one_left_running(""));
    let client = harness.client().await;
    server
        .sign_in_at(&client, network.address(), "ada@example.com")
        .await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Take your time", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, nth_turn_finished(1)).await;
    network.stall();

    let (sent, stopped) = tokio::join!(
        client.send_message(task.id, "written while the server hangs", Vec::new()),
        client.interrupt(task.id),
    );

    stopped.unwrap();
    let refused = sent.unwrap_err();
    assert!(
        refused.to_string().contains("before it started"),
        "{refused}"
    );
    until_stop_requests(&harness, 1).await;
    assert_eq!(
        stop_requests(&harness.stdin()),
        [serde_json::json!({"subtype": "stop_task", "task_id": "a1"})]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_during_a_turn_stops_the_subagents_a_newer_claude_would_leave_running() {
    let scenario = [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Slow one"),
        started("a1", "toolu_a"),
        launched("toolu_a", "a1"),
        r#"> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"waiting"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#
        .to_owned(),
        "<\n".to_owned(),
        ACKNOWLEDGED.to_owned(),
        "<\n".to_owned(),
        ACKNOWLEDGED.to_owned(),
        ended("a1", "toolu_a", "stopped", "Slow one"),
        r#"> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#
        .to_owned(),
    ]
    .concat();
    let harness = Harness::with(&support::Fake {
        scenario: &scenario,
        version: Some("2.1.332"),
        ..support::Fake::default()
    });
    let client = harness.client().await;
    let (task, mut subscription) = answering(&client, ApprovalMode::Auto, "Take your time").await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, idle).await;

    assert_eq!(
        stop_requests(&harness.stdin()),
        [
            serde_json::json!({"subtype": "interrupt"}),
            serde_json::json!({"subtype": "stop_task", "task_id": "a1"}),
        ]
    );
    assert_eq!(running(&updates), [Vec::<String>::new()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_held_for_an_unasked_run_waits_for_its_result_when_the_last_subagent_ends_first()
{
    let directory = tempfile::tempdir().unwrap();
    let ended_second = directory.path().join("second");
    let ended_run = directory.path().join("run");
    let notification = r#"{"type":"system","subtype":"task_notification","task_id":"a2","tool_use_id":"toolu_b","status":"stopped","summary":"Slow two","session_id":"s"}"#;
    let result =
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"s"}"#;
    let scenario = [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Slow one"),
        agent_call("toolu_b", "Slow two"),
        started("a1", "toolu_a"),
        started("a2", "toolu_b"),
        launched("toolu_a", "a1"),
        launched("toolu_b", "a2"),
        STARTED_THEM.to_owned(),
        "<\n".to_owned(),
        ACKNOWLEDGED.to_owned(),
        "<\n".to_owned(),
        ACKNOWLEDGED.to_owned(),
        ended("a1", "toolu_a", "stopped", "Slow one"),
        r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
<
"#
        .to_owned(),
        ACKNOWLEDGED.to_owned(),
        format!(
            "run ({}; printf '%s\\n' '{notification}'; \
             {}; printf '%s\\n' '{result}') &\n",
            wait_for_file(&ended_second),
            wait_for_file(&ended_run)
        ),
        turn_saying_after_a_message("Second"),
    ]
    .concat();
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(&mut subscription, nth_turn_finished(1)).await;
    client.interrupt(task.id).await.unwrap();
    until_stop_requests(&harness, 3).await;

    client
        .send_message(task.id, "second message", Vec::new())
        .await
        .unwrap();
    std::fs::write(&ended_second, "").unwrap();
    updates_until(
        &mut subscription,
        |update| matches!(update, Update::SubagentsChanged { running } if running.is_empty()),
    )
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let written_early = user_messages(&harness.stdin()).len();
    std::fs::write(&ended_run, "").unwrap();
    let after = updates_until(&mut subscription, nth_turn_finished(1)).await;

    assert_eq!(written_early, 1, "{:#?}", harness.stdin());
    assert_eq!(user_messages(&harness.stdin()).len(), 2);
    assert_eq!(
        after.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{after:?}"
    );
}

/// Stopped, so the next message starts it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_that_doesnt_stop_stops_with_its_claude() {
    let harness = Harness::start(&one_left_running(""));
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, idle).await;

    assert_eq!(running(&updates), [Vec::<String>::new()]);
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }
    )));
    let tasks = client.list_tasks(false).await.unwrap();
    assert_eq!(tasks[0].status, TaskStatus::Idle);
}

/// Held while the Subagent stops, so a `claude` stopped for it can't
/// take the message down too.
///
/// The turn that hands Claude the report, then the one for "Next".
#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_subagents_stop_waits_until_they_have() {
    let scenario = one_left_running(
        &[
            "sleep 1\n".to_owned(),
            ended("a1", "toolu_a", "stopped", "Slow one"),
            turn_saying("It was stopped"),
            MESSAGE.to_owned(),
            turn_saying("Next one"),
        ]
        .concat(),
    );
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(&mut subscription, nth_turn_finished(1)).await;

    client.interrupt(task.id).await.unwrap();
    client
        .send_message(task.id, "Next", Vec::new())
        .await
        .unwrap();

    assert_eq!(user_messages(&harness.stdin()), ["Take your time"]);
    updates_until(&mut subscription, nth_turn_finished(2)).await;
    assert_eq!(user_messages(&harness.stdin()), ["Take your time", "Next"]);
}

/// Still waiting once Claude's turn is over, as Claude Code still is.
#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_permission_request_outlives_claudes_turn_and_its_answer_reaches_it() {
    let scenario = [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Make a file"),
        started("a1", "toolu_a"),
        r#"> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/tmp/made.txt","content":"made"},"tool_use_id":"toolu_w","agent_id":"a1"}}
"#
        .to_owned(),
        launched("toolu_a", "a1"),
        STARTED_THEM.to_owned(),
        "<\n".to_owned(),
        ended("a1", "toolu_a", "completed", "Made it"),
        turn_saying("It made the file"),
    ]
    .concat();
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Ask, "Make a file").await;

    let first = updates_until(&mut subscription, nth_turn_finished(1)).await;

    let prompt = first.iter().find_map(|update| match update {
        Update::PermissionRequested { prompt } if prompt.request == "perm-1" => Some(prompt),
        _ => None,
    });
    let agent = prompt.unwrap().agent.as_ref().unwrap();
    assert_eq!(agent.call, "toolu_a");
    assert_eq!(agent.description.as_deref(), Some("Make a file"));
    assert_eq!(agent.harness, concierge_core::Harness::ClaudeCode);
    let tasks = client.list_tasks(false).await.unwrap();
    assert_eq!(tasks[0].status, TaskStatus::AwaitingApproval);
    client
        .answer_permission(task.id, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    let rest = updates_until(&mut subscription, idle).await;
    assert!(
        !first
            .iter()
            .chain(&rest)
            .any(|update| matches!(update, Update::PermissionResolved { resolution, .. } if *resolution != concierge_client::Resolution::Allowed)),
        "{first:#?}{rest:#?}"
    );
    let answered = harness
        .stdin()
        .into_iter()
        .any(|line| line["response"]["request_id"] == "perm-1");
    assert!(answered, "{:#?}", harness.stdin());
}

/// The turn goes on until the interrupt.
///
/// Interrupting the turn stops its Subagents; nothing else is sent, and
/// a report the user stopped doesn't keep the Task at work.
#[tokio::test(flavor = "multi_thread")]
async fn stop_during_a_turn_interrupts_it_and_its_subagents_without_waiting_for_reports() {
    let scenario = [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Slow one"),
        started("a1", "toolu_a"),
        launched("toolu_a", "a1"),
        "<\n".to_owned(),
        ACKNOWLEDGED.to_owned(),
        ended("a1", "toolu_a", "stopped", "Slow one"),
        r#"> {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"{{session_id}}"}
"#
        .to_owned(),
    ]
    .concat();
    let harness = Harness::start(&scenario);
    let (client, task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(&mut subscription, |update| {
        matches!(update, Update::SubagentsChanged { running }
            if running.iter().any(|each| each.stoppable))
    })
    .await;

    let stopped = std::time::Instant::now();
    client.interrupt(task.id).await.unwrap();
    let updates = updates_until(&mut subscription, idle).await;

    assert!(stopped.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(
        stop_requests(&harness.stdin()),
        [serde_json::json!({"subtype": "interrupt"})]
    );
    assert_eq!(running(&updates), [Vec::<String>::new()]);
    assert!(updates.iter().any(|update| matches!(
        update,
        Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }
    )));
}

/// The Subagent ends by itself after the turn, and Claude Code never
/// starts the turn for its report.
#[tokio::test(flavor = "multi_thread")]
async fn a_report_whose_turn_never_comes_stops_holding_the_task_at_work() {
    let scenario = [
        HANDSHAKE.to_owned(),
        MESSAGE.to_owned(),
        agent_call("toolu_a", "Slow one"),
        started("a1", "toolu_a"),
        launched("toolu_a", "a1"),
        STARTED_THEM.to_owned(),
        ended("a1", "toolu_a", "completed", "Done"),
    ]
    .concat();
    let harness = Harness::start(&scenario);
    let (_client, _task, mut subscription) =
        sent(&harness, ApprovalMode::Auto, "Take your time").await;
    updates_until(
        &mut subscription,
        |update| matches!(update, Update::SubagentsChanged { running } if running.is_empty()),
    )
    .await;
    let ended_at = std::time::Instant::now();

    updates_until(&mut subscription, idle).await;

    assert!(
        ended_at.elapsed() >= std::time::Duration::from_secs(5),
        "went idle {:?} after the Subagent ended",
        ended_at.elapsed()
    );
}

/// What a Codex that runs within its turn a Subagent on the thread `child`
/// does: its hook asks about a command, Codex about a file change, and the hook
/// again in the turn of a follow-up after it ended. The shell the fake runs.
const CODEX_SUBAGENT_ASKS: &str = r#"
activity='"type":"subAgentActivity","id":"call-agent","agentThreadId":"child","agentPath":"/root/tidy_receipts"'
printf '{"method":"item/started","params":{"threadId":"%s","turnId":"%s","item":{%s,"kind":"started"}}}\n' "$thread" "$turn" "$activity"
printf '{"method":"turn/started","params":{"threadId":"child","turn":{"id":"child-turn","status":"inProgress"}}}\n'
hook_call one Bash call-rm '{"command":"rm -r /tmp/receipts"}' child-turn
change='"type":"fileChange","id":"call-edit","changes":[{"path":"/tmp/a.txt","kind":{"type":"delete"},"diff":"a"}]'
printf '{"method":"item/started","params":{"threadId":"child","turnId":"child-turn","item":{%s,"status":"inProgress"}}}\n' "$change"
ask_call 901 item/fileChange/requestApproval '{"threadId":"child","turnId":"child-turn","itemId":"call-edit","reason":null}'
printf '{"method":"item/started","params":{"threadId":"%s","turnId":"%s","item":{%s,"kind":"completed"}}}\n' "$thread" "$turn" "$activity"
printf '{"method":"turn/completed","params":{"threadId":"child","turn":{"id":"child-turn","status":"completed"}}}\n'
printf '{"method":"turn/started","params":{"threadId":"child","turn":{"id":"child-again","status":"inProgress"}}}\n'
hook_call two Bash call-again '{"command":"rm -r /tmp/invoices"}' child-again
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_of_a_codex_subagent_names_it_from_the_hook_and_from_codex() {
    let harness = Harness::with(&support::Fake {
        codex: true,
        ..support::Fake::default()
    });
    std::fs::write(
        harness.directory.path().join("codex-calls"),
        CODEX_SUBAGENT_ASKS,
    )
    .unwrap();
    let client = harness.client().await;
    let task = client
        .create_task_on(
            Some(concierge_core::Harness::Codex),
            Some(concierge_core::AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            None,
        )
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "Tidy up", Vec::new())
        .await
        .unwrap();

    for (call, description) in [
        ("the hook's", Some("tidy_receipts")),
        ("Codex's own", Some("tidy_receipts")),
        ("a follow-up's", None),
    ] {
        let updates = updates_until(&mut subscription, |update| {
            matches!(update, Update::PermissionRequested { .. })
        })
        .await;
        let Some(Update::PermissionRequested { prompt }) = updates.last() else {
            panic!("no prompt: {updates:?}");
        };
        let agent = prompt.agent.as_ref();
        let agent = agent.unwrap_or_else(|| panic!("{call} request names nobody: {prompt:?}"));
        assert_eq!(agent.call, "call-agent", "{call}");
        assert_eq!(agent.description.as_deref(), description, "{call}");
        assert_eq!(agent.harness, concierge_core::Harness::Codex);
        client
            .answer_permission(task.id, prompt.request.clone(), PermissionAnswer::Allow)
            .await
            .unwrap();
    }
    updates_until(&mut subscription, idle).await;
}
