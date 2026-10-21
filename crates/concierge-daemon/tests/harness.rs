//! A Task's Harness (ADR 0087), driven through `concierge-client` with the
//! fake `claude` from phase 2. No Codex backend is wired in yet, so no
//! Machine has Codex: a Codex Task can be read here but takes no message.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{ClientError, FailureKind};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness};
use support::{HANDSHAKE, Harness};

fn harness() -> Harness {
    Harness::start(HANDSHAKE)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_runs_on_claude_code_unless_it_names_a_harness() {
    let harness = harness();
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.harness, TaskHarness::ClaudeCode);
    assert!(!task.harness_missing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_keeps_its_harness_and_is_read_only_without_codex() {
    let harness = harness();
    let client = harness.client().await;

    let task = client
        .create_task_on(
            Some(TaskHarness::Codex),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();
    let listed = client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|listed| listed.id == task.id)
        .unwrap();
    let refused = client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap_err();

    assert_eq!(
        (task.harness, task.harness_missing),
        (TaskHarness::Codex, true)
    );
    assert_eq!(
        (listed.harness, listed.harness_missing),
        (TaskHarness::Codex, true)
    );
    let ClientError::Daemon(failure) = refused else {
        panic!("not a refusal: {refused:?}");
    };
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert_eq!(
        failure.message,
        "This Task runs on Codex, which isn't installed on this computer. Install it to continue the Task here."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_does_not_take_the_model_default_that_names_a_claude_model() {
    let harness = harness();
    let client = harness.client().await;
    let defaults = client.new_task_defaults().await.unwrap().defaults;
    client
        .set_new_task_defaults(concierge_client::NewTaskDefaults {
            model: Some("opus".to_owned()),
            ..defaults
        })
        .await
        .unwrap();

    let codex = client
        .create_task_on(Some(TaskHarness::Codex), None, None, None, Vec::new(), None)
        .await
        .unwrap();
    let claude = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(codex.model, None);
    assert_eq!(claude.model.as_deref(), Some("opus"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_harness_set_as_the_default_is_what_a_new_task_starts_on() {
    let harness = harness();
    let client = harness.client().await;
    let answer = client.new_task_defaults().await.unwrap();
    assert_eq!(answer.defaults.harness, None);
    assert_eq!(answer.installed_harnesses, [TaskHarness::ClaudeCode]);

    let stored = client
        .set_new_task_defaults(concierge_client::NewTaskDefaults {
            harness: Some(TaskHarness::Codex),
            ..answer.defaults
        })
        .await
        .unwrap();
    let task = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(stored.defaults.harness, Some(TaskHarness::Codex));
    assert_eq!(task.harness, TaskHarness::Codex);
}
