//! Read-only Folders across two Machines of one Account (ADR 0073, 0093):
//! a Folder one Machine makes read only for a Task stops a turn the other
//! runs in it at once, as a change made there would (ADR 0083).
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
use std::time::Duration;

use concierge_client::{EntryKind, FolderTarget, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, FolderMode};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// A turn that starts answering, then waits for an interrupt and obeys it.
const UNTIL_INTERRUPTED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon whose `claude` plays `scenario`, with a stand-in sandbox.
fn harness(scenario: &str) -> Harness {
    Harness::with(&Fake {
        scenario,
        sandbox: true,
        ..Fake::default()
    })
}

/// A new directory called `name` in the harness's, as the daemon names it.
fn directory(harness: &Harness, name: &str) -> PathBuf {
    let path = harness.directory.path().join(name);
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_makes_read_only_for_a_task_stops_its_turn_here_at_once() {
    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let photos = directory(&a, "Photos");
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![photos.clone()],
        )
        .await
        .unwrap()
        .id;
    // The Task reaches the other Machine with its first message (ADR 0097).
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task && info.folders.contains(&photos))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    bc.set_folder_mode(
        FolderTarget::Task { id: task },
        &photos,
        FolderMode::ReadOnly,
    )
    .await
    .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    // The notice may come before the turn's end or after it.
    let notice = format!(
        "Claude stopped because {} became read only.",
        photos.display()
    );
    timeout(PATIENCE, async {
        while !ac
            .history(task, None, 100)
            .await
            .unwrap()
            .entries
            .iter()
            .any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if *text == notice))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}
