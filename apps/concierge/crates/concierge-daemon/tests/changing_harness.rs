//! Moving a Task to another Harness until its first message (ADR 0088),
//! driven through `concierge-client` with the fake `claude` from phase 2
//! and the fake `codex` in `support/fake-codex`.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::process::Command;
use std::time::Duration;

use concierge_client::{
    Client, ClientError, FailureKind, NewTaskDefaults, TaskInfo, TurnOutcome, Update,
};
use concierge_core::{ApprovalMode, Harness as TaskHarness, TaskId};
use concierge_daemon::WarmSpareSetup;
use support::{Fake, HANDSHAKE, Harness, REPLY, eventually, turn_finished, updates_until};

fn with_codex() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    })
}

/// The Task as the daemon lists it now.
async fn listed(client: &Client, task: TaskId) -> TaskInfo {
    client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|listed| listed.id == task)
        .unwrap()
}

/// Sends `text` and returns how the turn it starts ends.
async fn turn(client: &Client, task: TaskId, text: &str) -> TurnOutcome {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;
    match updates.last() {
        Some(Update::TurnFinished { outcome }) => outcome.clone(),
        other => panic!("not a turn's end: {other:?}"),
    }
}

fn refusal(result: Result<(), ClientError>) -> String {
    let Err(ClientError::Daemon(failure)) = result else {
        panic!("not a refusal: {result:?}");
    };
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    failure.message
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_task_moves_to_another_harness_and_its_first_message_runs_there() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert!(task.can_change_harness);
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::TaskChanged { task } if task.harness == TaskHarness::Codex)
    })
    .await;
    assert!(matches!(
        updates.last(),
        Some(Update::TaskChanged { task }) if task.can_change_harness && task.model.is_none()
    ));
    assert_eq!(listed(&client, task.id).await.harness, TaskHarness::Codex);

    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );

    let after = listed(&client, task.id).await;
    assert_eq!(after.harness, TaskHarness::Codex);
    assert!(!after.can_change_harness);
    assert_eq!(harness.codex_threads().len(), 1);
    assert_eq!(harness.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_message_fixes_the_harness() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        codex: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );

    let refused = refusal(client.set_harness(task.id, TaskHarness::Codex).await);

    assert_eq!(
        refused,
        "This Task has started on Claude Code, so it stays on Claude Code. Start a new Task to \
         use another."
    );
    let after = listed(&client, task.id).await;
    assert_eq!(after.harness, TaskHarness::ClaudeCode);
    assert!(!after.can_change_harness);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_that_isnt_installed_is_refused() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let refused = refusal(client.set_harness(task.id, TaskHarness::Codex).await);

    assert_eq!(refused, "Codex isn't installed on this computer.");
    assert_eq!(
        listed(&client, task.id).await.harness,
        TaskHarness::ClaudeCode
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn each_harness_starts_on_its_own_default_model() {
    let harness = with_codex();
    let client = harness.client().await;
    let defaults = client.new_task_defaults().await.unwrap().defaults;
    client
        .set_new_task_defaults(NewTaskDefaults {
            model: Some("opus".to_owned()),
            ..defaults
        })
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert_eq!(task.model.as_deref(), Some("opus"));

    client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap();
    let on_codex = listed(&client, task.id).await;
    client
        .set_harness(task.id, TaskHarness::ClaudeCode)
        .await
        .unwrap();
    let back = listed(&client, task.id).await;

    assert_eq!(on_codex.model, None);
    assert_eq!(back.harness, TaskHarness::ClaudeCode);
    assert_eq!(back.model.as_deref(), Some("opus"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_daemon_keeps_the_harness_a_task_moved_to() {
    let mut harness = with_codex();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap();
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;

    let after = listed(&client, task.id).await;

    assert_eq!(after.harness, TaskHarness::Codex);
    assert!(after.can_change_harness);
}

/// Whether process `pid` runs. A process that exited and wasn't reaped yet
/// doesn't.
fn alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps to run");
    let state = String::from_utf8_lossy(&output.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_chat_to_codex_stops_the_warm_claude_it_took() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        warm_spare: Some(WarmSpareSetup {
            enabled: true,
            max_age: Duration::from_secs(3600),
            check_every: Duration::from_millis(50),
            unused_after: Duration::from_secs(3600),
        }),
        ..Fake::default()
    });
    eventually(|| !harness.started().is_empty()).await;
    // Give the spare its handshake: a Chat takes only a ready one.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let spare = harness.started()[0];
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    // The Chat took the spare: the next one starts for the next Chat.
    eventually(|| harness.started().len() == 2).await;

    client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap();

    eventually(|| !alive(spare)).await;
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    assert_eq!(harness.started().len(), 2);
}
