//! Attachments' remaining kinds (phase 11, Builder C): a payload is named
//! by its bytes, an empty one is stored like any other, a folder from
//! outside isn't attached but offered as a linked directory, and what was
//! stored survives a restart and reaches the Harness in order.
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

use ensemblr_client::{AttachmentProblem, AttachmentSource, ClientError, Failure, NewSession};
use ensemblr_core::attachment::{Attachment, AttachmentKind, STORE_DIR};
use ensemblr_core::message::{Message, Token};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use support::sessions::{World, ended, fake};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR rest of the picture";

/// The world's Workspace's worktree.
async fn worktree(world: &World) -> PathBuf {
    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = summaries
        .workspaces()
        .iter()
        .find(|summary| summary.id == world.workspace)
        .unwrap()
        .clone();
    world.fixture.worktree(&summary)
}

async fn external(
    world: &World,
    path: PathBuf,
    remove_after: bool,
) -> Result<Attachment, ClientError> {
    world
        .client
        .store_attachment(
            world.workspace,
            AttachmentSource::External { path, remove_after },
        )
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_payload_is_named_by_its_bytes_and_a_folder_outside_is_offered_to_link() {
    let world = World::new(fake(50.0), None).await;
    let worktree = worktree(&world).await;
    let temp = world.fixture.temp.path();
    fs::write(temp.join("x.gif"), PNG).unwrap();
    fs::write(temp.join("empty.txt"), b"").unwrap();
    let folder = temp.join("sibling");
    fs::create_dir_all(&folder).unwrap();

    let picture = external(&world, temp.join("x.gif"), false).await.unwrap();
    let empty = external(&world, temp.join("empty.txt"), false)
        .await
        .unwrap();
    let refused = external(&world, folder.clone(), false).await;

    assert_eq!(
        (picture.kind, picture.name.as_str()),
        (AttachmentKind::Image, "x.png")
    );
    assert!(picture.path.starts_with(STORE_DIR), "{picture:?}");
    assert_eq!(fs::read(worktree.join(&picture.path)).unwrap(), PNG);
    assert_eq!((empty.name.as_str(), empty.bytes), ("empty.txt", 0));
    assert_eq!(fs::read(worktree.join(&empty.path)).unwrap(), b"");
    assert!(
        matches!(
            &refused,
            Err(ClientError::Daemon(Failure::Attachment {
                problem: AttachmentProblem::FolderOutsideWorkspace { path }
            })) if *path == folder
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_stored_survives_a_restart_and_reaches_the_harness_in_order() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let mut world = World::new(config, None).await;
    let worktree = worktree(&world).await;
    let shot = world.fixture.temp.path().join("shot.png");
    fs::write(&shot, PNG).unwrap();
    let paste = world
        .client
        .store_attachment(
            world.workspace,
            AttachmentSource::Text {
                text: "a long paste\nof two lines\n".to_owned(),
                kind: AttachmentKind::Text,
                name: "paste".to_owned(),
            },
        )
        .await
        .unwrap();
    let picture = external(&world, shot, true).await.unwrap();
    let readme = world
        .client
        .attach_path(world.workspace, "README.md")
        .await
        .unwrap();

    world.restart(None).await;

    let message = Message {
        text: "See shot.png and README.md".to_owned(),
        tokens: vec![
            Token {
                range: 4..12,
                attachment: picture.clone(),
            },
            Token {
                range: 17..26,
                attachment: readme,
            },
        ],
        tray: vec![paste.clone()],
    };
    let session = world
        .client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: Some(message.clone()),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap()
        .id;
    world
        .follow(session)
        .await
        .until(|view| ended(view.summary.state) && view.entries.len() > 1)
        .await;

    for stored in [&paste, &picture] {
        assert!(worktree.join(&stored.path).is_file(), "{stored:?} went");
    }
    let sent: Vec<String> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let composed = message.compose();
    assert_eq!(sent, std::slice::from_ref(&composed));
    let tray = composed.find(&paste.path.display().to_string()).unwrap();
    let inline = composed.find(&picture.path.display().to_string()).unwrap();
    let file = composed.find("path=\"README.md\"").unwrap();
    assert!(tray < inline && inline < file, "{composed}");
    world.shutdown().await;
}
