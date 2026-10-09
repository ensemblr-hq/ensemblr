//! Attachments through `concierge-client`: a Stop or an Archive doesn't
//! wait for a message's copy but drops the message, a link a Task left in
//! its Scratch is never followed, and a link elsewhere only to what
//! Concierge shows a Task (ADR 0026).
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

use concierge_client::{Author, Client, ClientError, EntryKind};
use concierge_core::{ApprovalMode, TaskId};
use support::{HANDSHAKE, Harness, REPLY, eventually};

/// The largest file an Attachment can be.
const MAX_ATTACHMENT: u64 = 50 * 1024 * 1024;

/// `count` files as large as an Attachment can be, slow enough to copy
/// that a request sent right after them arrives while they still are.
fn large_files(harness: &Harness, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|n| {
            let path = harness.folder("Taxes").join(format!("large-{n}.bin"));
            fs::File::create(&path)
                .unwrap()
                .set_len(MAX_ATTACHMENT)
                .unwrap();
            path
        })
        .collect()
}

/// What the user said to `task`, oldest first.
async fn users_messages(client: &Client, task: TaskId) -> Vec<String> {
    let history = client.history(task, None, 100).await.unwrap().entries;
    history
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                text,
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Whether `failure` is a message stopped before it was sent.
fn stopped(failure: &ClientError) -> bool {
    matches!(failure, ClientError::Daemon(failure) if failure.message.contains("wasn't sent"))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_while_a_message_copies_drops_the_message_and_its_copies() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let large = large_files(&harness, 3);

    // The message goes out first; the stop arrives while it copies.
    let (sent, interrupted) = tokio::join!(
        client.send_message(task.id, "big", large),
        client.interrupt(task.id),
    );

    interrupted.unwrap();
    let attachments = harness.scratch(task.id).join("attachments");
    let copies = || fs::read_dir(&attachments).map_or(0, Iterator::count);
    match sent {
        // The stop arrived while the message copied: it was never sent.
        Err(refused) => {
            assert!(stopped(&refused), "{refused:?}");
            eventually(|| copies() == 0).await;
            assert_eq!(users_messages(&client, task.id).await, Vec::<String>::new());
        }
        // A file system that copies by reference can finish first: then
        // the message reached the Task, whole, before the stop. The
        // deterministic proof of the stop is in `connection::order`.
        Ok(()) => assert_eq!(copies(), 3),
    }
    client
        .send_message(task.id, "after", Vec::new())
        .await
        .unwrap();
    let messages = users_messages(&client, task.id).await;
    assert_eq!(messages.last().map(String::as_str), Some("after"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_archive_while_a_message_copies_drops_the_message_and_the_one_behind_it() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let large = large_files(&harness, 3);

    // Both messages go out first; the archive arrives while the first copies.
    let (first, second, archived) = tokio::join!(
        client.send_message(task.id, "big", large),
        client.send_message(task.id, "small", Vec::new()),
        client.archive(task.id),
    );

    archived.unwrap();
    // A file system that copies by reference can finish the copy before
    // the archive arrives; then the first message reached the Task first.
    // The deterministic proof of the stop is in `connection::order`.
    if let Err(first) = first {
        assert!(stopped(&first), "{first:?}");
        let second = second.unwrap_err();
        assert!(stopped(&second), "{second:?}");
        assert_eq!(users_messages(&client, task.id).await, Vec::<String>::new());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_outside_any_scratch_attaches_only_what_concierge_shows() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let secret = harness.home().join(".ssh/id_ed25519");
    fs::create_dir_all(secret.parent().unwrap()).unwrap();
    fs::write(&secret, "key").unwrap();
    let notes = harness.home().join("Documents/notes.md");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "notes").unwrap();
    // Links a Task with Folder access could leave in its Folder.
    let folder = harness.folder("Taxes");
    std::os::unix::fs::symlink(&secret, folder.join("summary.pdf")).unwrap();
    std::os::unix::fs::symlink(&notes, folder.join("notes.md")).unwrap();

    let refused = client
        .send_message(task.id, "here", vec![folder.join("summary.pdf")])
        .await
        .unwrap_err();
    client
        .send_message(task.id, "here", vec![folder.join("notes.md")])
        .await
        .unwrap();

    assert!(
        matches!(&refused, ClientError::Daemon(failure) if failure.message.contains("keeps out")),
        "{refused:?}"
    );
    let attachments = harness.scratch(task.id).join("attachments");
    assert_eq!(
        fs::read_to_string(attachments.join("notes.md")).unwrap(),
        "notes"
    );
    assert!(!attachments.join("summary.pdf").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_a_task_left_in_its_scratch_is_never_followed() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let secret = harness.home().join("id_ed25519");
    fs::write(&secret, "key").unwrap();
    let scratch = harness.scratch(task.id);
    fs::create_dir_all(&scratch).unwrap();
    std::os::unix::fs::symlink(&secret, scratch.join("report.pdf")).unwrap();

    let refused = client
        .send_message(task.id, "here", vec![scratch.join("report.pdf")])
        .await
        .unwrap_err();

    assert!(
        matches!(&refused, ClientError::Daemon(failure) if failure.message.contains("is a link")),
        "{refused:?}"
    );
    assert!(!scratch.join("attachments/report.pdf").exists());
}
