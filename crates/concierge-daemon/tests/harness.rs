//! A Task's Harness (ADR 0087), driven through `concierge-client` with the
//! fake `claude` from phase 2 and, where a test gives the daemon one, the
//! fake `codex` in `support/fake-codex`. Without it a Codex Task can be
//! read here but takes no message.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{
    Author, Client, ClientError, EntryKind, FailureKind, TaskInfo, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness, TaskId};
use support::{Fake, HANDSHAKE, Harness, turn_finished, updates_until};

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
    let mut harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    harness.stop().await;
    // The same Machine, now without Codex.
    harness.codex = false;
    harness.restart();
    let client = harness.client().await;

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
        (TaskHarness::Codex, false)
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
async fn a_task_asked_to_run_on_a_harness_that_isnt_installed_is_refused() {
    let harness = harness();
    let client = harness.client().await;

    let refused = client
        .create_task_on(Some(TaskHarness::Codex), None, None, None, Vec::new(), None)
        .await
        .unwrap_err();

    let ClientError::Daemon(failure) = refused else {
        panic!("not a refusal: {refused:?}");
    };
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert_eq!(failure.message, "Codex isn't installed on this computer.");
    assert_eq!(client.list_tasks(false).await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_does_not_take_the_model_default_that_names_a_claude_model() {
    let harness = with_codex();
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
    let harness = with_codex();
    let client = harness.client().await;
    let answer = client.new_task_defaults().await.unwrap();
    assert_eq!(answer.defaults.harness, None);
    assert_eq!(
        answer.installed_harnesses,
        [TaskHarness::ClaudeCode, TaskHarness::Codex]
    );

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
    assert!(!task.harness_missing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_default_harness_that_isnt_installed_gives_way_to_claude_code() {
    let harness = harness();
    let client = harness.client().await;
    let defaults = client.new_task_defaults().await.unwrap().defaults;
    let stored = client
        .set_new_task_defaults(concierge_client::NewTaskDefaults {
            harness: Some(TaskHarness::Codex),
            ..defaults
        })
        .await
        .unwrap();

    let task = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    // Kept for when Codex is installed, but not what a Task is born on.
    assert_eq!(stored.defaults.harness, Some(TaskHarness::Codex));
    assert_eq!(task.harness, TaskHarness::ClaudeCode);
    assert!(!task.harness_missing);
}

fn with_codex() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        ..Fake::default()
    })
}

async fn codex_task(client: &Client) -> TaskInfo {
    client
        .create_task_on(
            Some(TaskHarness::Codex),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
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

/// What the agent said in `task`, newest first.
async fn replies(client: &Client, task: TaskId) -> Vec<String> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Message {
                author: Author::Claude,
                text,
                ..
            } => Some(text),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_runs_on_codex_and_resumes_the_thread_codex_picked() {
    let mut harness = with_codex();
    let client = harness.client().await;
    let installed = client
        .new_task_defaults()
        .await
        .unwrap()
        .installed_harnesses;
    let task = codex_task(&client).await;

    let first = turn(&client, task.id, "hello").await;
    let threads = harness.codex_threads();
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let second = turn(&client, task.id, "again").await;

    assert_eq!(installed, [TaskHarness::ClaudeCode, TaskHarness::Codex]);
    assert!(!task.harness_missing);
    assert_eq!(
        (first, second),
        (TurnOutcome::Completed, TurnOutcome::Completed)
    );
    assert_eq!(replies(&client, task.id).await, ["hi", "hi"]);
    // One thread, which the restarted daemon resumed: the id Codex picked
    // was recorded before the first message reached it.
    assert_eq!(harness.codex_threads(), threads);
    assert_eq!(threads.len(), 1);
    let resumed: Vec<String> = harness
        .codex_stdin()
        .into_iter()
        .filter(|line| line["method"] == "thread/resume")
        .filter_map(|line| line["params"]["threadId"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(resumed, threads);
    // Claude Code never started for it.
    assert_eq!(harness.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_that_codex_isnt_signed_in_for_says_how_to_sign_in() {
    let harness = with_codex();
    std::fs::write(harness.directory.path().join("codex-logged-out"), "").unwrap();
    let client = harness.client().await;
    let task = codex_task(&client).await;

    let outcome = turn(&client, task.id, "hello").await;

    assert_eq!(
        outcome,
        TurnOutcome::Failed {
            message: "Codex isn't signed in. Run `codex login`, then send your message again."
                .to_owned()
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_that_dies_before_taking_the_first_message_leaves_the_task_a_new_thread() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    // The first Codex starts a thread, then dies before it takes the
    // message, so it never keeps that thread.
    std::fs::write(harness.directory.path().join("codex-dies"), "").unwrap();

    let outcome = turn(&client, task.id, "hello").await;

    // The message goes to a new thread rather than failing on a resume of
    // the one Codex never kept.
    assert!(
        !harness.directory.path().join("codex-dies").exists(),
        "the first Codex didn't die"
    );
    assert_eq!(outcome, TurnOutcome::Completed);
    assert_eq!(harness.codex_threads().len(), 1);
    assert_eq!(replies(&client, task.id).await, ["hi"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_whose_thread_cant_be_resumed_fails_instead_of_starting_another() {
    let mut harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    assert_eq!(harness.codex_threads().len(), 1);
    harness.stop().await;
    // Codex on this Machine no longer has the thread, as when its rollout
    // wasn't restored here.
    std::fs::write(harness.directory.path().join("codex-threads"), "").unwrap();
    harness.restart();
    let client = harness.client().await;

    let outcome = turn(&client, task.id, "again").await;

    let TurnOutcome::Failed { message } = outcome else {
        panic!("not a failure: {outcome:?}");
    };
    assert_eq!(
        message,
        "Codex couldn't find this Task's conversation on this computer. It may not have synced here yet; send again in a moment."
    );
    // No second thread, so the Task is still on the one the other Machines
    // have.
    assert_eq!(harness.codex_threads(), Vec::<String>::new());
    assert_eq!(replies(&client, task.id).await, ["hi"]);
}
