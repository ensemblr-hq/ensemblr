//! The palette's matches from the daemon (phase 15 plan §5 B8): a
//! Workspace by its name, a Project, a Session by its tab's name and a file
//! of the selected Workspace, each with the positions that matched; the
//! query's number comes back; an unknown Workspace is refused.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::sessions::{World, fake, worktree};
use ensemblr_client::ClientError;
use ensemblr_client::settings::{FilesIndex, MatchedOn};
use ensemblr_core::WorkspaceId;
use ensemblr_protocol::Failure;

/// A World whose Workspace is called "Parser rework", with a Session
/// named by its first message, "Fix the lexer".
async fn named() -> (World, ensemblr_core::SessionId) {
    let world = World::new(fake(50.0), None).await;
    world
        .client
        .rename_workspace(world.workspace, Some("Parser rework".to_owned()), None)
        .await
        .unwrap();
    let session = world.open("hello", "Fix the lexer").await.id;
    (world, session)
}

#[tokio::test(flavor = "multi_thread")]
async fn palette_finds_a_workspace_project_and_session() {
    let (world, session) = named().await;
    let client = &world.client;

    let rework = client
        .palette_search(7, "rework".to_owned(), None, 8)
        .await
        .unwrap();
    let lexer = client
        .palette_search(8, "lexer".to_owned(), None, 8)
        .await
        .unwrap();
    let demo = client
        .palette_search(9, "demo".to_owned(), None, 8)
        .await
        .unwrap();
    let empty = client
        .palette_search(10, String::new(), None, 8)
        .await
        .unwrap();

    assert_eq!(rework.seq, 7);
    let workspace = &rework.workspaces[0];
    assert_eq!(workspace.id, world.workspace);
    assert_eq!(workspace.on, MatchedOn::Name);
    assert_eq!(workspace.positions, [7, 8, 9, 10, 11, 12]);
    assert!(
        lexer.sessions.iter().any(|hit| hit.id == session),
        "{lexer:?}"
    );
    assert_eq!(demo.projects.len(), 1, "{demo:?}");
    assert_eq!(demo.files_index, FilesIndex::NoWorkspace);
    assert!(empty.workspaces.is_empty() && empty.projects.is_empty());
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn palette_refuses_an_unknown_workspace() {
    let world = World::new(fake(50.0), None).await;
    let nowhere = WorkspaceId::from_uuid(uuid::Uuid::now_v7());

    let refused = world
        .client
        .palette_search(1, "x".to_owned(), Some(nowhere), 8)
        .await;

    assert!(matches!(
        refused,
        Err(ClientError::Daemon(Failure::UnknownWorkspace { workspace })) if workspace == nowhere
    ));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn palette_finds_a_workspace_project_session_and_file() {
    let (world, session) = named().await;

    let found = world
        .client
        .palette_search(3, "readme".to_owned(), Some(world.workspace), 8)
        .await
        .unwrap();
    let mixed = world
        .client
        .palette_search(4, "e".to_owned(), Some(world.workspace), 8)
        .await
        .unwrap();

    let readme = &found.files[0];
    assert_eq!(readme.id, "README.md");
    assert_eq!(readme.on, MatchedOn::Path);
    assert!(readme.score > 0);
    assert!(matches!(
        found.files_index,
        FilesIndex::Ready { .. } | FilesIndex::Building
    ));
    assert!(mixed.workspaces.iter().any(|hit| hit.id == world.workspace));
    assert!(mixed.sessions.iter().any(|hit| hit.id == session));
    assert_eq!(mixed.projects.len(), 1);
    world.shutdown().await;
}

/// A folder the query matches better than any file under it takes no place
/// among the files.
#[tokio::test]
async fn palette_lists_files_and_no_folders() {
    let (world, _) = named().await;
    let folder = worktree(&world).await.join("ledger");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("totals.txt"), "1\n").unwrap();

    let found = world
        .client
        .palette_search(5, "ledger".to_owned(), Some(world.workspace), 1)
        .await
        .unwrap();

    let files: Vec<&str> = found.files.iter().map(|hit| hit.id.as_str()).collect();
    assert_eq!(files, ["ledger/totals.txt"]);
    world.shutdown().await;
}
