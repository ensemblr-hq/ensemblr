//! A Task's Harness (ADR 0087, ADR 0089), driven through `concierge-client`
//! with the fake `claude` from phase 2 and, where a test gives the daemon
//! one, the fake `codex` in `support/fake-codex` or the fake `pi` in
//! `support/fake-pi`. Without it a Codex or Pi Task can be read here but
//! takes no message.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::automation;
use crate::support::started_run;
use crate::support::{codex_task, replies};
use std::fs;
use std::path::PathBuf;

use crate::support::{Fake, HANDSHAKE, Harness, turn, turn_finished, updates_until};
use concierge_client::{
    Author, AutomationSpec, Client, ClientError, EntryKind, FailureKind, PermissionAnswer,
    TaskInfo, TriggerSpec, TurnOutcome, Update,
};
use concierge_core::{Access, AccessLevel, ApprovalMode, Grant, Harness as TaskHarness};
use concierge_event::{Event, TaskActivity, TaskEvent};
use concierge_store::Store;
use ensemblr_pi::EXTENSION;

fn harness() -> Harness {
    Harness::start(HANDSHAKE)
}

/// A Machine whose `claude` is signed out and whose `codex` is ready.
fn codex_only_ready() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        logged_out: true,
        ..Fake::default()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_names_no_harness_starts_on_the_first_ready_one() {
    let harness = codex_only_ready();
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.harness, TaskHarness::Codex);
    assert!(!task.harness_missing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_in_claude_stays_the_choice_when_no_default_is_set() {
    let harness = with_codex();
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(task.harness, TaskHarness::ClaudeCode);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automations_run_starts_on_the_same_choice() {
    let harness = codex_only_ready();
    let client = harness.client().await;
    let automation = client
        .create_automation(automation("Receipts", TriggerSpec::TerminalCommand))
        .await
        .unwrap();

    let run = started_run(&client, automation.id).await;

    let started = client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|task| task.id == run.task)
        .unwrap();
    assert_eq!(started.harness, TaskHarness::Codex);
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

/// Returns a test daemon that has a fake Muse Code.
fn with_muse() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        muse: true,
        ..Fake::default()
    })
}

/// A Muse Code Task at Full access, which starts no sandbox.
async fn muse_task(client: &Client) -> TaskInfo {
    client
        .set_new_task_defaults(concierge_client::NewTaskDefaults {
            harness: Some(TaskHarness::Muse),
            access: AccessLevel::FullAccess,
            ..client.new_task_defaults().await.unwrap().defaults
        })
        .await
        .unwrap();
    client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_too_old_to_run_isnt_what_a_new_task_starts_on() {
    let harness = with_muse();
    let program = harness.directory.path().join("muse-program");
    let wrapper = fs::read_to_string(&program).unwrap();
    fs::write(
        &program,
        wrapper.replace("exec ", "FAKE_MUSE_VERSION=1.4.0 exec "),
    )
    .unwrap();
    let client = harness.client().await;

    let task = muse_task(&client).await;

    assert_eq!(task.harness, TaskHarness::ClaudeCode);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_default_codex_too_old_to_run_gives_way_to_a_ready_claude() {
    for (version, expected) in [
        ("codex-cli 0.165.0", TaskHarness::ClaudeCode),
        ("codex-cli 0.166.0", TaskHarness::Codex),
        ("no version at all", TaskHarness::Codex),
    ] {
        let harness = with_codex();
        fs::write(harness.directory.path().join("codex-version"), version).unwrap();
        let client = harness.client().await;
        client
            .set_new_task_defaults(concierge_client::NewTaskDefaults {
                harness: Some(TaskHarness::Codex),
                ..client.new_task_defaults().await.unwrap().defaults
            })
            .await
            .unwrap();

        let task = client
            .create_task_with_defaults(None, Vec::new())
            .await
            .unwrap();

        assert_eq!(task.harness, expected, "{version}");
    }
}

/// The frames of `method` the fake `muse` was told.
fn muse_told(harness: &Harness, method: &str) -> Vec<serde_json::Value> {
    fs::read_to_string(harness.directory.path().join("muse-stdin"))
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|line| line["method"] == method)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_passes_the_start_up_checks_answers_and_resumes() {
    let mut harness = with_muse();
    let client = harness.client().await;
    let task = muse_task(&client).await;

    let first = turn(&client, task.id, "hello").await;
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let second = turn(&client, task.id, "again").await;

    assert_eq!(
        (first, second),
        (TurnOutcome::Completed, TurnOutcome::Completed)
    );
    assert_eq!(replies(&client, task.id).await, ["hi", "hi"]);
    let started = muse_told(&harness, "session/start")
        .into_iter()
        .find_map(|line| line["params"]["sessionId"].as_str().map(str::to_owned))
        .unwrap();
    let resumed: Vec<_> = muse_told(&harness, "session/resume")
        .into_iter()
        .filter_map(|line| line["params"]["sessionId"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(resumed, [started]);
    assert!(
        harness
            .data()
            .join("muse")
            .join(task.id.to_string())
            .is_dir()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn contributor_mode_off_reaches_the_next_start_of_a_muse_task() {
    let harness = with_muse();
    let client = harness.client().await;
    let task = muse_task(&client).await;
    let defaults = client.new_task_defaults().await.unwrap().defaults;
    client
        .set_new_task_defaults(concierge_client::NewTaskDefaults {
            muse_contributor_mode: concierge_client::MuseContributorMode::Off,
            ..defaults
        })
        .await
        .unwrap();

    turn(&client, task.id, "hello").await;

    let argv = fs::read_to_string(harness.directory.path().join("muse-argv")).unwrap();
    assert!(argv.contains("--contributor-mode off"), "{argv}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_task_without_a_sign_in_says_how_to_sign_in() {
    let harness = with_muse();
    fs::write(harness.directory.path().join("logged-out"), "").unwrap();
    let client = harness.client().await;
    let task = muse_task(&client).await;

    let outcome = turn(&client, task.id, "hello").await;

    assert_eq!(
        outcome,
        TurnOutcome::Failed {
            message: "Muse Code isn't signed in. Sign in under Settings, Diagnostics, or run \
                      `muse login`, then send your message again."
                .to_owned()
        }
    );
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
    fs::write(harness.directory.path().join("codex-logged-out"), "").unwrap();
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
async fn a_codex_that_exits_and_then_is_signed_out_says_how_to_sign_in() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    fs::write(harness.directory.path().join("codex-signs-out"), "").unwrap();

    let outcome = turn(&client, task.id, "hello").await;

    assert_eq!(
        outcome,
        TurnOutcome::Failed {
            message: "Codex isn't signed in. Run `codex login`, then send your message again."
                .to_owned()
        }
    );
}

/// Keeps the user's prompt in Task history and sends no turn when Codex would review itself.
#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_with_a_refused_reviewer_keeps_the_unsent_prompt() {
    let harness = with_codex();
    fs::write(harness.directory.path().join("codex-managed-reviewer"), "").unwrap();
    let client = harness.client().await;
    let task = codex_task(&client).await;

    let outcome = turn(&client, task.id, "kept prompt").await;

    assert!(
        matches!(outcome, TurnOutcome::Failed { message } if message.contains("review approvals itself"))
    );
    assert!(
        !harness
            .codex_stdin()
            .iter()
            .any(|line| line["method"] == "turn/start")
    );
    let history = client.history(task.id, None, 100).await.unwrap();
    assert!(history.entries.iter().any(|entry| matches!(&entry.kind,
        EntryKind::Message { author: Author::User, text, .. } if text == "kept prompt"
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_that_dies_before_taking_the_first_message_leaves_the_task_a_new_thread() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;
    // The first Codex starts a thread, then dies before it takes the
    // message, so it never keeps that thread.
    fs::write(harness.directory.path().join("codex-dies"), "").unwrap();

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
    fs::write(harness.directory.path().join("codex-threads"), "").unwrap();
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

fn with_pi() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        ..Fake::default()
    })
}

async fn pi_task(client: &Client) -> TaskInfo {
    client
        .create_task_on(
            Some(TaskHarness::Pi),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
}

/// The session id the first `pi` the daemon started was asked to take.
fn pi_session(harness: &Harness) -> String {
    let starts = harness.pi_starts();
    let mut words = starts.first().unwrap().split(' ');
    words.by_ref().find(|word| *word == "--session-id").unwrap();
    words.next().unwrap().to_owned()
}

/// The directory Pi keeps `session` in, under the fake home.
fn pi_session_directory(harness: &Harness, session: &str) -> PathBuf {
    harness
        .home()
        .join(".pi/agent/sessions")
        .join(format!("concierge-{session}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_runs_on_pi_and_resumes_its_session_from_its_file() {
    let mut harness = with_pi();
    let client = harness.client().await;
    let installed = client
        .new_task_defaults()
        .await
        .unwrap()
        .installed_harnesses;
    let task = pi_task(&client).await;

    let first = turn(&client, task.id, "hello").await;
    let session = pi_session(&harness);
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let second = turn(&client, task.id, "again").await;

    assert_eq!(installed, [TaskHarness::ClaudeCode, TaskHarness::Pi]);
    assert_eq!(
        (first, second),
        (TurnOutcome::Completed, TurnOutcome::Completed)
    );
    assert_eq!(replies(&client, task.id).await, ["hi", "hi"]);
    // The restarted daemon resumed the file the first Pi wrote in the
    // session's own directory, with Concierge's extension loaded each time.
    let file = pi_session_directory(&harness, &session)
        .join(format!("2026-10-21T12-00-00-000Z_{session}.jsonl"));
    assert!(file.exists(), "no session file at {}", file.display());
    let starts = harness.pi_starts();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(
        starts[1].contains(&format!("--session {}", file.display())),
        "{starts:?}"
    );
    let extension = harness.data().join("pi/concierge.ts");
    assert!(
        starts
            .iter()
            .all(|start| start.contains(&format!("-e {}", extension.display()))),
        "{starts:?}"
    );
    assert_eq!(fs::read_to_string(&extension).unwrap(), EXTENSION);
    // Claude Code never started for it.
    assert_eq!(harness.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_asks_before_a_tool_call_and_pi_doesnt_run_one_that_is_denied() {
    let harness = with_pi();
    fs::write(harness.directory.path().join("pi-ask"), "").unwrap();
    let client = harness.client().await;
    let task = pi_task(&client).await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "clean up", Vec::new())
        .await
        .unwrap();
    let asked = updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let Some(Update::PermissionRequested { prompt }) = asked.last() else {
        unreachable!("updates_until stops at the prompt");
    };
    assert_eq!(prompt.trigger.as_deref(), Some(DELETE));
    client
        .answer_permission(
            task.id,
            &prompt.request,
            PermissionAnswer::Deny { message: None },
        )
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(harness.pi_decisions(), ["deny"]);
    assert_eq!(replies(&client, task.id).await, ["hi"]);
}

/// The command the fake `pi` asks to run.
const DELETE: &str = concat!("rm -r", "f /tmp/concierge-x");

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_whose_session_file_is_missing_fails_instead_of_starting_another() {
    let mut harness = with_pi();
    let client = harness.client().await;
    let task = pi_task(&client).await;
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    let session = pi_session(&harness);
    harness.stop().await;
    // This Machine no longer has the file, as when it wasn't synced here.
    fs::remove_dir_all(pi_session_directory(&harness, &session)).unwrap();
    harness.restart();
    let client = harness.client().await;

    let outcome = turn(&client, task.id, "again").await;

    let TurnOutcome::Failed { message } = outcome else {
        panic!("not a failure: {outcome:?}");
    };
    assert_eq!(
        message,
        "Pi couldn't find this Task's conversation on this computer. It may not have synced here yet; send again in a moment."
    );
    // No second session: Pi never started again.
    assert_eq!(harness.pi_starts().len(), 1);
    assert_eq!(replies(&client, task.id).await, ["hi"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_pi_refused_leaves_no_session_to_resume_and_the_next_starts_one() {
    let mut harness = with_pi();
    let refuse = harness.directory.path().join("pi-refuse");
    fs::write(&refuse, "").unwrap();
    let client = harness.client().await;
    let task = pi_task(&client).await;

    let refused = turn(&client, task.id, "hello").await;
    let session = pi_session(&harness);
    fs::remove_file(&refuse).unwrap();
    // The history now holds the user's message and the failed turn's
    // notice, neither of which says Pi kept a session.
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let again = turn(&client, task.id, "again").await;

    let TurnOutcome::Failed { message } = refused else {
        panic!("not a failure: {refused:?}");
    };
    assert!(message.contains("No API key found"), "{message}");
    assert_eq!(again, TurnOutcome::Completed);
    assert_eq!(replies(&client, task.id).await, ["hi"]);
    // The second Pi started the session anew, under the same id.
    let starts = harness.pi_starts();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(
        starts[1].contains(&format!("--session-id {session}")),
        "{starts:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_task_keeps_its_harness_and_is_read_only_without_pi() {
    let mut harness = with_pi();
    let client = harness.client().await;
    let task = pi_task(&client).await;
    harness.stop().await;
    // The same Machine, now without Pi.
    harness.pi = false;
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
        (TaskHarness::Pi, false)
    );
    assert_eq!(
        (listed.harness, listed.harness_missing),
        (TaskHarness::Pi, true)
    );
    let ClientError::Daemon(failure) = refused else {
        panic!("not a refusal: {refused:?}");
    };
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert_eq!(
        failure.message,
        "This Task runs on Pi, which isn't installed on this computer. Install it to continue the Task here."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pis_models_reach_a_pi_task_before_it_sends_a_message_when_the_daemon_probes() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        model_probe: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = pi_task(&client).await;

    let mut models = Vec::new();
    for _ in 0..100 {
        let subscription = client.subscribe_task(task.id).await.unwrap();
        models = subscription.state().options.models.clone();
        if !models.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    let values: Vec<&str> = models.iter().map(|model| model.value.as_str()).collect();
    // The daemon puts a Default row first for a Harness that marks its
    // default model, as the probe marks Pi's.
    assert_eq!(values, ["default", "fake/pi-fake"]);
    assert_eq!(harness.pi_starts(), ["--mode rpc --no-session "]);
    let sent: Vec<String> = harness
        .pi_stdin()
        .iter()
        .filter_map(|line| line.get("type")?.as_str().map(str::to_owned))
        .collect();
    assert!(
        !sent
            .iter()
            .any(|kind| kind == "prompt" || kind == "set_model"),
        "{sent:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_with_only_anthropics_models_says_to_add_a_provider() {
    let harness = with_pi();
    fs::write(harness.directory.path().join("pi-no-models"), "").unwrap();
    let client = harness.client().await;
    let task = pi_task(&client).await;

    let outcome = turn(&client, task.id, "hello").await;

    assert_eq!(
        outcome,
        TurnOutcome::Failed {
            message: "Pi has no model set up besides Anthropic's. Add a provider in Pi, for \
                      example an API key such as `MISTRAL_API_KEY` or `/login` in `pi`, then \
                      send your message again."
                .to_owned()
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn concierges_pi_extension_is_written_again_before_pi_starts_when_it_changed() {
    let harness = with_pi();
    let extension = harness.data().join("pi/concierge.ts");
    fs::create_dir_all(extension.parent().unwrap()).unwrap();
    fs::write(&extension, "export default function () {}\n").unwrap();
    let client = harness.client().await;
    let task = pi_task(&client).await;

    let outcome = turn(&client, task.id, "hello").await;

    assert_eq!(outcome, TurnOutcome::Completed);
    assert_eq!(fs::read_to_string(&extension).unwrap(), EXTENSION);
}

/// What `task` holds now, as a client lists it.
async fn held_grants(client: &Client, task: &TaskInfo) -> Vec<Grant> {
    client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|listed| listed.id == task.id)
        .unwrap()
        .grants
}

/// The Grants each Grant entry in the history of `task` says were switched on
/// and off, newest first.
async fn grant_switches(client: &Client, task: &TaskInfo) -> Vec<(Vec<Grant>, Vec<Grant>)> {
    client
        .history(task.id, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::GrantsChanged {
                switched_on,
                switched_off,
            } => Some((switched_on, switched_off)),
            _ => None,
        })
        .collect()
}

/// Puts a first message for `task` from another Machine into the store of the
/// daemon of `harness`, past the daemon: it is there, and still on its way to
/// the Task.
fn first_message_from_elsewhere(harness: &Harness, task: &TaskInfo) {
    let directory = tempfile::tempdir().unwrap();
    let mut elsewhere = Store::open(directory.path().join("concierge.db")).unwrap();
    elsewhere
        .append(Event::from(TaskActivity::Message {
            task: task.id,
            author: concierge_event::Author::User,
            text: "count the files".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        }))
        .unwrap();
    let events = elsewhere
        .reader()
        .unwrap()
        .own_events_after(0, usize::MAX, usize::MAX)
        .unwrap();
    Store::open(harness.data().join("concierge.db"))
        .unwrap()
        .ingest(events)
        .unwrap();
}

/// A daemon with Codex and a Codex Task that holds the Grants of `access`, as
/// an older version could leave it. Answers the daemon, restarted on that
/// store, and the Task.
async fn codex_task_holding(access: Access) -> (Harness, TaskInfo) {
    let mut harness = with_codex();
    let task = codex_task(&harness.client().await).await;
    harness.stop().await;
    Store::open(harness.data().join("concierge.db"))
        .unwrap()
        .append(Event::Task(TaskEvent::AccessChanged {
            task: task.id,
            access,
        }))
        .unwrap();
    harness.restart();
    (harness, task)
}

/// Full access with both Grants switched on.
fn every_grant() -> Access {
    Grant::ALL
        .into_iter()
        .fold(Access::new(AccessLevel::FullAccess), |access, grant| {
            access.with_grant(grant).unwrap()
        })
}

/// Whether `error` is the daemon saying that Browser control needs Claude Code.
fn needs_claude_code(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::Daemon(failure)
            if failure.kind == FailureKind::InvalidRequest
                && failure.message.contains("Claude Code")
    )
}

/// Creates a Task on `harness` at Full access with `grants`.
async fn create_with(
    client: &Client,
    harness: TaskHarness,
    grants: Option<Vec<Grant>>,
) -> Result<TaskInfo, ClientError> {
    client
        .create_task_on(
            Some(harness),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            grants,
        )
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_control_is_refused_for_a_codex_task_at_creation_and_later() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = codex_task(&client).await;

    let switched = client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap_err();
    let created = create_with(
        &client,
        TaskHarness::Codex,
        Some(vec![Grant::BrowserControl]),
    )
    .await
    .unwrap_err();

    assert!(needs_claude_code(&switched), "{switched:?}");
    assert!(needs_claude_code(&created), "{created:?}");
    assert_eq!(held_grants(&client, &task).await, Vec::<Grant>::new());
    assert_eq!(client.list_tasks(false).await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn browser_control_an_older_version_left_on_a_codex_task_only_switches_off() {
    let access = Access::new(AccessLevel::FolderAccess)
        .with_grant(Grant::BrowserControl)
        .unwrap();
    let (harness, task) = codex_task_holding(access).await;
    let client = harness.client().await;
    assert_eq!(held_grants(&client, &task).await, [Grant::BrowserControl]);

    let refused = client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap_err();
    client
        .set_grant(task.id, Grant::BrowserControl, false)
        .await
        .unwrap();

    assert!(needs_claude_code(&refused), "{refused:?}");
    assert_eq!(held_grants(&client, &task).await, Vec::<Grant>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_whose_grant_cannot_be_switched_off_leaves_the_task_where_it_was() {
    let access = Access::new(AccessLevel::FolderAccess)
        .with_grant(Grant::BrowserControl)
        .unwrap();
    let (harness, task) = codex_task_holding(access).await;
    let client = harness.client().await;
    rusqlite::Connection::open(harness.data().join("concierge.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER refuse_access BEFORE INSERT ON events
             WHEN CAST(NEW.payload AS TEXT) LIKE '%access_changed%'
             BEGIN SELECT RAISE(ABORT, 'refused'); END",
        )
        .unwrap();

    client
        .set_harness(task.id, TaskHarness::ClaudeCode)
        .await
        .unwrap_err();

    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].harness, TaskHarness::Codex);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_default_browser_control_is_left_off_a_codex_task_and_stays_the_default() {
    let harness = with_codex();
    let client = harness.client().await;
    let mut defaults = client.new_task_defaults().await.unwrap().defaults;
    defaults.access = AccessLevel::FullAccess;
    defaults.grants = vec![Grant::BrowserControl];
    client.set_new_task_defaults(defaults).await.unwrap();

    let codex = create_with(&client, TaskHarness::Codex, None)
        .await
        .unwrap();
    let claude = create_with(&client, TaskHarness::ClaudeCode, None)
        .await
        .unwrap();

    assert_eq!(codex.grants, Vec::<Grant>::new());
    assert_eq!(claude.grants, [Grant::BrowserControl]);
    assert_eq!(
        client.new_task_defaults().await.unwrap().defaults.grants,
        [Grant::BrowserControl]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moved_to_codex_and_back_has_lost_browser_control_and_its_history_says_so() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = create_with(&client, TaskHarness::ClaudeCode, Some(Grant::ALL.to_vec()))
        .await
        .unwrap();

    client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap();
    let on_codex = held_grants(&client, &task).await;
    client
        .set_harness(task.id, TaskHarness::ClaudeCode)
        .await
        .unwrap();

    assert_eq!(on_codex, [Grant::ComputerUse]);
    assert_eq!(held_grants(&client, &task).await, [Grant::ComputerUse]);
    let lost = (Vec::new(), vec![Grant::BrowserControl]);
    assert_eq!(
        grant_switches(&client, &task).await,
        std::slice::from_ref(&lost)
    );

    client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap();

    let regained = (vec![Grant::BrowserControl], Vec::new());
    assert_eq!(grant_switches(&client, &task).await, [regained, lost]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_codex_task_moved_to_claude_code_does_not_gain_browser_control() {
    let (harness, task) = codex_task_holding(every_grant()).await;
    let client = harness.client().await;

    client
        .set_harness(task.id, TaskHarness::ClaudeCode)
        .await
        .unwrap();

    assert_eq!(held_grants(&client, &task).await, [Grant::ComputerUse]);
    assert_eq!(
        grant_switches(&client, &task).await.first(),
        Some(&(Vec::new(), vec![Grant::BrowserControl]))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_lost_to_a_first_message_from_elsewhere_leaves_the_grants_alone() {
    let harness = with_codex();
    let client = harness.client().await;
    let task = create_with(&client, TaskHarness::ClaudeCode, Some(Grant::ALL.to_vec()))
        .await
        .unwrap();
    first_message_from_elsewhere(&harness, &task);

    let refused = client
        .set_harness(task.id, TaskHarness::Codex)
        .await
        .unwrap_err();

    assert!(
        refused.to_string().contains("stays on Claude Code"),
        "{refused}"
    );
    assert_eq!(held_grants(&client, &task).await, Grant::ALL);
    assert_eq!(grant_switches(&client, &task).await, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automations_run_on_codex_starts_without_browser_control() {
    let harness = codex_only_ready();
    let client = harness.client().await;
    let spec = AutomationSpec {
        grants: vec![Grant::BrowserControl],
        ..automation("Receipts", TriggerSpec::TerminalCommand)
    };
    let automation = client.create_automation(spec).await.unwrap();

    let run = started_run(&client, automation.id).await;

    let started = client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|task| task.id == run.task)
        .unwrap();
    assert_eq!(
        (started.harness, started.grants),
        (TaskHarness::Codex, Vec::new())
    );
}
