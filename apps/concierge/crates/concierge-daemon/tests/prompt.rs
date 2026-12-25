//! What a Task's `claude` is told about Concierge and the Task (ADR 0036),
//! read from the arguments the fake `claude` from phase 2 writes down.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{AutomationSpec, Client, TaskStatus, TriggerSpec, Update};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use support::{Fake, HANDSHAKE, Harness, REPLY, TERMINAL_CLIENT, turn_finished, updates_until};

/// Sends `text` to `task` and waits for the turn to end.
async fn turn(client: &Client, task: TaskId, text: &str) -> Vec<Update> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await
}

/// Whether the last `claude` resumed a session rather than starting one.
fn resumed(harness: &Harness) -> bool {
    harness
        .arguments()
        .iter()
        .any(|argument| argument.starts_with("--resume="))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_at_full_access_is_told_it_runs_in_concierge_and_how_to_drive_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    turn(&client, task.id, "hi").await;

    let prompt = harness.system_prompt();
    assert!(prompt.contains("in Concierge"), "{prompt}");
    assert!(
        prompt.contains(&format!("`{TERMINAL_CLIENT} automation create`")),
        "{prompt}"
    );
    assert!(
        prompt.contains(&format!("- Task id: {}", task.id)),
        "{prompt}"
    );
    assert!(prompt.contains("- Access level: Full access."), "{prompt}");
    assert!(
        prompt.contains(&format!(
            "- Scratch: {}",
            harness.scratch(task.id).display()
        )),
        "{prompt}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_below_full_access_is_not_offered_the_terminal_client() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client
        .create_task_at(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap();

    turn(&client, task.id, "hi").await;

    let prompt = harness.system_prompt();
    assert!(!prompt.contains("automation create"), "{prompt}");
    assert!(prompt.contains("can't drive Concierge itself"), "{prompt}");
    assert!(prompt.contains("- Access level: Home access."), "{prompt}");
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_the_approval_mode_starts_claude_again_with_the_new_mode() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    turn(&client, task.id, "first").await;
    assert!(harness.system_prompt().contains("- Approval mode: Ask."));

    client
        .set_approval_mode(task.id, ApprovalMode::Auto)
        .await
        .unwrap();
    turn(&client, task.id, "second").await;

    let prompt = harness.system_prompt();
    assert!(prompt.contains("- Approval mode: Auto."), "{prompt}");
    assert!(resumed(&harness), "{:?}", harness.arguments());
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_a_project_starts_its_tasks_claude_again_with_the_new_name() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    turn(&client, task.id, "first").await;
    let named = format!("- Project: \"Taxes\" (id {})", project.id);
    assert!(harness.system_prompt().contains(&named));

    client
        .rename_project(project.id, "Taxes 2026")
        .await
        .unwrap();
    turn(&client, task.id, "second").await;

    let prompt = harness.system_prompt();
    assert!(
        prompt.contains(&format!("- Project: \"Taxes 2026\" (id {})", project.id)),
        "{prompt}"
    );
    assert!(resumed(&harness), "{:?}", harness.arguments());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_is_told_its_automation_and_what_started_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let automation = client
        .create_automation(AutomationSpec {
            name: "Inbox digest".to_owned(),
            prompt: "Summarise my inbox".to_owned(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::Schedule {
                cron: "0 9 * * 1-5".to_owned(),
            },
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
    let (_, mut subscription) = client.attach(run.task).await.unwrap();
    if subscription.state().task.status == TaskStatus::Working {
        updates_until(&mut subscription, turn_finished).await;
    }

    let prompt = harness.system_prompt();
    assert!(
        prompt.ends_with(&format!(
            "- Run: of the Automation \"Inbox digest\" (id {}), started by hand (\"Run now\").",
            automation.id
        )),
        "{prompt}"
    );
}
