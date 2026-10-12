//! "@" mentions through `concierge-client`: the daemon records the files a
//! user's message mentions that are there and the Task reaches, as it
//! resolved them when the message was sent (ADR 0059).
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

use concierge_client::{Author, Client, EntryKind};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use support::{Fake, HANDSHAKE, Harness};

/// What the user's messages to `task` mention, oldest first.
async fn mentions(client: &Client, task: TaskId) -> Vec<Vec<PathBuf>> {
    let history = client.history(task, None, 100).await.unwrap().entries;
    history
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                mentions,
                ..
            } => Some(mentions.clone()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_records_the_files_it_mentions_that_are_there() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    // Sandboxed, it works in its Scratch and reaches nothing else.
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let scratch = harness.scratch(task.id);
    fs::create_dir_all(scratch.join("drafts")).unwrap();
    fs::write(scratch.join("notes.md"), "notes").unwrap();
    fs::write(scratch.join("drafts/My Report.txt"), "report").unwrap();

    client
        .send_message(
            task.id,
            "Compare @notes.md, @missing.md and @\"drafts/My Report.txt\". Mail me@example.com.",
            Vec::new(),
        )
        .await
        .unwrap();

    let scratch = fs::canonicalize(&scratch).unwrap();
    assert_eq!(
        mentions(&client, task.id).await,
        [vec![
            scratch.join("notes.md"),
            scratch.join("drafts/My Report.txt")
        ]]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_tasks_access_level_doesnt_reach_isnt_recorded() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    // Sandboxed, it works in its Scratch and reaches nothing else.
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let elsewhere = harness.home().join("Documents/plan.md");
    fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    fs::write(&elsewhere, "plan").unwrap();

    client
        .send_message(
            task.id,
            &format!("What's in @{}?", elsewhere.display()),
            Vec::new(),
        )
        .await
        .unwrap();

    assert_eq!(mentions(&client, task.id).await, [Vec::<PathBuf>::new()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mention_that_leaves_what_the_task_reaches_by_a_link_or_dot_dot_isnt_recorded() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    // Sandboxed, it works in its Scratch and reaches nothing else.
    let task = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let scratch = harness.scratch(task.id);
    fs::create_dir_all(&scratch).unwrap();
    let elsewhere = harness.home().join("Documents/plan.md");
    fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    fs::write(&elsewhere, "plan").unwrap();
    std::os::unix::fs::symlink(&elsewhere, scratch.join("plan.md")).unwrap();
    fs::write(scratch.parent().unwrap().join("beside.md"), "beside").unwrap();

    client
        .send_message(task.id, "Read @plan.md and @../beside.md", Vec::new())
        .await
        .unwrap();

    assert_eq!(mentions(&client, task.id).await, [Vec::<PathBuf>::new()]);
}
