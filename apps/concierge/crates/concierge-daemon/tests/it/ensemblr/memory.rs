//! What a starting Task is told of Ensemblr's Shared memory (ADR 0318).

use std::time::Duration;

use concierge_client::Client;
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use concierge_protocol::EnsemblrState;
use ensemblr_bridge::ops::SharedMemory;

use super::bridge_state;
use crate::support::ensemblr::FakeEnsemblr;
use crate::support::{Fake, HANDSHAKE, Harness, REPLY, say};

/// The block's heading in a Task's prompt.
const HEADING: &str = "## All repositories in Ensemblr";

/// A daemon with a stand-in sandbox looking for `ensemblr`, waiting `wait`
/// for its memories.
fn harness(ensemblr: &FakeEnsemblr, wait: Option<Duration>) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ensemblr_memory_wait: wait,
        ..Fake::default()
    })
}

/// A new Sandboxed Task, whose Connector stays off.
async fn sandboxed_task(client: &Client) -> TaskId {
    client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id
}

/// The prompt of a Sandboxed Task that answered once beside a running
/// `ensemblr`.
async fn prompt_beside(ensemblr: &FakeEnsemblr, wait: Option<Duration>) -> String {
    let harness = harness(ensemblr, wait);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = sandboxed_task(&client).await;
    say(&client, task, "hello").await;
    assert!(!harness.system_prompt().contains(HEADING));
    harness
        .stdin()
        .into_iter()
        .find(|value| value["type"] == "user")
        .unwrap()["message"]["content"]
        .to_string()
}

/// What Claude reads of a first "hello" with nothing put in front of it.
const TYPED: &str = r#"[{"type":"text","text":"hello"}]"#;

/// A made-up memory.
fn memory() -> SharedMemory {
    SharedMemory {
        name: "short-answers".to_owned(),
        kind: "feedback".to_owned(),
        description: "Keep answers short".to_owned(),
        text: Some("Two lines at most.".to_owned()),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_task_with_the_connector_off_is_told_what_ensemblr_remembers() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remember(vec![memory()]);

    let prompt = prompt_beside(&ensemblr, None).await;

    assert!(prompt.contains(HEADING), "{prompt}");
    assert!(prompt.contains("  Two lines at most."), "{prompt}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ensemblr_without_the_operation_starts_the_task_without_memories() {
    let ensemblr = FakeEnsemblr::start().await;

    let prompt = prompt_beside(&ensemblr, None).await;

    assert_eq!(prompt, TYPED, "it goes out as typed");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ensemblr_that_does_not_answer_is_not_waited_for() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remember(vec![memory()]);
    ensemblr.silence_memories();

    let prompt = prompt_beside(&ensemblr, Some(Duration::from_millis(100))).await;

    assert_eq!(prompt, TYPED, "it goes out as typed");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_ensemblr_starts_the_task_without_memories() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remember(vec![memory()]);
    ensemblr.remove_file();
    let harness = harness(&ensemblr, None);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::NotRunning).await;
    let task = sandboxed_task(&client).await;

    say(&client, task, "hello").await;

    let prompt = harness.system_prompt();
    assert!(!prompt.contains(HEADING), "{prompt}");
    let sent = harness
        .stdin()
        .into_iter()
        .find(|value| value["type"] == "user")
        .unwrap();
    assert_eq!(sent["message"]["content"].to_string(), TYPED);
}

/// A resumed process receives the current snapshot after a change or removal.
#[tokio::test(flavor = "multi_thread")]
async fn resumed_tasks_replace_changed_and_removed_memories() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remember(vec![memory()]);
    let mut harness = harness(&ensemblr, None);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = sandboxed_task(&client).await;
    say(&client, task, "first").await;
    drop(client);
    let mut changed = memory();
    changed.text = Some("Use three lines.".to_owned());
    ensemblr.remember(vec![changed]);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    say(&client, task, "second").await;
    let sent = harness
        .stdin()
        .into_iter()
        .rfind(|v| v["type"] == "user")
        .unwrap();
    let text = sent["message"]["content"].to_string();
    assert!(text.contains("Use three lines."), "{text}");
    assert!(!text.contains("Two lines at most."), "{text}");
    assert!(text.contains("replaces any earlier"), "{text}");
    drop(client);
    ensemblr.remember(Vec::new());
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    say(&client, task, "third").await;
    let sent = harness
        .stdin()
        .into_iter()
        .rfind(|v| v["type"] == "user")
        .unwrap();
    let text = sent["message"]["content"].to_string();
    assert!(
        text.contains("No current Ensemblr memories are available."),
        "{text}"
    );
    assert!(!text.contains("deleted"), "{text}");
    assert_eq!(
        crate::support::users_messages(&client, task).await,
        ["first", "second", "third"]
    );
}
