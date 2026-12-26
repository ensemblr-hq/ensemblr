//! What a Session in a Child worktree may write (ADR 0207), through the
//! daemon's socket: the root's `.context/` without asking, and nothing else
//! of the root, even through a symlink the gate can't see past.

use std::fs;
use std::time::Duration;

use crate::support::modes::writes;
use crate::support::sessions::{World, fake, worktree as root};
use ensemblr_client::{ClientError, Failure, NewSession, SessionView};
use ensemblr_core::WorktreeId;
use ensemblr_core::message::Message;
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::EntryKind;

/// Why the first refused call in `view` was refused.
fn refused(view: &SessionView) -> Option<RefuseReason> {
    view.entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolRefused { reason, .. } => Some(*reason),
        _ => None,
    })
}

/// Opens a Session in `child` that runs the script `model` names. A child's
/// refresh after a turn holds the Workspace's lock for a moment, which
/// answers `WorkspaceBusy`: tried again, up to five seconds.
async fn open(world: &World, child: WorktreeId, model: &str) -> ensemblr_core::SessionId {
    for _ in 0..100 {
        let new = NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some(format!("fake/{model}")),
            thinking: None,
            prompt: Some(Message::text("write it")),
            modes: None,
            linked: Vec::new(),
            worktree: Some(child),
        };
        match world.client.open_session(new).await {
            Ok(opened) => return opened.id,
            Err(ClientError::Daemon(Failure::WorkspaceBusy { .. })) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(error) => panic!("{model}: {error:?}"),
        }
    }
    panic!("{model}: the Workspace stayed busy");
}

/// Opens `script` in the child `worktree` of `world` and fails the test if
/// its call is asked about or refused.
async fn writes_unasked(world: &World, worktree: WorktreeId, script: &str) {
    let session = open(world, worktree, script).await;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| {
            view.entries.iter().any(|entry| {
                matches!(
                    entry.kind,
                    EntryKind::ToolResult { .. }
                        | EntryKind::ToolRefused { .. }
                        | EntryKind::ApprovalRequested { .. }
                )
            })
        })
        .await;
    let asked_or_refused = follow.kinds().into_iter().any(|kind| {
        matches!(
            kind,
            EntryKind::ToolRefused { .. } | EntryKind::ApprovalRequested { .. }
        )
    });
    assert!(!asked_or_refused, "{:?}", follow.kinds());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_child_writes_the_roots_context_and_is_refused_the_root_even_through_a_link() {
    let mut config = fake(50.0);
    let mut scripts = (*config.scripts).clone();
    scripts.insert("write-through".to_owned(), writes("through/x.txt"));
    scripts.insert("write-context".to_owned(), writes("context/notes.md"));
    config.scripts = std::sync::Arc::new(scripts);
    let world = World::new(config, None).await;
    let root = root(&world).await;
    let cut = world
        .client
        .cut_worktree(world.workspace, "feature".to_owned())
        .await
        .unwrap();
    let child = cut.summary.path.clone().unwrap();
    fs::create_dir_all(root.join(".context")).unwrap();
    std::os::unix::fs::symlink(&root, child.join("through")).unwrap();
    std::os::unix::fs::symlink(root.join(".context"), child.join("context")).unwrap();

    let through = open(&world, cut.summary.id, "write-through").await;
    let mut follow = world.follow(through).await;
    follow.until(|view| refused(view).is_some()).await;
    assert_eq!(refused(&follow.view), Some(RefuseReason::OtherWorktree));

    writes_unasked(&world, cut.summary.id, "write-context").await;
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_child_writes_through_its_own_context_link_without_asking() {
    let mut config = fake(50.0);
    let mut scripts = (*config.scripts).clone();
    scripts.insert("write-link".to_owned(), writes(".context/notes.md"));
    config.scripts = std::sync::Arc::new(scripts);
    let world = World::new(config, None).await;
    let root = root(&world).await;
    let cut = world
        .client
        .cut_worktree(world.workspace, "feature".to_owned())
        .await
        .unwrap();
    let child = cut.summary.path.clone().unwrap();
    assert_eq!(
        fs::canonicalize(child.join(".context")).unwrap(),
        fs::canonicalize(root.join(".context")).unwrap()
    );

    writes_unasked(&world, cut.summary.id, "write-link").await;
    world.shutdown().await;
}
