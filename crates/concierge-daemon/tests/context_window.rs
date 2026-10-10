//! How full a Task's context window is (THE-264, ADR 0042), driven through
//! `concierge-client` with the fake `claude` from phase 2: every answer
//! says how much the conversation takes, the turn's result how large the
//! window is, and a compaction drops the reading.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{ContextWindowUsage, Update};
use concierge_core::ApprovalMode;
use support::{HANDSHAKE, Harness, turn_finished, updates_until};

/// Answers on Sonnet 4.6 with 38,748 tokens in the conversation, after a
/// subagent's answer that took more of its own. The result says Claude
/// Code works with a million-token window for the model, which its name
/// alone doesn't tell.
const ANSWER: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"s1","model":"claude-haiku-4-5-20251001","content":[{"type":"text","text":"Found it"}],"usage":{"input_tokens":5,"cache_read_input_tokens":90000,"cache_creation_input_tokens":0,"output_tokens":4}},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_1"}
> {"type":"assistant","message":{"id":"m1","model":"claude-sonnet-4-6","content":[{"type":"text","text":"Hello"}],"usage":{"input_tokens":10,"cache_read_input_tokens":14914,"cache_creation_input_tokens":23824,"output_tokens":6}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}","modelUsage":{"claude-haiku-4-5-20251001":{"contextWindow":200000,"canonicalModel":"claude-haiku-4-5"},"claude-sonnet-4-6":{"contextWindow":1000000,"canonicalModel":"claude-sonnet-4-6"}}}
"#;

/// Compacts the conversation down to 9,000 tokens, as `/compact` does:
/// no answer, only the boundary and the result.
const COMPACT: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"system","subtype":"status","status":"compacting","session_id":"{{session_id}}"}
> {"type":"system","subtype":"compact_boundary","session_id":"{{session_id}}","compact_metadata":{"trigger":"manual","pre_tokens":38748,"post_tokens":9000}}
> {"type":"result","subtype":"success","is_error":false,"result":"","session_id":"{{session_id}}","modelUsage":{"claude-sonnet-4-6":{"contextWindow":1000000}}}
"#;

/// A turn in which only a subagent answered, and the result names only
/// its model: neither is the Task's conversation, so the reading stays.
const SUBAGENT_ONLY: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"s2","model":"claude-haiku-4-5-20251001","content":[{"type":"text","text":"Found more"}],"usage":{"input_tokens":5,"cache_read_input_tokens":120000,"cache_creation_input_tokens":0,"output_tokens":4}},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_2"}
> {"type":"result","subtype":"success","is_error":false,"result":"","session_id":"{{session_id}}","modelUsage":{"claude-haiku-4-5-20251001":{"contextWindow":200000,"canonicalModel":"claude-haiku-4-5"}}}
"#;

fn context_window_changes(updates: &[Update]) -> Vec<Option<ContextWindowUsage>> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::ContextWindowChanged { context_window } => Some(*context_window),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_reports_the_conversation_against_the_window_its_result_names() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ANSWER}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(subscription.state().context_window, None);

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let used = 10 + 14_914 + 23_824;
    assert_eq!(
        context_window_changes(&updates),
        [
            // The answer, read against the window Sonnet 4.6's name gives.
            Some(ContextWindowUsage {
                used,
                window: 200_000,
            }),
            // The result's window for it.
            Some(ContextWindowUsage {
                used,
                window: 1_000_000,
            }),
        ]
    );
    let again = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(
        again.state().context_window,
        Some(ContextWindowUsage {
            used,
            window: 1_000_000,
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_compaction_drops_the_reading_to_what_it_left() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ANSWER}{COMPACT}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    client
        .send_message(task.id, "/compact", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        context_window_changes(&updates),
        [Some(ContextWindowUsage {
            used: 9_000,
            window: 1_000_000,
        })]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_answer_and_its_lone_model_leave_the_reading_alone() {
    let harness = Harness::start(&format!("{HANDSHAKE}{ANSWER}{SUBAGENT_ONLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    client
        .send_message(task.id, "look further", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(context_window_changes(&updates), Vec::new());
    let again = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(
        again.state().context_window,
        Some(ContextWindowUsage {
            used: 10 + 14_914 + 23_824,
            window: 1_000_000,
        })
    );
}
