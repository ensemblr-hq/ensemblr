//! A Task's thinking level, picked from the composer (THE-264, ADR 0041),
//! driven through `concierge-client` with the fake `claude` from phase 2. A
//! running `claude` takes a new level from `apply_flag_settings`; one that
//! can't, or that should go back to Claude Code's default, starts again on
//! the same session before the next message.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{Client, EntryKind, TaskInfo};
use concierge_core::{ApprovalMode, ThinkingLevel};
use serde_json::{Value, json};
use support::{HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

/// Reads a control request and says yes.
const ACCEPT: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads a control request and refuses it.
const REFUSE: &str = r#"<
> {"type":"control_response","response":{"subtype":"error","request_id":"{{request_id}}","error":"not now"}}
"#;

/// Answers the handshake with Claude Code's pick, which offers Low to High.
const HANDSHAKE_WITH_LEVELS: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"models":[{"value":"default","displayName":"Default (recommended)","supportedEffortLevels":["low","medium","high"]}]}}}
"#;

/// Sends `task` a message and waits for the answer.
async fn talk_to(client: &Client, task: &TaskInfo, text: &str) {
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, text, Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// The Claude Code session the first `claude` started.
fn first_session(harness: &Harness) -> String {
    let first = harness.invocations().remove(0);
    first
        .split_whitespace()
        .find_map(|argument| argument.strip_prefix("--session-id="))
        .unwrap()
        .to_owned()
}

/// Every thinking level change written to every `claude`.
fn requests(harness: &Harness) -> Vec<Value> {
    harness
        .stdin()
        .into_iter()
        .filter(|line| line["type"] == "control_request")
        .map(|line| line["request"].clone())
        .filter(|request| request["subtype"] == "apply_flag_settings")
        .collect()
}

fn effort(word: &str) -> Value {
    json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": word}})
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_claude_takes_a_picked_level_without_starting_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{ACCEPT}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task, "hello").await;

    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Xhigh))
        .await
        .unwrap();
    talk_to(&client, &task, "again").await;

    assert_eq!(harness.started().len(), 1);
    assert_eq!(requests(&harness), [effort("xhigh")]);
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].thinking_level, Some(ThinkingLevel::Xhigh));
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let changes: Vec<Option<ThinkingLevel>> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::ThinkingLevelChanged { level } => Some(*level),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [Some(ThinkingLevel::Xhigh)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn picking_the_level_the_task_has_changes_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{ACCEPT}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task, "hello").await;

    client.set_thinking_level(task.id, None).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Low))
        .await
        .unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Low))
        .await
        .unwrap();
    talk_to(&client, &task, "again").await;

    assert_eq!(harness.started().len(), 1);
    assert_eq!(requests(&harness), [effort("low")]);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let changes = history
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::ThinkingLevelChanged { .. }))
        .count();
    assert_eq!(changes, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_that_refuses_the_level_starts_again_on_it_and_resumes_the_session() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REFUSE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task, "hello").await;

    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Max))
        .await
        .unwrap();
    assert_eq!(harness.started().len(), 1);
    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    talk_to(&client, &task, "again").await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(!invocations[0].contains("--effort"), "{invocations:?}");
    assert!(invocations[1].contains("--effort=max"), "{invocations:?}");
    assert!(
        invocations[1].contains(&format!("--resume={}", first_session(&harness))),
        "{invocations:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn going_back_to_the_default_starts_claude_again_without_a_level() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::High))
        .await
        .unwrap();
    talk_to(&client, &task, "hello").await;

    client.set_thinking_level(task.id, None).await.unwrap();
    assert_eq!(harness.started().len(), 1);
    talk_to(&client, &task, "again").await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(invocations[0].contains("--effort=high"), "{invocations:?}");
    assert!(!invocations[1].contains("--effort"), "{invocations:?}");
    assert!(
        invocations[1].contains(&format!("--resume={}", first_session(&harness))),
        "{invocations:?}"
    );
    // Claude Code clears its own level to `medium`, not to the default the
    // user's settings pick, so the old `claude` is never asked.
    assert_eq!(requests(&harness), Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_claude_gets_the_closest_level_its_model_offers() {
    let harness = Harness::start(&format!("{HANDSHAKE_WITH_LEVELS}{REPLY}{ACCEPT}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    talk_to(&client, &task, "hello").await;

    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Max))
        .await
        .unwrap();
    talk_to(&client, &task, "again").await;

    assert_eq!(harness.started().len(), 1);
    assert_eq!(requests(&harness), [effort("high")]);
    // The Task keeps the level the user picked.
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].thinking_level, Some(ThinkingLevel::Max));
}

#[tokio::test(flavor = "multi_thread")]
async fn going_back_to_the_running_level_before_the_next_message_keeps_claude() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::High))
        .await
        .unwrap();
    talk_to(&client, &task, "hello").await;

    // The default would need a fresh `claude`, but the Task is back at the
    // level this one runs at before anything asks it to start again.
    client.set_thinking_level(task.id, None).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::High))
        .await
        .unwrap();
    talk_to(&client, &task, "again").await;

    assert_eq!(harness.started().len(), 1);
    assert_eq!(requests(&harness), Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_model_switch_sends_the_level_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{ACCEPT}{ACCEPT}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::High))
        .await
        .unwrap();
    talk_to(&client, &task, "hello").await;

    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    talk_to(&client, &task, "again").await;

    assert_eq!(harness.started().len(), 1);
    let switches: Vec<Value> = harness
        .stdin()
        .into_iter()
        .filter(|line| line["type"] == "control_request")
        .map(|line| line["request"]["subtype"].clone())
        .filter(|subtype| subtype == "set_model" || subtype == "apply_flag_settings")
        .collect();
    // The switch may move Claude Code's level, so the Task's follows it.
    assert_eq!(switches, [json!("set_model"), json!("apply_flag_settings")]);
    assert_eq!(requests(&harness), [effort("high")]);
}
