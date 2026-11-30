//! A Task's Harness (ADR 0087, ADR 0089), driven through `concierge-client`
//! with the fake `claude` from phase 2 and, where a test gives the daemon
//! one, the fake `codex` in `support/fake-codex` or the fake `pi` in
//! `support/fake-pi`. Without it a Codex or Pi Task can be read here but
//! takes no message.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::PathBuf;

use concierge_client::{
    Author, AutomationSpec, Client, ClientError, EntryKind, FailureKind, PermissionAnswer,
    TaskInfo, TriggerSpec, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness, TaskId};
use ensemblr_pi::EXTENSION;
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
        .create_automation(AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::TerminalCommand,
            machines: None,
        })
        .await
        .unwrap();

    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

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
