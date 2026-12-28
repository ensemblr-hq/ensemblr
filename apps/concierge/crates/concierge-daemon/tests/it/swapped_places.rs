//! A place a sandboxed Task writes that was replaced with a link: the next
//! start says so and starts nothing, since a sandbox would open wherever
//! the link leads.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use concierge_client::{Client, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness, TaskId};
use ensemblr_sandbox::claude_projects_entry;

use crate::support::{Fake, HANDSHAKE, Harness, REPLY, directory, turn_finished, updates_until};

/// A Machine with a sandbox and a `claude` that answers every message.
fn machine() -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        codex: true,
        sandbox: true,
        ..Fake::default()
    })
}

/// Sends `task` a message and waits for its turn. Returns why it failed, if
/// it did.
async fn failure(client: &Client, task: TaskId) -> Option<String> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished)
        .await
        .into_iter()
        .find_map(|update| match update {
            Update::TurnFinished {
                outcome: TurnOutcome::Failed { message },
            } => Some(message),
            _ => None,
        })
}

/// A new Task at Folder access on `harness`, with nothing attached.
async fn task_on(client: &Client, harness: TaskHarness) -> TaskId {
    client
        .create_task_on(
            Some(harness),
            Some(AccessLevel::FolderAccess),
            Some(ApprovalMode::Auto),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
        .id
}

/// Replaces the directory at `place`, or makes it, as a link to `target`.
fn swap(place: &Path, target: &Path) {
    if place.exists() {
        fs::rename(place, place.with_extension("aside")).unwrap();
    }
    fs::create_dir_all(place.parent().unwrap()).unwrap();
    symlink(target, place).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_swapped_for_a_link_after_it_was_attached_starts_nothing() {
    let harness = machine();
    let client = harness.client().await;
    let (folder, secret) = (harness.folder("Taxes"), directory(&harness, "secret"));
    let task = task_on(&client, TaskHarness::ClaudeCode).await;
    client.attach_folder(task, &folder).await.unwrap();
    swap(&folder, &secret);

    let message = failure(&client, task).await.expect("the turn to fail");

    assert!(message.contains("is a link now"), "{message}");
    assert_eq!(harness.sandbox_arguments(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_attached_through_the_users_link_still_starts() {
    let harness = machine();
    let client = harness.client().await;
    let folder = harness.folder("Taxes");
    let link = harness.directory.path().join("my-link");
    symlink(&folder, &link).unwrap();
    let task = task_on(&client, TaskHarness::ClaudeCode).await;
    client.attach_folder(task, &link).await.unwrap();

    assert_eq!(failure(&client, task).await, None);
    let added = format!("--add-dir={}", folder.display());
    assert!(harness.arguments().contains(&added), "{added}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_entry_swapped_for_a_link_starts_nothing() {
    let harness = machine();
    let client = harness.client().await;
    let secret = directory(&harness, "secret");
    let task = task_on(&client, TaskHarness::ClaudeCode).await;
    let scratch = harness.scratch(task);
    fs::create_dir_all(&scratch).unwrap();
    swap(&claude_projects_entry(&harness.home(), &scratch), &secret);

    let message = failure(&client, task).await.expect("the turn to fail");

    assert!(message.contains("is a link"), "{message}");
    assert_eq!(harness.sandbox_arguments(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_state_directory_swapped_for_a_link_starts_nothing_and_writes_nothing() {
    let harness = machine();
    let client = harness.client().await;
    let secret = directory(&harness, "secret");
    let task = task_on(&client, TaskHarness::Codex).await;
    swap(
        &harness.data().join("codex").join(task.to_string()),
        &secret,
    );

    let message = failure(&client, task).await.expect("the turn to fail");

    assert!(message.contains("is a link"), "{message}");
    assert_eq!(fs::read_dir(&secret).unwrap().count(), 0);
}
